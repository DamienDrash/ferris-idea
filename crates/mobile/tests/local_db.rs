//! SQLite and the SQL console of the local mode (`SPEC-0326` v11 AK-60 to AK-62).

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_mobile::{
    LocalProject, MobileError, SQL_ROWS_MAX, is_database_name, open_local_project,
};

fn project(dir: &Path) -> Arc<LocalProject> {
    let root = dir.join("p");
    fs::create_dir_all(&root).unwrap();
    open_local_project(
        root.to_string_lossy().into_owned(),
        dir.join("history").to_string_lossy().into_owned(),
    )
    .unwrap()
}

fn message(e: MobileError) -> String {
    match e {
        MobileError::Local(m) => m,
        other => panic!("not a local error: {other:?}"),
    }
}

#[test]
fn ak60_a_database_of_the_project_is_made_listed_and_queried() {
    let dir = tempfile::tempdir().unwrap();
    let p = project(dir.path());
    p.create_database("data/app.db".into()).unwrap_err();
    p.create_folder("data".into()).unwrap();
    p.create_database("data/app.db".into()).unwrap();
    assert!(
        p.create_database("data/app.db".into()).is_err(),
        "an existing file is kept"
    );

    let db = p.open_database("./data/app.db".into(), true).unwrap();
    assert_eq!(db.path(), "data/app.db");
    let made = db
        .run(
            "CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT NOT NULL, photo BLOB);
             INSERT INTO t (name, photo) VALUES ('ada', x'00ff'), ('bob', NULL);
             CREATE VIEW names AS SELECT name FROM t;"
                .into(),
        )
        .unwrap();
    assert_eq!((made.statements, made.changes), (3, 2));
    assert!(made.columns.is_empty());

    let tables = db.tables().unwrap();
    let names: Vec<_> = tables.iter().map(|t| (t.name.as_str(), t.view)).collect();
    assert_eq!(names, [("names", true), ("t", false)]);
    let t = &tables[1];
    assert_eq!(t.columns.len(), 3);
    assert_eq!(
        (t.columns[0].name.as_str(), t.columns[0].primary_key),
        ("id", 1)
    );
    assert!(t.columns[1].not_null);
    assert_eq!(t.columns[2].declared_type, "BLOB");

    let read = db
        .run(
            "UPDATE t SET name = 'cy' WHERE id = 2; SELECT id, name, photo FROM t ORDER BY id"
                .into(),
        )
        .unwrap();
    assert_eq!(read.statements, 2);
    assert_eq!(read.changes, 1);
    assert_eq!(read.columns, ["id", "name", "photo"]);
    assert_eq!(
        read.rows,
        [
            vec![
                Some("1".into()),
                Some("ada".into()),
                Some("<blob, 2 bytes>".into())
            ],
            vec![Some("2".into()), Some("cy".into()), None],
        ]
    );

    let many = db
        .run("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n LIMIT 5000) SELECT i FROM n".into())
        .unwrap();
    assert_eq!(many.rows.len(), SQL_ROWS_MAX as usize);
    assert!(many.truncated);
}

#[test]
fn ak61_read_only_unless_allowed_and_nothing_outside_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let p = project(dir.path());
    p.create_database("a.db".into()).unwrap();
    p.open_database("a.db".into(), true)
        .unwrap()
        .run("CREATE TABLE t (x); INSERT INTO t VALUES (1)".into())
        .unwrap();

    let ro = p.open_database("a.db".into(), false).unwrap();
    assert!(!ro.writable());
    assert_eq!(
        ro.run("SELECT x FROM t".into()).unwrap().rows,
        [vec![Some("1".into())]]
    );
    let refused = message(ro.run("INSERT INTO t VALUES (2)".into()).unwrap_err());
    assert!(
        refused.contains("statement 1") && refused.contains("read-only"),
        "{refused}"
    );

    // Neither ATTACH nor VACUUM INTO reaches a file outside the project.
    let rw = p.open_database("a.db".into(), true).unwrap();
    let outside = dir.path().join("outside.db");
    for sql in [
        format!("ATTACH DATABASE '{}' AS o", outside.display()),
        format!("VACUUM INTO '{}'", outside.display()),
    ] {
        assert!(rw.run(sql.clone()).is_err(), "{sql}");
    }
    assert!(!outside.exists());

    // A link, a path out of the project, a folder and a file that is not SQLite are refused.
    fs::write(dir.path().join("secret.db"), b"").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("secret.db"), dir.path().join("p/link.db")).unwrap();
    #[cfg(unix)]
    assert!(p.open_database("link.db".into(), false).is_err());
    assert!(p.open_database("../secret.db".into(), false).is_err());
    p.create_folder("dir".into()).unwrap();
    assert!(matches!(
        p.open_database("dir".into(), false),
        Err(MobileError::NotAFile(_))
    ));
    fs::write(
        dir.path().join("p/notes.txt"),
        "hello, not a database at all",
    )
    .unwrap();
    let not = message(p.open_database("notes.txt".into(), false).err().unwrap());
    assert!(not.contains("not a SQLite database"), "{not}");
}

#[test]
fn ak60_database_files_are_known_by_their_ending() {
    for yes in ["app.db", "Data.SQLITE", "x.sqlite3"] {
        assert!(is_database_name(yes), "{yes}");
    }
    for no in [".db", "db", "notes.txt", "app.db.txt", "sqlite"] {
        assert!(!is_database_name(no), "{no}");
    }
}

#[test]
fn ak62_a_failing_statement_stops_the_run_and_a_long_one_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let p = project(dir.path());
    p.create_database("a.db".into()).unwrap();
    let db = p.open_database("a.db".into(), true).unwrap();
    let failed = message(
        db.run("CREATE TABLE t (x); INSERT INTO t VALUES (1); SELEC nonsense; INSERT INTO t VALUES (2)".into())
            .unwrap_err(),
    );
    assert!(failed.starts_with("statement 3:"), "{failed}");
    let kept = db.run("SELECT count(*) FROM t".into()).unwrap();
    assert_eq!(
        kept.rows,
        [vec![Some("1".into())]],
        "those before it stay, those after never ran"
    );

    let long = Arc::clone(&db);
    let started = Instant::now();
    let running = std::thread::spawn(move || {
        long.run("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n".into())
    });
    std::thread::sleep(Duration::from_millis(300));
    db.cancel();
    let stopped = message(running.join().unwrap().unwrap_err());
    assert!(stopped.contains("stopped"), "{stopped}");
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(
        db.run("SELECT 1".into()).unwrap().rows,
        [vec![Some("1".into())]],
        "usable after"
    );
}
