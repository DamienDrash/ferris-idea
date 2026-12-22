//! `SPEC-0310` AK-9 and behaviour 5 in a window of the test harness: store profiles of
//! `.ferris-idea/stores.toml` appear in the Database tool window after the SQL connections with
//! their system and address; a store that cannot be reached says why under its row; and, against
//! the throwaway MongoDB and Redis containers of the reference environment
//! (`scripts/reference-env/nosql.sh`, `FERRIS_IDEA_TEST_MONGO` / `FERRIS_IDEA_TEST_REDIS` with their
//! password files; skipped with the reason without them), expanding a store reads databases,
//! collections, indexes, sampled fields, key groups and the "more…" row of a key page larger than
//! 500 names in the background. The connection dialog's Driver line names a store's own client
//! library once MongoDB or Redis is chosen (behaviour 6; hand tests 211 and 212).
//!
//! Passwords go into a test password folder of this process (`test_store::use_dir`), never into
//! the user's keychain; the folder is one setting for the whole process, so the test has a process
//! of its own.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_database::Secret;
use ferris_idea_database::test_store::{DirStore, use_dir};
use ferris_idea_nosql::{MongoSession, RedisSession, StoreProfile};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::db_tree_model::Node;
use gpui::{Entity, TestAppContext, VisualTestContext, px};

type Rows = Vec<(usize, String, String)>;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-stores-window-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".ferris-idea")).unwrap();
    dir.canonicalize().unwrap()
}

fn window(
    root: &Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    cx.executor().allow_parking();
    let dir = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&dir, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        if b.database_view().is_none() {
            b.toggle_database(window, cx);
        }
    });
    cx.run_until_parked();
    (bench, cx)
}

fn rows(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Rows {
    bench.read_with(cx, |b, cx| {
        b.database_view()
            .map(|v| v.read(cx).visible())
            .unwrap_or_default()
    })
}

fn expand(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, node: Node) {
    bench.update(cx, |b, cx| {
        let view = b.database_view().expect("the Database window is open");
        view.update(cx, |v, cx| v.expand(node, cx));
    });
}

/// Waits (at most 30 s: the stores are read in the background) until `done` holds for the rows.
fn until(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    what: &str,
    done: impl Fn(&Rows) -> bool,
) -> Rows {
    for _ in 0..1200 {
        cx.run_until_parked();
        let shown = rows(bench, cx);
        if done(&shown) {
            return shown;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("timed out: {what}: {:#?}", rows(bench, cx));
}

fn position(shown: &Rows, depth: usize, name: &str) -> Option<usize> {
    shown.iter().position(|(d, n, _)| *d == depth && n == name)
}

/// The Driver line of the connection dialog as the semantic tree has it.
fn driver_line(cx: &mut VisualTestContext) -> Option<String> {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear();
        let tree = ferris_idea_workbench::semantics::tree(
            ferris_idea_workbench::semantics::window_id(window),
        )?;
        tree.iter()
            .find(|n| n.test_id() == Some("conn-driver"))
            .and_then(|n| n.name().map(str::to_owned))
    })
}

/// SPEC-0310 behaviour 6, SPEC-0108 v4 behaviour 9: hand tests 211 and 212 saw MongoDB and Redis
/// with the PostgreSQL driver.
#[gpui::test]
fn the_connection_dialog_names_a_stores_own_driver(cx: &mut TestAppContext) {
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let root = folder("driver");
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the dialog is open");
    dialog.update(cx, |d, cx| d.set_system("postgresql", cx));
    let sql = driver_line(cx).expect("the Driver line");
    assert_eq!(
        sql,
        format!(
            "Driver: {}",
            ferris_idea_database::driver_label(ferris_idea_workbench::Dialect::PostgreSql)
        )
    );
    for (id, library) in [
        ("mongodb", "mongodb (built in)"),
        ("redis", "redis-rs (built in)"),
    ] {
        dialog.update(cx, |d, cx| d.set_system(id, cx));
        assert_eq!(
            driver_line(cx).as_deref(),
            Some(format!("Driver: {library}").as_str()),
            "{id}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn store_profiles_are_listed_with_system_and_address(cx: &mut TestAppContext) {
    let root = folder("listed");
    let docs = StoreProfile::from_url("docs", "mongodb://127.0.0.1:1/shop").unwrap();
    let cache = StoreProfile::from_url("cache", "rediss://127.0.0.1:1/2").unwrap();
    ferris_idea_nosql::save_stores(&root, &[docs, cache]).unwrap();
    let (bench, cx) = window(&root, cx);

    let shown = until(&bench, cx, "both stores are listed", |r| {
        position(r, 0, "docs").is_some() && position(r, 0, "cache").is_some()
    });
    let detail = |name: &str| {
        shown
            .iter()
            .find(|(d, n, _)| *d == 0 && n == name)
            .map(|(_, _, detail)| detail.clone())
            .unwrap()
    };
    assert_eq!(detail("docs"), "MongoDB · 127.0.0.1:1/shop");
    assert_eq!(detail("cache"), "Redis · 127.0.0.1:1/2 · TLS");

    // Nothing listens on port 1: the reason is a row under the store; the address stays above.
    expand(&bench, cx, Node::Store(1, Vec::new()));
    let shown = until(&bench, cx, "the closed port is reported", |r| {
        position(r, 0, "cache")
            .and_then(|i| r.get(i + 1))
            .is_some_and(|(d, n, _)| *d == 1 && n.starts_with("Could not read it"))
    });
    assert_eq!(
        detail("cache"),
        shown[position(&shown, 0, "cache").unwrap()].2
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// The URL in `var` with its password file, or `None` after saying why the test is skipped.
fn live(var: &str) -> Option<(String, Secret)> {
    let Ok(url) = ferris_idea_core::product_var(var) else {
        eprintln!(
            "skipped: {var} not set (start the containers with `scripts/reference-env/nosql.sh \
             start` and export what `nosql.sh env` prints)"
        );
        return None;
    };
    let file = ferris_idea_core::product_var(&format!("{var}_PASSWORD_FILE"))
        .unwrap_or_else(|_| panic!("{var}_PASSWORD_FILE is needed with {var}"));
    let password = std::fs::read_to_string(file).unwrap();
    Some((url, Secret::new(password.trim())))
}

/// A private test password folder (mode 0700) that the window reads instead of the keychain.
fn secrets() -> DirStore {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-stores-window-secrets-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    DirStore::new(use_dir(dir))
}

fn block_on<T>(f: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}

#[gpui::test]
fn a_mongodb_store_shows_databases_collections_indexes_and_fields(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_MONGO") else {
        return;
    };
    let db = format!("ferris_idea_window_{}", std::process::id());
    let profile = StoreProfile::from_url("live docs", &url).unwrap();
    block_on(async {
        let mut s = MongoSession::connect(&profile, Some(password.clone()))
            .await
            .unwrap();
        s.run(&format!("use {db}"), 0, 50, false, None)
            .await
            .unwrap();
        s.run(
            "db.items.insertMany([{_id: 1, name: 'pen', price: 2}, {_id: 2, name: 'ink'}])",
            0,
            50,
            false,
            None,
        )
        .await
        .unwrap();
        s.run(
            "db.items.createIndex({name: 1}, {unique: true})",
            0,
            50,
            false,
            None,
        )
        .await
        .unwrap();
    });
    let root = folder("mongo");
    let store = secrets();
    ferris_idea_nosql::save_store(
        &root,
        profile.clone(),
        None,
        Some(password.expose()),
        &store,
    )
    .unwrap();
    let file = std::fs::read_to_string(root.join(ferris_idea_nosql::STORE_FILE)).unwrap();
    assert!(!file.contains(password.expose()), "no password in the file");
    let (bench, cx) = window(&root, cx);

    expand(&bench, cx, Node::Store(0, Vec::new()));
    until(&bench, cx, "the databases are read", |r| {
        position(r, 1, &db).is_some()
    });
    expand(&bench, cx, Node::Store(0, vec![db.clone()]));
    let shown = until(&bench, cx, "the collections are read", |r| {
        position(r, 2, "items").is_some()
    });
    assert_eq!(
        shown[position(&shown, 2, "items").unwrap()].2,
        "2 documents"
    );
    let items = vec![db.clone(), "items".to_owned()];
    expand(&bench, cx, Node::Store(0, items.clone()));
    until(&bench, cx, "indexes and fields", |r| {
        position(r, 3, "indexes").is_some() && position(r, 3, "fields").is_some()
    });
    let with = |g: &str| {
        let mut p = items.clone();
        p.push(g.to_owned());
        p
    };
    expand(&bench, cx, Node::Store(0, with("indexes")));
    expand(&bench, cx, Node::Store(0, with("fields")));
    let shown = until(&bench, cx, "the indexes and sampled fields are read", |r| {
        position(r, 4, "name_1").is_some() && position(r, 4, "price").is_some()
    });
    let detail = |name: &str| &shown[position(&shown, 4, name).unwrap()].2;
    assert!(detail("name_1").contains("unique"), "{}", detail("name_1"));
    assert_eq!(detail("price"), "int32 · in 1 sampled");
    assert_eq!(detail("name"), "string · in 2 sampled");

    block_on(async {
        let mut s = MongoSession::connect(&profile, Some(password))
            .await
            .unwrap();
        s.run(&format!("use {db}"), 0, 50, false, None)
            .await
            .unwrap();
        s.run("db.runCommand({dropDatabase: 1})", 0, 50, false, None)
            .await
            .unwrap();
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn a_redis_store_shows_key_groups_and_a_more_row_for_large_pages(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_REDIS") else {
        return;
    };
    // Database 7 of the container, so the keys do not mix with the live tests' database.
    let base = url.rsplit_once('/').map_or(url.as_str(), |(b, _)| b);
    let profile = StoreProfile::from_url("live cache", &format!("{base}/7")).unwrap();
    let prefix = format!("fiw{}", std::process::id());
    let script: String = (0..2000)
        .map(|n| format!("SET {prefix}:{n} v{n}\n"))
        .chain([format!("HSET {prefix}h f 1\n")])
        .collect();
    block_on(async {
        let mut s = RedisSession::connect(&profile, Some(password.clone()))
            .await
            .unwrap();
        s.run(&script, None, false).await.unwrap();
    });
    let root = folder("redis");
    let store = secrets();
    ferris_idea_nosql::save_store(
        &root,
        profile.clone(),
        None,
        Some(password.expose()),
        &store,
    )
    .unwrap();
    let (bench, cx) = window(&root, cx);

    expand(&bench, cx, Node::Store(0, Vec::new()));
    let shown = until(&bench, cx, "the databases with keys are read", |r| {
        position(r, 1, "db7").is_some()
    });
    assert_eq!(shown[position(&shown, 1, "db7").unwrap()].2, "2001 keys");
    expand(&bench, cx, Node::Store(0, vec!["7".into()]));
    let shown = until(&bench, cx, "the first key page is read", |r| {
        r.iter()
            .any(|(d, n, _)| *d == 2 && n.starts_with("more… (cursor "))
    });
    let group = format!("{prefix}:");
    let rows_of_db: Vec<&(usize, String, String)> =
        shown.iter().filter(|(d, _, _)| *d == 2).collect();
    // At most one page of 500 names: the group of the plain keys, perhaps the hash, then "more…".
    assert!(
        rows_of_db.iter().any(|(_, n, _)| *n == group),
        "{rows_of_db:#?}"
    );
    assert!(
        rows_of_db
            .last()
            .is_some_and(|(_, n, _)| n.starts_with("more…")),
        "{rows_of_db:#?}"
    );

    block_on(async {
        let mut s = RedisSession::connect(&profile, Some(password))
            .await
            .unwrap();
        s.run("FLUSHDB", None, true).await.unwrap();
    });
    let _ = std::fs::remove_dir_all(&root);
}
