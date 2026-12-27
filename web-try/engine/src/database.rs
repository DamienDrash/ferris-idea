//! The database of the page (SPEC-0390 v2, behaviours 20 to 26): SQLite in the memory of an instance of the engine
//! that runs in a worker. The page asks for one statement at a time and gets rows, counts and errors as SQLite has
//! them. An image of what was committed goes to the page, which gives it to the next worker after a cancel.

use rusqlite::config::DbConfig;
use rusqlite::limits::Limit;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, Error};
use serde_json::{Value, json};

/// Limits of behaviour 24: rows of a result, bytes of text in one, characters of a value.
const ROWS: usize = 500;
const BYTES: usize = 1_000_000;
const CELL: usize = 300;
/// Pages of 4 KiB: 8 MiB, so that an image is a request the engine takes (`crate::MOST`).
const PAGES: usize = 2048;
/// The most memory SQLite may take, in bytes. A statement can only lower it.
const HEAP: usize = 64 * 1024 * 1024;
/// How the file of every SQLite database begins.
pub const IMAGE: &[u8] = b"SQLite format 3\0";

#[derive(Default)]
pub struct Database {
    connection: Option<Connection>,
    /// Something may have been committed since the last image.
    changed: bool,
    image: Vec<u8>,
}

/// SQLite's own words.
fn words(error: &Error) -> String {
    match error {
        Error::SqliteFailure(_, Some(words)) | Error::SqlInputError { msg: words, .. } => {
            words.clone()
        }
        other => other.to_string(),
    }
}

fn said(error: Error) -> String {
    words(&error)
}

/// A value as `[kind, text]`, or null, and whether it was cut.
fn cell(value: ValueRef<'_>) -> (Value, bool) {
    match value {
        ValueRef::Null => (Value::Null, false),
        ValueRef::Integer(n) => (json!(["n", n.to_string()]), false),
        ValueRef::Real(n) if n.is_infinite() => {
            (json!(["n", if n > 0. { "Inf" } else { "-Inf" }]), false)
        }
        ValueRef::Real(n) => (json!(["n", format!("{n:?}")]), false),
        ValueRef::Blob(bytes) => (json!(["b", format!("BLOB, {} bytes", bytes.len())]), false),
        ValueRef::Text(bytes) => {
            let whole = String::from_utf8_lossy(bytes);
            match whole.char_indices().nth(CELL) {
                Some((end, _)) => (json!(["t", format!("{}…", &whole[..end])]), true),
                None => (json!(["t", whole]), false),
            }
        }
    }
}

impl Database {
    /// A connection with the limits of behaviour 24 and nothing in it.
    fn connect() -> Result<Connection, Error> {
        let connection = Connection::open_in_memory()?;
        connection.execute_batch(&format!("PRAGMA hard_heap_limit = {HEAP}"))?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        connection.set_limit(Limit::SQLITE_LIMIT_LENGTH, 1_000_000)?;
        connection.set_limit(Limit::SQLITE_LIMIT_COLUMN, 100)?;
        connection.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
        Ok(connection)
    }

    /// Opens the database an image holds.
    pub fn restore(&mut self, image: &[u8]) -> Result<Value, String> {
        self.connection = None;
        let mut connection = Self::connect().map_err(said)?;
        connection
            .deserialize_read_exact("main", image, image.len(), false)
            .map_err(said)?;
        let tables = tables(&connection).map_err(said)?;
        self.connection = Some(connection);
        self.changed = true;
        Ok(json!({ "tables": tables }))
    }

    /// One call of the page.
    pub fn call(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        let sql = params["sql"].as_str().ok_or("`sql` is missing")?;
        host::now(params["now"].as_i64());
        match method {
            "database.open" => {
                host::seed(serde_json::from_value(params["random"].clone()).unwrap_or_default());
                self.connection = None;
                let connection = Self::connect().map_err(said)?;
                connection.execute_batch(sql).map_err(said)?;
                let tables = tables(&connection).map_err(said)?;
                self.connection = Some(connection);
                self.changed = true;
                Ok(json!({ "tables": tables, "image": self.image()? }))
            }
            "database.run" => self.run(sql),
            _ => Err(format!("no method {method}")),
        }
    }

    /// Runs one statement. An error of the statement is an answer, `{error, place}` with a place in UTF-16 units
    /// from its start where SQLite names one.
    fn run(&mut self, sql: &str) -> Result<Value, String> {
        let connection = self.connection.as_ref().ok_or("the database is not open")?;
        // Again before each statement: one that raises the limit does so for itself alone.
        connection
            .execute_batch(&format!("PRAGMA max_page_count = {PAGES}"))
            .map_err(said)?;
        let before = connection.total_changes();
        let mut answer = match read(connection, sql) {
            Ok((answer, changes)) => {
                self.changed |= changes;
                answer
            }
            Err(error) => {
                let place = match &error {
                    Error::SqlInputError { offset, .. } => usize::try_from(*offset)
                        .ok()
                        .and_then(|at| sql.get(..at))
                        .map(|text| text.encode_utf16().count()),
                    _ => None,
                };
                // What failed may have kept a part of its work (`INSERT OR FAIL`).
                self.changed |= connection.total_changes() != before;
                json!({ "error": words(&error), "place": place })
            }
        };
        answer["changes"] = json!(connection.total_changes() - before);
        answer["open"] = json!(!connection.is_autocommit());
        answer["tables"] = json!(tables(connection).map_err(said)?);
        answer["image"] = self.image()?;
        Ok(answer)
    }

    /// Where the image of the database lies in the engine's memory, `{at, length}`; null when nothing was committed
    /// since the last one. It is good until the next call.
    fn image(&mut self) -> Result<Value, String> {
        let Some(connection) = &mut self.connection else {
            return Ok(Value::Null);
        };
        if !self.changed || !connection.is_autocommit() {
            return Ok(Value::Null);
        }
        self.image = connection.serialize("main").map_err(said)?.to_vec();
        self.changed = false;
        Ok(json!({ "at": self.image.as_ptr().addr(), "length": self.image.len() }))
    }
}

/// The rows of one statement, and whether it may have changed the database.
fn read(connection: &Connection, sql: &str) -> Result<(Value, bool), Error> {
    let mut statement = connection.prepare(sql)?;
    let changes = !statement.readonly();
    let columns: Vec<String> = statement.column_names().map(Into::into).collect();
    let mut rows = Vec::new();
    let (mut size, mut more, mut cut) = (0, false, false);
    let mut found = statement.raw_query();
    while let Some(row) = found.next()? {
        if rows.len() == ROWS || size > BYTES {
            more = true;
            if changes {
                continue; // the work is done to its end, only the rows are left out
            }
            break;
        }
        let mut cells = Vec::with_capacity(columns.len());
        for column in 0..columns.len() {
            let (value, short) = cell(row.get_ref(column)?);
            size += value[1].as_str().map_or(4, str::len);
            cut |= short;
            cells.push(value);
        }
        rows.push(Value::Array(cells));
    }
    drop(found);
    let answer = json!({ "columns": columns, "rows": rows, "more": more, "cut": cut });
    Ok((answer, changes))
}

/// Tables and views by name with their columns; the number of rows only for tables, since a view is a query of any
/// length.
fn tables(connection: &Connection) -> Result<Vec<Value>, Error> {
    let mut list = connection.prepare(
        "SELECT name, type FROM sqlite_schema WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite\\_%' \
         ESCAPE '\\' ORDER BY type, name",
    )?;
    let names = list
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<(String, String)>, Error>>()?;
    let mut out = Vec::new();
    for (name, kind) in names {
        // A view on a table that is gone has no columns to show.
        let columns = connection
            .prepare("SELECT name, type, pk FROM pragma_table_info(?1)")?
            .query_map([&name], |row| {
                Ok(json!({ "name": row.get::<_, String>(0)?, "type": row.get::<_, String>(1)?, "key": row.get::<_, i64>(2)? > 0 }))
            })?
            .collect::<Result<Vec<Value>, Error>>()
            .unwrap_or_default();
        let quoted = format!("\"{}\"", name.replace('"', "\"\""));
        let rows = (kind == "table")
            .then(|| {
                connection
                    .query_row(&format!("SELECT count(*) FROM {quoted}"), [], |row| {
                        row.get::<_, i64>(0)
                    })
                    .ok()
            })
            .flatten();
        out.push(json!({ "name": name, "quoted": quoted, "kind": kind, "columns": columns, "rows": rows }));
    }
    Ok(out)
}

/// What SQLite asks of its surroundings: the page gave it with the call.
#[cfg(target_arch = "wasm32")]
mod host {
    use std::cell::{Cell, RefCell};

    thread_local! {
        static NOW: Cell<Option<i64>> = const { Cell::new(None) };
        static SEED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    pub fn now(ms: Option<i64>) {
        NOW.set(ms);
    }
    pub fn seed(bytes: Vec<u8>) {
        SEED.set(bytes);
    }

    // SAFETY (all four): no other definition of the name is in the module, the signature is the one
    // `sqlite-wasm-rs` declares, and it alone calls them: `exports.py` takes the names off the module's exports.
    #[unsafe(no_mangle)]
    extern "C" fn sqlite_wasm_sleep(_: u32) {}
    #[unsafe(no_mangle)]
    extern "C" fn sqlite_wasm_now_ms(out: &mut i64) -> i32 {
        NOW.get().map_or(1, |now| {
            *out = now;
            0
        })
    }
    #[unsafe(no_mangle)]
    extern "C" fn sqlite_wasm_random(out: *mut u8, length: usize) -> i32 {
        SEED.with_borrow_mut(|seed| {
            if out.is_null() || seed.len() < length {
                return 1;
            }
            let given = seed.split_off(seed.len() - length);
            // SAFETY: the caller gives `length` bytes of its own to write to; `given` has as many.
            unsafe { out.copy_from_nonoverlapping(given.as_ptr(), length) };
            0
        })
    }
    /// The page gives no time zone: SQLite says that local time is not available.
    #[unsafe(no_mangle)]
    extern "C" fn sqlite_wasm_tz_offset(_: i64, _: &mut i32) -> i32 {
        1
    }
}
/// Elsewhere SQLite asks the system.
#[cfg(not(target_arch = "wasm32"))]
mod host {
    pub fn now(_: Option<i64>) {}
    pub fn seed(_: Vec<u8>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = concat!(
        include_str!("../../sample/data/schema.sql"),
        include_str!("../../sample/data/rows.sql")
    );

    fn open() -> Database {
        let mut database = Database::default();
        let tables = database
            .call("database.open", &json!({ "sql": SAMPLE }))
            .unwrap()["tables"]
            .clone();
        assert_eq!(tables[0]["name"], "books");
        assert_eq!(tables[0]["columns"][0]["key"], true);
        database
    }
    fn run(database: &mut Database, sql: &str) -> Value {
        database
            .call("database.run", &json!({ "sql": sql }))
            .unwrap()
    }

    #[test]
    fn rows_come_with_their_names_and_kinds() {
        let mut d = open();
        let answer = run(&mut d, "SELECT 1 AS a, 2.0, NULL, 'ü', x'00ff', 9e999");
        assert_eq!(answer["columns"][0], "a");
        assert_eq!(
            answer["rows"],
            json!([[
                ["n", "1"],
                ["n", "2.0"],
                null,
                ["t", "ü"],
                ["b", "BLOB, 2 bytes"],
                ["n", "Inf"]
            ]])
        );
        assert_eq!(
            run(&mut d, "UPDATE books SET price = 1")["changes"],
            run(&mut d, "SELECT count(*) FROM books")["rows"][0][0][1]
                .as_str()
                .unwrap()
                .parse::<i64>()
                .unwrap()
        );
        assert_eq!(
            run(&mut d, "SELECT * FROM books WHERE 0")["rows"],
            json!([])
        );
    }

    #[test]
    fn an_error_has_the_words_of_sqlite_and_its_place() {
        let mut d = open();
        let answer = run(&mut d, "SELECT '😀ü', titel FROM books");
        assert_eq!(
            (&answer["error"], &answer["place"]),
            (&json!("no such column: titel"), &json!(14))
        );
        let answer = run(&mut d, "INSERT INTO books SELECT * FROM books");
        assert_eq!(answer["error"], "UNIQUE constraint failed: books.isbn");
        assert_eq!(answer["place"], Value::Null);
        assert!(run(&mut d, "SELECT 1")["error"].is_null());
    }

    #[test]
    fn limits_hold_and_are_said() {
        let mut d = open();
        let endless = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT";
        let answer = run(&mut d, &format!("{endless} i FROM n"));
        assert_eq!(
            (answer["rows"].as_array().unwrap().len(), &answer["more"]),
            (ROWS, &json!(true))
        );
        let answer = run(&mut d, "SELECT printf('%.*c', 400, 'ü')");
        assert_eq!(
            (
                answer["rows"][0][0][1].as_str().unwrap().chars().count(),
                &answer["cut"]
            ),
            (CELL + 1, &json!(true))
        );
        assert_eq!(
            run(&mut d, "SELECT zeroblob(2000000)")["error"],
            "string or blob too big"
        );
        run(&mut d, "PRAGMA max_page_count = 1000000");
        run(&mut d, "CREATE TABLE big (b)");
        let answer = run(
            &mut d,
            &format!("INSERT INTO big {endless} zeroblob(100000) FROM n"),
        );
        assert_eq!(answer["error"], "database or disk is full");
        assert_eq!(
            run(&mut d, "ATTACH ':memory:' AS other")["error"],
            "too many attached databases - max 0"
        );
        assert_eq!(
            run(&mut d, "SELECT count(*) FROM big")["rows"],
            json!([[["n", "0"]]])
        );
    }

    #[test]
    fn an_image_brings_back_what_was_committed() {
        let mut d = open();
        assert!(run(&mut d, "SELECT 1")["image"].is_null());
        run(&mut d, "CREATE TABLE mine (a)");
        assert!(run(&mut d, "INSERT INTO mine VALUES (1)")["image"].is_object());
        let image = d.image.clone();
        run(&mut d, "BEGIN");
        let answer = run(&mut d, "INSERT INTO mine VALUES (2)");
        assert_eq!(
            (&answer["open"], &answer["image"]),
            (&json!(true), &Value::Null)
        );
        assert!(run(&mut d, "COMMIT")["image"].is_object());
        assert!(image.starts_with(IMAGE));
        let mut again = Database::default();
        again.restore(&image).unwrap();
        assert_eq!(
            run(&mut again, "SELECT * FROM mine")["rows"],
            json!([[["n", "1"]]])
        );
        assert_eq!(run(&mut again, "INSERT INTO mine VALUES (3)")["changes"], 1);
        assert!(
            Database::default()
                .restore(&[IMAGE, &[7; 600]].concat())
                .is_err()
        );
    }

    #[test]
    fn a_trigger_is_one_statement() {
        let mut d = open();
        let script = "CREATE TRIGGER t AFTER DELETE ON books BEGIN DELETE FROM orders; SELECT 1; END;\nSELECT 2;";
        let split = crate::script::split_statements(script, crate::Dialect::Sqlite);
        assert_eq!(split.len(), 2);
        assert!(run(&mut d, &split[0].text)["error"].is_null());
    }
}
