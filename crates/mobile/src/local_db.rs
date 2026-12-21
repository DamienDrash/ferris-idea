//! SQLite and a SQL console in the local mode (`SPEC-0326` v11 behaviours 66 to 69): database
//! files inside the project only, the SQLite library compiled into the app, read-only unless the
//! person allows changes.

use std::fs::{self, OpenOptions};
use std::io::Read;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::config::DbConfig;
use rusqlite::fallible_iterator::FallibleIterator as _;
use rusqlite::limits::Limit;
use rusqlite::types::ValueRef;
use rusqlite::{Batch, Connection, InterruptHandle, OpenFlags};

use crate::local::{LocalProject, io_error};
use crate::{MobileError, lock};

/// Rows one statement returns at most.
pub const SQL_ROWS_MAX: u32 = 1000;
/// Characters of one value the phone keeps.
pub const SQL_CELL_MAX: u32 = 1000;
/// Seconds a console run may take before it is stopped.
pub const SQL_SECONDS: u64 = 30;
const HEADER: &[u8; 16] = b"SQLite format 3\0";

/// A column of a table or view.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DbColumn {
    /// Its name.
    pub name: String,
    /// Its declared type, possibly empty.
    pub declared_type: String,
    /// Whether it is `NOT NULL`.
    pub not_null: bool,
    /// Its place in the primary key, from 1; 0 when not part of it.
    pub primary_key: u32,
}

/// A table or a view of a database.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DbTable {
    /// Its name.
    pub name: String,
    /// Whether it is a view.
    pub view: bool,
    /// Its columns in order.
    pub columns: Vec<DbColumn>,
}

/// What a console run did.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SqlResult {
    /// Statements run.
    pub statements: u32,
    /// The columns of the last statement that returned rows; empty when none did.
    pub columns: Vec<String>,
    /// Its rows, at most 1000; `None` is SQL `NULL`, a blob shows its size.
    pub rows: Vec<Vec<Option<String>>>,
    /// Whether it had more rows than shown.
    pub truncated: bool,
    /// Rows the statements without results changed, in all.
    pub changes: u64,
}

/// A database file of a local project, open for the console.
#[derive(uniffi::Object)]
pub struct LocalDatabase {
    path: String,
    writable: bool,
    conn: Mutex<Connection>,
    interrupt: InterruptHandle,
}

fn sql_error(e: &rusqlite::Error) -> MobileError {
    MobileError::Local(match e.sqlite_error_code() {
        Some(rusqlite::ErrorCode::OperationInterrupted) => {
            format!("stopped: the statement ran longer than {SQL_SECONDS} seconds or was cancelled")
        }
        Some(rusqlite::ErrorCode::ReadOnly) => {
            "the database is open read-only; allow changes to write to it".to_owned()
        }
        _ => e.to_string(),
    })
}

fn cell(v: ValueRef<'_>) -> Option<String> {
    let cut = |s: &str| {
        let mut out: String = s.chars().take(SQL_CELL_MAX as usize).collect();
        if out.len() < s.len() {
            out.push('…');
        }
        out
    };
    match v {
        ValueRef::Null => None,
        ValueRef::Integer(i) => Some(i.to_string()),
        ValueRef::Real(f) => Some(f.to_string()),
        ValueRef::Text(t) => Some(cut(&String::from_utf8_lossy(t))),
        ValueRef::Blob(b) => Some(format!("<blob, {} bytes>", b.len())),
    }
}

/// Whether the apps open a file of this name as a database: `.db`, `.sqlite` or `.sqlite3`, in
/// any case (behaviour 69).
#[uniffi::export]
pub fn is_database_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".db", ".sqlite", ".sqlite3"]
        .iter()
        .any(|ext| lower.len() > ext.len() && lower.ends_with(ext))
}

#[uniffi::export]
impl LocalProject {
    /// Creates an empty database file at `path`; an existing file is refused (behaviour 66).
    pub fn create_database(&self, path: String) -> Result<(), MobileError> {
        let full = self.resolve(&path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&full)
            .map(drop)
            .map_err(|e| io_error(&full, &e))
    }

    /// Opens the database file at `path` for the console, read-only unless `writable`
    /// (behaviours 66 and 67). A file that is neither empty nor SQLite is refused.
    pub fn open_database(
        &self,
        path: String,
        writable: bool,
    ) -> Result<Arc<LocalDatabase>, MobileError> {
        let full = self.resolve(&path)?;
        let meta = fs::symlink_metadata(&full).map_err(|e| io_error(&full, &e))?;
        if !meta.is_file() {
            return Err(MobileError::NotAFile(Self::normal(&path)));
        }
        let mut head = Vec::with_capacity(16);
        fs::File::open(&full)
            .and_then(|f| f.take(16).read_to_end(&mut head))
            .map_err(|e| io_error(&full, &e))?;
        if !head.is_empty() && head.as_slice() != HEADER {
            return Err(MobileError::Local(format!(
                "{} is not a SQLite database",
                Self::normal(&path)
            )));
        }
        // No `SQLITE_OPEN_URI`: the path is a file name, never a URI with options.
        let access = if writable {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        let conn = Connection::open_with_flags(&full, access | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .map_err(|e| sql_error(&e))?;
        // Nothing outside the project: no attached database, which ATTACH and VACUUM INTO need;
        // no schema-defined functions run with the person's rights; a damaged schema cannot be
        // written by hand. Extensions stay off, as SQLite starts.
        conn.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)
            .and_then(|_| conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true))
            .and_then(|_| conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false))
            .and_then(|_| conn.busy_timeout(Duration::from_secs(2)))
            .map_err(|e| sql_error(&e))?;
        Ok(Arc::new(LocalDatabase {
            path: Self::normal(&path),
            writable,
            interrupt: conn.get_interrupt_handle(),
            conn: Mutex::new(conn),
        }))
    }
}

#[uniffi::export]
impl LocalDatabase {
    /// The file's path in the project.
    pub fn path(&self) -> String {
        self.path.clone()
    }

    /// Whether changes are allowed.
    pub fn writable(&self) -> bool {
        self.writable
    }

    /// The tables and views with their columns, by name; SQLite's own tables are left out.
    pub fn tables(&self) -> Result<Vec<DbTable>, MobileError> {
        let conn = lock(&self.conn);
        let mut list = conn
            .prepare(
                "SELECT name, type FROM sqlite_schema WHERE type IN ('table', 'view') \
                 AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name",
            )
            .map_err(|e| sql_error(&e))?;
        let names: Vec<(String, bool)> = list
            .query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)? == "view"))
            })
            .and_then(Iterator::collect)
            .map_err(|e| sql_error(&e))?;
        let mut columns = conn
            .prepare("SELECT name, type, \"notnull\", pk FROM pragma_table_info(?1)")
            .map_err(|e| sql_error(&e))?;
        names
            .into_iter()
            .map(|(name, view)| {
                let columns = columns
                    .query_map([&name], |r| {
                        Ok(DbColumn {
                            name: r.get(0)?,
                            declared_type: r.get(1)?,
                            not_null: r.get::<_, i64>(2)? != 0,
                            primary_key: u32::try_from(r.get::<_, i64>(3)?).unwrap_or(0),
                        })
                    })
                    .and_then(Iterator::collect)
                    .map_err(|e| sql_error(&e))?;
                Ok(DbTable {
                    name,
                    view,
                    columns,
                })
            })
            .collect()
    }

    /// Runs the statements of `sql` one after the other (behaviour 68). Each takes effect as it
    /// runs; the first that fails stops the run with its number, and those before it stay. The
    /// run is stopped after 30 seconds.
    pub fn run(&self, sql: String) -> Result<SqlResult, MobileError> {
        let conn = lock(&self.conn);
        let (done, stop) = mpsc::channel::<()>();
        let interrupt = conn.get_interrupt_handle();
        let watch = std::thread::spawn(move || {
            if stop.recv_timeout(Duration::from_secs(SQL_SECONDS))
                == Err(mpsc::RecvTimeoutError::Timeout)
            {
                interrupt.interrupt();
            }
        });
        let result = run_all(&conn, &sql);
        drop(done);
        let _ = watch.join();
        result
    }

    /// Stops the statement running now, from another thread.
    pub fn cancel(&self) {
        self.interrupt.interrupt();
    }
}

fn run_all(conn: &Connection, sql: &str) -> Result<SqlResult, MobileError> {
    let mut out = SqlResult {
        statements: 0,
        columns: Vec::new(),
        rows: Vec::new(),
        truncated: false,
        changes: 0,
    };
    let mut batch = Batch::new(conn, sql);
    let numbered = |n: u32, e: MobileError| match e {
        MobileError::Local(m) => MobileError::Local(format!("statement {n}: {m}")),
        other => other,
    };
    loop {
        let n = out.statements + 1;
        let Some(mut stmt) = batch.next().map_err(|e| numbered(n, sql_error(&e)))? else {
            break;
        };
        out.statements = n;
        if stmt.column_count() == 0 {
            // SQLite's count of the last statement stays after CREATE and the like, so the
            // changes are what the run added to the connection's total.
            let before = conn.total_changes();
            stmt.execute([]).map_err(|e| numbered(n, sql_error(&e)))?;
            out.changes += conn.total_changes().saturating_sub(before);
            continue;
        }
        out.columns = stmt.column_names().map(str::to_owned).collect();
        out.rows.clear();
        out.truncated = false;
        let width = out.columns.len();
        let mut rows = stmt.raw_query();
        while let Some(row) = rows.next().map_err(|e| numbered(n, sql_error(&e)))? {
            if out.rows.len() == SQL_ROWS_MAX as usize {
                out.truncated = true;
                break;
            }
            let values = (0..width)
                .map(|i| row.get_ref(i).map(cell))
                .collect::<Result<_, _>>()
                .map_err(|e| numbered(n, sql_error(&e)))?;
            out.rows.push(values);
        }
    }
    Ok(out)
}
