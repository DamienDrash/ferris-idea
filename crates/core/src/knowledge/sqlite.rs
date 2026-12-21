//! Format 2 of the knowledge graph: the same records in an SQLite database beside the file of
//! format 1, and the move from format 1 (`SPEC-0372` v1.6 behaviour 17a, open point 30). Reading
//! opens the database read-only; every statement is fixed text with bound parameters; the SQLite
//! build loads no extension and the schema is not trusted.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};

use super::model::{Edge, Node, id_number};
use super::store::{FILE_KIND, KnowledgeStore, Stored, check_graph};

/// The schema version in `user_version`.
pub const SCHEMA: i64 = 1;

const CREATE: &str = "CREATE TABLE meta (name TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE node (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, key TEXT NOT NULL, record TEXT NOT NULL);
CREATE TABLE edge (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, from_id INTEGER NOT NULL,
    to_id INTEGER NOT NULL, record TEXT NOT NULL);
CREATE INDEX node_kind_key ON node (kind, key);
CREATE INDEX edge_from ON edge (from_id);
CREATE INDEX edge_to ON edge (to_id);";

/// The database of format 2 beside `file`, the file of format 1.
pub fn format2_file(file: &Path) -> PathBuf {
    file.with_extension("sqlite")
}

fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

/// Opens `file` read-only, or read-write when `write`; never creates it.
fn connect(file: &Path, write: bool) -> Result<Connection, String> {
    let mode = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let conn =
        Connection::open_with_flags(file, mode | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(err)?;
    conn.pragma_update(None, "trusted_schema", false)
        .map_err(err)?;
    if !write {
        conn.pragma_update(None, "query_only", true).map_err(err)?;
    }
    Ok(conn)
}

/// The schema version; refused when newer than this version reads.
fn schema(conn: &Connection) -> Result<i64, String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| format!("not a knowledge graph: {e}"))?;
    if version > SCHEMA {
        return Err(format!(
            "written by a newer Ferris IDEA, schema {version}; this version reads up to {SCHEMA}"
        ));
    }
    Ok(version)
}

fn meta(conn: &Connection, name: &str) -> Result<String, String> {
    conn.query_row(
        "SELECT value FROM meta WHERE name = ?1",
        params![name],
        |r| r.get(0),
    )
    .map_err(|e| format!("not a knowledge graph: no {name}: {e}"))
}

/// The counters and records of the database `file`.
fn read(file: &Path) -> Result<Stored, String> {
    let conn = connect(file, false)?;
    if schema(&conn)? == 0 {
        return Err("not a knowledge graph: the database has no schema".into());
    }
    if meta(&conn, "kind")? != FILE_KIND {
        return Err(format!(
            "not a knowledge graph: its kind is not `{FILE_KIND}`"
        ));
    }
    let number = |name: &str| -> Result<u64, String> {
        meta(&conn, name)?
            .parse()
            .map_err(|_| format!("not a knowledge graph: {name} is not a number"))
    };
    let mut doc = Stored {
        workspace: meta(&conn, "workspace")?,
        next_node: number("next_node")?,
        next_edge: number("next_edge")?,
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let rows = |sql: &str| -> Result<Vec<(u64, String)>, String> {
        let mut stmt = conn.prepare(sql).map_err(err)?;
        let found = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?
            .map(|r| r.map(|(k, t)| (u64::try_from(k).unwrap_or(0), t)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(found)
    };
    for (k, text) in rows("SELECT id, record FROM node ORDER BY id")? {
        let n: Node = serde_json::from_str(&text).map_err(|e| format!("node {k}: {e}"))?;
        if id_number(&n.id, 'n') != Some(k) {
            return Err(format!("node {k}: its record has the id {}", n.id));
        }
        doc.nodes.push(n);
    }
    for (k, text) in rows("SELECT id, record FROM edge ORDER BY id")? {
        let e: Edge = serde_json::from_str(&text).map_err(|e| format!("edge {k}: {e}"))?;
        if id_number(&e.id, 'e') != Some(k) {
            return Err(format!("edge {k}: its record has the id {}", e.id));
        }
        doc.edges.push(e);
    }
    Ok(doc)
}

/// Writes `doc` into `file` in one transaction, creating it owner-only; refuses a graph over the
/// limits or with a secret, a database of another workspace and one that is not a graph.
pub(super) fn write(
    file: &Path,
    doc: &Stored,
    has_secret: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    check_graph(doc, has_secret)?;
    if !file.exists() {
        if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
            crate::private_fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // An empty file is an empty database; created owner-only before SQLite opens it, so the
        // database and its journal are never readable by others.
        crate::private_fs::create_new(file).map_err(|e| e.to_string())?;
    }
    let mut conn = connect(file, true)?;
    let fresh = match schema(&conn)? {
        0 => {
            let tables: i64 = conn
                .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))
                .map_err(err)?;
            if tables > 0 {
                return Err("not a knowledge graph: the database has no schema".into());
            }
            true
        }
        _ => false,
    };
    if !fresh && meta(&conn, "workspace")? != doc.workspace {
        return Err(format!(
            "belongs to the workspace {}",
            meta(&conn, "workspace")?
        ));
    }
    let tx = conn.transaction().map_err(err)?;
    if fresh {
        tx.execute_batch(CREATE).map_err(err)?;
        tx.pragma_update(None, "user_version", SCHEMA)
            .map_err(err)?;
    }
    tx.execute("DELETE FROM node", []).map_err(err)?;
    tx.execute("DELETE FROM edge", []).map_err(err)?;
    {
        let mut put = tx
            .prepare("INSERT OR REPLACE INTO meta (name, value) VALUES (?1, ?2)")
            .map_err(err)?;
        for (name, value) in [
            ("kind", FILE_KIND.to_owned()),
            ("workspace", doc.workspace.clone()),
            ("next_node", doc.next_node.to_string()),
            ("next_edge", doc.next_edge.to_string()),
        ] {
            put.execute(params![name, value]).map_err(err)?;
        }
        let mut node = tx
            .prepare("INSERT INTO node (id, kind, key, record) VALUES (?1, ?2, ?3, ?4)")
            .map_err(err)?;
        for n in &doc.nodes {
            let k = id_number(&n.id, 'n').ok_or_else(|| format!("no node id {}", n.id))?;
            let text = serde_json::to_string(n).map_err(|e| e.to_string())?;
            node.execute(params![k as i64, n.kind.name(), n.key, text])
                .map_err(err)?;
        }
        let mut edge = tx
            .prepare(
                "INSERT INTO edge (id, kind, from_id, to_id, record) VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .map_err(err)?;
        for e in &doc.edges {
            let num = |id: &str, p| id_number(id, p).ok_or_else(|| format!("no id {id}"));
            let text = serde_json::to_string(e).map_err(|e| e.to_string())?;
            edge.execute(params![
                num(&e.id, 'e')? as i64,
                e.kind.name(),
                num(&e.from, 'n')? as i64,
                num(&e.to, 'n')? as i64,
                text
            ])
            .map_err(err)?;
        }
    }
    tx.commit().map_err(err)
}

impl KnowledgeStore {
    /// Reads the database `file` of format 2 for the workspace `root`; a missing database is an
    /// empty graph (behaviour 17a).
    pub fn open_format2(
        file: &Path,
        root: &Path,
        has_secret: &dyn Fn(&str) -> bool,
    ) -> KnowledgeStore {
        let mut store = KnowledgeStore::empty(file, root);
        if store.problems().is_empty() && file.exists() {
            match read(file) {
                Ok(doc) => store.admit(doc, has_secret),
                Err(why) => store.problem(format!("{}: {why}", file.display())),
            }
        }
        store
    }

    /// Writes the graph into its database of format 2 (behaviour 17a).
    pub fn save_format2(&self, has_secret: &dyn Fn(&str) -> bool) -> Result<(), String> {
        self.writable()?;
        write(self.file(), &self.stored(), has_secret)
            .map_err(|why| format!("{}: {why}", self.file().display()))
    }
}

/// Moves the file of format 1 `file` of the workspace `root` into its database of format 2
/// (behaviour 17a): written under a passing name, read back, renamed into place when it holds the
/// same graph, and only then the file of format 1 removed. Answers whether it moved; a missing
/// file or an existing database is left as it is, a file with a problem is an error.
pub fn migrate(
    file: &Path,
    root: &Path,
    has_secret: &dyn Fn(&str) -> bool,
) -> Result<bool, String> {
    let db = format2_file(file);
    if db.exists() || !file.exists() {
        return Ok(false);
    }
    let old = KnowledgeStore::open(file, root, has_secret);
    if !old.problems().is_empty() {
        return Err(format!(
            "not moved to format 2: {}",
            old.problems().join("; ")
        ));
    }
    let mut name = db.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let tmp = db.with_file_name(name);
    let _ = std::fs::remove_file(&tmp);
    let moved = write(&tmp, &old.stored(), has_secret).and_then(|()| {
        let back = KnowledgeStore::open_format2(&tmp, root, has_secret);
        if !back.problems().is_empty() {
            return Err(back.problems().join("; "));
        }
        if back.stored() != old.stored() {
            return Err("the database read back differs from the file".into());
        }
        std::fs::rename(&tmp, &db).map_err(|e| e.to_string())
    });
    if let Err(why) = moved {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: not moved to format 2: {why}", file.display()));
    }
    std::fs::remove_file(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(true)
}
