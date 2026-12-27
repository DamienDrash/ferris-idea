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
//! AK-11: "more…" loads page after page until every key is there, once with clicks only and once
//! with keys only. AK-12: a saved store is edited in the dialog, opened with F4, the Edit button or
//! Properties, and saved with the mouse or the keyboard.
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
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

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
        window.draw(cx).clear(cx);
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

/// The middle of the drawn control `id`.
fn drawn(cx: &mut VisualTestContext, id: &str) -> Option<gpui::Point<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = ferris_idea_workbench::semantics::tree(
            ferris_idea_workbench::semantics::window_id(window),
        )?;
        let r = tree
            .iter()
            .find(|n| n.test_id() == Some(id))?
            .visible_bounds
            .filter(|r| r.w > 0. && r.h > 0.)?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    })
}

/// One click in the middle of the drawn control `id`.
fn click(cx: &mut VisualTestContext, id: &str) {
    let at = drawn(cx, id).unwrap_or_else(|| panic!("{id} is drawn"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn with_semantics() {
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
}

fn selected(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| {
        b.database_view()
            .and_then(|v| v.read(cx).selected_row_label())
    })
}

/// The store file's stores once `done` holds for them (saving runs in the background).
fn saved_stores(
    root: &Path,
    cx: &mut VisualTestContext,
    done: impl Fn(&[StoreProfile]) -> bool,
) -> Vec<StoreProfile> {
    for _ in 0..400 {
        cx.run_until_parked();
        let stores = ferris_idea_nosql::load_stores(root).unwrap();
        if done(&stores) {
            return stores;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!(
        "the change was not saved: {:#?}",
        ferris_idea_nosql::load_stores(root)
    );
}

/// SPEC-0310 v5 AK-12: with the keyboard alone, then with the mouse alone.
#[gpui::test]
fn a_saved_store_is_edited_in_the_dialog(cx: &mut TestAppContext) {
    with_semantics();
    let root = folder("edit");
    let mut docs = StoreProfile::from_url(
        "docs",
        "mongodb+srv://app@cluster.invalid/shop?replicaSet=rs0&w=majority",
    )
    .unwrap();
    docs.read_only = true;
    let cache = StoreProfile::from_url("cache", "redis://127.0.0.1:1/2").unwrap();
    ferris_idea_nosql::save_stores(&root, &[docs.clone(), cache.clone()]).unwrap();
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "both stores are listed", |r| r.len() == 2);
    bench.update_in(cx, |b, window, cx| {
        let focus = b.database_view().unwrap().read(cx).focus();
        window.focus(&focus, cx);
    });

    // Keyboard: ↓ to the store, F4, Tab to the Database field, type, Enter.
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&bench, cx).as_deref(), Some("docs"));
    cx.simulate_keystrokes("f4");
    cx.run_until_parked();
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("F4 opens the dialog");
    let form = dialog.read_with(cx, |d, cx| d.form(cx));
    assert_eq!(
        (
            form.name.as_str(),
            form.host.as_str(),
            form.port.as_str(),
            form.database.as_str(),
            form.user.as_str(),
            form.read_only
        ),
        ("docs", "cluster.invalid", "", "shop", "app", true)
    );
    let note = dialog.read_with(cx, |d, _| d.note().cloned());
    assert_eq!(
        note,
        Some((
            "Kept from the saved URL: mongodb+srv, replicaSet=rs0, w=majority".to_owned(),
            false
        ))
    );
    assert_eq!(
        dialog.read_with(cx, |d, cx| d.url(cx)).as_deref(),
        Some(docs.url.as_str())
    );
    cx.simulate_keystrokes("tab tab tab");
    cx.simulate_input("2");
    cx.simulate_keystrokes("enter");
    let stores = saved_stores(&root, cx, |s| s[0].url != docs.url);
    let database = stores[0].endpoint().unwrap().database.unwrap();
    assert!(
        database.contains('2'),
        "typed into the Database field: {database}"
    );
    assert_eq!(
        stores[0],
        StoreProfile {
            url: docs.url.replace("/shop?", &format!("/{database}?")),
            ..docs
        }
    );
    assert_eq!(stores[1], cache, "the other store is untouched");
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_none()));

    // Mouse: click the store, the Edit button, Cancel; again, change and Save.
    click(cx, "db-row-cache");
    click(cx, "database-edit");
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_some()));
    click(cx, "conn-cancel");
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_none()));
    assert_eq!(ferris_idea_nosql::load_stores(&root).unwrap()[1], cache);
    click(cx, "db-row-cache");
    click(cx, "database-edit");
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the Edit button opens the dialog");
    dialog.update(cx, |d, cx| d.set_field("Port", "2", cx));
    click(cx, "conn-save");
    let stores = saved_stores(&root, cx, |s| s[1].url != cache.url);
    assert_eq!(
        stores[1],
        StoreProfile {
            url: "redis://127.0.0.1:2/2".into(),
            ..cache
        }
    );

    // Another database system is refused in the dialog; the file stays.
    click(cx, "db-row-cache");
    click(cx, "database-edit");
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the dialog is open");
    dialog.update(cx, |d, cx| d.set_system("postgresql", cx));
    click(cx, "conn-save");
    for _ in 0..400 {
        cx.run_until_parked();
        let note = dialog.read_with(cx, |d, _| d.note().cloned());
        if note.is_some_and(|(text, error)| error && text.contains("keeps its database system")) {
            assert_eq!(ferris_idea_nosql::load_stores(&root).unwrap(), stores);
            assert!(!root.join(".ferris-idea/connections.toml").exists());
            let _ = std::fs::remove_dir_all(&root);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the change of system was not refused");
}

/// SPEC-0108 v15 AK-28: every step of a new store with keys alone.
#[gpui::test]
fn the_connection_dialog_is_used_with_keys_alone(cx: &mut TestAppContext) {
    with_semantics();
    let root = folder("dialog-keys");
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        let focus = b.database_view().unwrap().read(cx).focus();
        window.focus(&focus, cx);
    });
    cx.simulate_keystrokes("cmd-n");
    cx.run_until_parked();
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("⌘N opens the dialog");
    let button = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        dialog.update_in(cx, |d, window, _| d.focused_button(window))
    };
    let walk = |cx: &mut VisualTestContext, key: &str, to: &str| {
        for _ in 0..30 {
            if button(cx) == Some(to) {
                return;
            }
            cx.simulate_keystrokes(key);
        }
        panic!("{key} never reaches {to}");
    };
    let form = |cx: &mut VisualTestContext| dialog.read_with(cx, |d, cx| d.form(cx));

    walk(cx, "shift-tab", "conn-system");
    cx.simulate_keystrokes("space");
    cx.simulate_input("redis");
    cx.simulate_keystrokes("enter");
    assert_eq!(form(cx).system.as_deref(), Some("redis"));
    cx.simulate_input("cache");
    cx.simulate_keystrokes("tab cmd-a");
    cx.simulate_input("127.0.0.1");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("1");

    // Space and Enter go from mode to mode; a held key does not.
    walk(cx, "tab", "conn-ssl");
    let first = form(cx).ssl;
    let held = gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
        is_held: true,
        prefer_character_input: false,
    };
    cx.simulate_event(held);
    assert_eq!(form(cx).ssl, first);
    for key in ["space", "enter", "space", "enter", "space"] {
        if form(cx).ssl == ferris_idea_database::SslMode::Disable {
            break;
        }
        cx.simulate_keystrokes(key);
    }
    assert_eq!(form(cx).ssl, ferris_idea_database::SslMode::Disable);
    assert_eq!(button(cx), Some("conn-ssl"), "the focus stays");
    cx.simulate_keystrokes("tab space");
    assert_eq!(button(cx), Some("conn-read-only"));
    assert!(form(cx).read_only);

    // "Use verify-full" goes when it is pressed; the focus goes to the mode it chose.
    cx.simulate_keystrokes("tab space");
    assert_eq!(form(cx).ssl, ferris_idea_database::SslMode::VerifyFull);
    assert_eq!(button(cx), Some("conn-ssl"));
    cx.simulate_keystrokes("space");
    assert_eq!(form(cx).ssl, ferris_idea_database::SslMode::Disable);

    // All stops, once around and back again.
    let around = |cx: &mut VisualTestContext, key: &str| -> Vec<&'static str> {
        let mut seen = Vec::new();
        for _ in 0..40 {
            cx.simulate_keystrokes(key);
            match button(cx) {
                Some("conn-ssl") => return seen,
                stop => seen.extend(stop),
            }
        }
        panic!("{key} never comes back: {seen:?}");
    };
    let mut there = around(cx, "tab");
    assert_eq!(
        there,
        [
            "conn-read-only",
            "conn-ssl-stronger",
            "conn-test",
            "conn-cancel",
            "conn-save",
            "conn-system",
            "conn-system-export",
            "conn-system-share",
            "conn-page-general",
            "conn-page-ssh-ssl",
            "conn-page-options",
            "conn-color",
        ]
    );
    there.reverse();
    assert_eq!(around(cx, "shift-tab"), there);

    walk(cx, "tab", "conn-test");
    cx.simulate_keystrokes("enter");
    wait(cx, "the closed port is reported", |cx| {
        dialog
            .read_with(cx, |d, _| d.note().cloned())
            .is_some_and(|(_, error)| error)
    });
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_some()));
    walk(cx, "tab", "conn-save");
    cx.simulate_keystrokes("enter");
    let stores = saved_stores(&root, cx, |s| !s.is_empty());
    assert_eq!(
        (stores[0].name.as_str(), stores[0].read_only),
        ("cache", true)
    );
    assert_eq!(stores[0].summary(), "Redis · 127.0.0.1:1/0");

    // A click on a button leaves the focus in the field: Enter saves and presses nothing.
    until(&bench, cx, "the store is listed", |r| r.len() == 1);
    click(cx, "db-row-cache");
    click(cx, "database-edit");
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the Edit button opens the dialog");
    click(cx, "conn-read-only");
    let focused = dialog.update_in(cx, |d, window, _| d.focused_button(window));
    assert_eq!(focused, None);
    cx.simulate_keystrokes("enter");
    let stores = saved_stores(&root, cx, |s| !s[0].read_only);
    assert_eq!(stores[0].summary(), "Redis · 127.0.0.1:1/0");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0310 v9 AK-20: pasted with the keyboard; the button Save with the mouse.
#[gpui::test]
fn the_url_of_a_store_is_pasted_into_the_dialog(cx: &mut TestAppContext) {
    with_semantics();
    let root = folder("paste");
    let (bench, cx) = window(&root, cx);
    let open = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.open_connection_dialog(None, window, cx)
        });
        cx.run_until_parked();
        bench
            .read_with(cx, |b, _| b.connection_dialog())
            .expect("the dialog is open")
    };
    let dialog = open(cx);
    // Name, Host, Port, Database, User, Password, Comment, URL.
    let paste = |cx: &mut VisualTestContext, url: &str| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.to_owned()));
        cx.simulate_keystrokes("tab tab tab tab tab tab tab cmd-v enter");
        cx.simulate_keystrokes(
            "shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab",
        );
        cx.run_until_parked();
    };
    let note = |cx: &mut VisualTestContext| dialog.read_with(cx, |d, _| d.note().cloned());

    paste(cx, "mongodb://app:geheim@db.example/shop");
    let (text, error) = note(cx).expect("the reason");
    assert!(
        error && text.contains("must not contain a password"),
        "{text}"
    );
    assert!(!text.contains("geheim"));
    assert_eq!(dialog.read_with(cx, |d, cx| d.form(cx)).host, "localhost");

    let url = "mongodb+srv://app@cluster.invalid/shop?replicaSet=rs0";
    paste(cx, url);
    assert_eq!(
        note(cx),
        Some((
            "Fields taken from the URL, which also says: mongodb+srv, replicaSet=rs0".to_owned(),
            false
        ))
    );
    let form = dialog.read_with(cx, |d, cx| d.form(cx));
    assert_eq!(
        (
            form.system.as_deref(),
            form.host.as_str(),
            form.user.as_str()
        ),
        (Some("mongodb"), "cluster.invalid", "app")
    );
    assert_eq!(
        dialog.read_with(cx, |d, cx| d.url(cx)).as_deref(),
        Some(url)
    );
    cx.simulate_input("docs");
    click(cx, "conn-save");
    let stores = saved_stores(&root, cx, |s| !s.is_empty());
    assert_eq!(
        (stores[0].name.as_str(), stores[0].url.as_str()),
        ("docs", url)
    );

    // Another system chosen afterwards has nothing of the URL.
    let dialog = open(cx);
    dialog.update_in(cx, |d, window, cx| {
        d.set_field("Name", "cache", cx);
        d.set_field("URL", "mongodb://h.invalid/?replicaSet=rs0", cx);
        d.apply_url_field(cx);
        assert!(d.pasted().is_some());
        d.set_system("redis", cx);
        assert!(d.pasted().is_none());
        d.set_system("mongodb", cx);
        assert!(!d.url(cx).unwrap().contains("rs0"));
        let _ = window;
    });
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0108 v15 AK-29: 50 px less than the window that shows the dialog at its usual place.
#[gpui::test]
fn the_buttons_of_the_dialog_are_reached_in_a_low_window(cx: &mut TestAppContext) {
    with_semantics();
    let root = folder("low");
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the dialog is open");
    dialog.update(cx, |d, cx| d.set_system("redis", cx));
    cx.simulate_resize(gpui::size(px(1372.), px(1000.)));
    let high = drawn(cx, "conn-cancel").expect("a high window shows it");
    // Half the button and the padding under it end the dialog.
    let low = high.y + px(30. - 50.);
    cx.simulate_resize(gpui::size(px(1372.), low));
    let at = drawn(cx, "conn-cancel").expect("the button is not cut off");
    assert!(at.y < high.y - px(40.), "{at:?} {high:?}");
    click(cx, "conn-cancel");
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_none()));
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0310 v5 AK-11: 2001 keys need several pages of 500 names.
#[gpui::test]
fn the_more_row_loads_every_page_with_mouse_or_keyboard(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_REDIS") else {
        return;
    };
    with_semantics();
    // Database 8 of the container: the other tests use 0 and 7 at the same time.
    let base = url.rsplit_once('/').map_or(url.as_str(), |(b, _)| b);
    let profile = StoreProfile::from_url("paged cache", &format!("{base}/8")).unwrap();
    let script: String = (0..2000)
        .map(|n| format!("SET item:{n} v{n}\n"))
        .chain(["HSET single f 1\n".to_owned()])
        .collect();
    block_on(async {
        let mut s = RedisSession::connect(&profile, Some(password.clone()))
            .await
            .unwrap();
        s.run("FLUSHDB", None, true).await.unwrap();
        s.run(&script, None, false).await.unwrap();
    });
    let store = secrets();
    let level = vec!["8".to_owned()];
    let is_more = |n: &str| n.starts_with("more… (cursor ");
    for keyboard in [false, true] {
        let root = folder(if keyboard { "more-keys" } else { "more-mouse" });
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
        until(&bench, cx, "the databases", |r| {
            position(r, 1, "db8").is_some()
        });
        expand(&bench, cx, Node::Store(0, level.clone()));
        let mut shown = until(&bench, cx, "the first page", |r| {
            r.iter().any(|(d, n, _)| *d == 2 && is_more(n))
        });
        if keyboard {
            bench.update_in(cx, |b, window, cx| {
                let focus = b.database_view().unwrap().read(cx).focus();
                window.focus(&focus, cx);
            });
        }
        let mut pages = 1;
        while let Some(more) = shown.iter().find(|(_, n, _)| is_more(n)).cloned() {
            assert!(pages < 20, "the pages end: {shown:#?}");
            if keyboard {
                for _ in 0..shown.len() {
                    if selected(&bench, cx).is_some_and(|n| is_more(&n)) {
                        break;
                    }
                    cx.simulate_keystrokes("down");
                }
                // The row stays selected from page to page: the next Enter reads on.
                assert_eq!(selected(&bench, cx).as_ref(), Some(&more.1));
                cx.simulate_keystrokes("enter");
            } else {
                click(cx, &format!("db-row-{}", more.1));
            }
            shown = until(&bench, cx, "the next page", |r| {
                !r.contains(&more) && !r.iter().any(|(_, n, _)| n == "Loading more…")
            });
            pages += 1;
        }
        assert!(pages > 2, "several pages were read: {pages}");
        // Joined: one row per group with every key counted once.
        let keys: Vec<(&str, &str)> = shown
            .iter()
            .filter(|(d, _, _)| *d == 2)
            .map(|(_, n, detail)| (n.as_str(), detail.as_str()))
            .collect();
        assert_eq!(keys, [("item:", "2000 keys"), ("single", "hash")]);
        assert_eq!(selected(&bench, cx).as_deref(), Some("single"));
        let _ = std::fs::remove_dir_all(&root);
    }
    block_on(async {
        let mut s = RedisSession::connect(&profile, Some(password))
            .await
            .unwrap();
        s.run("FLUSHDB", None, true).await.unwrap();
    });
}

/// Waits (at most 30 s) until `done` holds for the window.
fn wait(cx: &mut VisualTestContext, what: &str, done: impl Fn(&mut VisualTestContext) -> bool) {
    for _ in 0..1200 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("timed out: {what}");
}

fn output(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    bench.read_with(cx, |b, cx| {
        b.services_view()
            .map(|v| v.read(cx).output_entries().to_vec())
            .unwrap_or_default()
    })
}

/// How many lines of Output contain `text`.
fn told(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, text: &str) -> usize {
    output(bench, cx)
        .iter()
        .filter(|(l, _)| l.contains(text))
        .count()
}

/// Replaces the text of the active console, with the caret at its end.
fn type_console(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_keystrokes("cmd-a backspace");
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            cx.simulate_keystrokes("enter");
        }
        cx.simulate_input(line);
    }
    cx.run_until_parked();
}

fn asks(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, _| b.sql_popup().is_some())
}

/// SPEC-0310 AK-14, with the mouse (the text itself is typed): the console opens from the toolbar,
/// ▶ runs, a question is refused and accepted with a click, the bar shows the database.
#[gpui::test]
fn a_mongodb_console_runs_by_mouse(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_MONGO") else {
        return;
    };
    with_semantics();
    let db = format!("ferris_idea_console_window_{}", std::process::id());
    let root = folder("mongo-console");
    let profile = StoreProfile::from_url("live docs", &url).unwrap();
    let store = secrets();
    ferris_idea_nosql::save_store(&root, profile, None, Some(password.expose()), &store).unwrap();
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "the store is listed", |r| r.len() == 1);
    click(cx, "db-row-live docs");
    click(cx, "database-console");
    let console = bench.read_with(cx, |b, _| b.active_path()).unwrap();
    assert!(console.ends_with("console.mongodb"), "{console:?}");

    for (text, answer) in [
        (format!("use {db}"), "switched to db"),
        (
            "db.items.insertMany([{_id: 1, name: 'pen'}, {_id: 2, name: 'ink'}])".into(),
            "insertedCount",
        ),
    ] {
        type_console(cx, &text);
        click(cx, "sql-run");
        wait(cx, answer, |cx| told(&bench, cx, answer) == 1);
    }
    assert_eq!(
        bench.read_with(cx, |b, _| b.store_console_database()),
        Some(db.clone())
    );
    // AK-15: names over the session.
    for (typed, offered) in [("db.it", "items"), ("db.items.find({na", "name")] {
        type_console(cx, typed);
        cx.simulate_keystrokes("ctrl-space");
        wait(cx, offered, |cx| suggestions(&bench, cx).is_some());
        assert_eq!(suggestions(&bench, cx).unwrap(), [offered]);
        cx.simulate_keystrokes("escape");
    }
    // Only the command at the caret runs.
    type_console(cx, "db.items.drop();\ndb.items.find({\nname: 'ink'})");
    click(cx, "sql-run");
    wait(cx, "the document", |cx| {
        told(&bench, cx, "1 document in") == 1
    });
    let shown = bench.read_with(cx, |b, cx| {
        b.services_view()
            .unwrap()
            .read(cx)
            .shown_result()
            .map(|r| (r.columns.clone(), r.rows.clone()))
    });
    assert_eq!(
        shown,
        Some((
            vec!["_id".into(), "name".into()],
            vec![vec![Some("2".into()), Some("ink".into())]]
        ))
    );

    type_console(cx, "db.items.deleteMany({})");
    click(cx, "sql-run");
    wait(cx, "the question", |cx| asks(&bench, cx));
    click(cx, "choice-row-1");
    wait(cx, "it did not run", |cx| {
        told(&bench, cx, "Not run: 1 command") == 1
    });
    click(cx, "sql-run");
    wait(cx, "the question again", |cx| asks(&bench, cx));
    click(cx, "choice-row-0");
    wait(cx, "both documents, so none was deleted before", |cx| {
        told(&bench, cx, "\"deletedCount\":2") == 1
    });

    type_console(cx, "db.runCommand({dropDatabase: 1})");
    click(cx, "sql-run");
    wait(cx, "the test database is dropped", |cx| {
        told(&bench, cx, "live docs> db.runCommand") == 1
    });
    type_console(cx, "show dbs");
    click(cx, "sql-run");
    wait(cx, "the databases", |cx| {
        told(&bench, cx, "live docs> show dbs") == 1
    });
    let left = output(&bench, cx).pop();
    assert!(
        matches!(&left, Some((l, false)) if l.contains("admin") && !l.contains(&db)),
        "the test database is gone: {left:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0310 AK-14, with the keyboard alone: the console opens with its key on the store's row, a
/// selection runs line by line and asks in the middle without repeating a line, Stop
/// Background Processes… stops a blocking command, and a read-only store refuses a write.
#[gpui::test]
fn a_redis_console_runs_by_keyboard(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_REDIS") else {
        return;
    };
    with_semantics();
    // Database 9 is this test's own; FLUSHDB empties only that one.
    let base = url.rsplit_once('/').map_or(url.as_str(), |(b, _)| b);
    let root = folder("redis-console");
    let store = secrets();
    let profile = StoreProfile::from_url("live cache", &format!("{base}/9")).unwrap();
    ferris_idea_nosql::save_store(&root, profile, None, Some(password.expose()), &store).unwrap();
    let mut locked = StoreProfile::from_url("locked", &format!("{base}/9")).unwrap();
    locked.read_only = true;
    ferris_idea_nosql::save_store(&root, locked, None, Some(password.expose()), &store).unwrap();
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "both stores are listed", |r| r.len() == 2);
    bench.update_in(cx, |b, window, cx| {
        let focus = b.database_view().unwrap().read(cx).focus();
        window.focus(&focus, cx);
    });
    let open_console = |cx: &mut VisualTestContext| {
        // The macOS keymap has ⌘ where the default one has Ctrl.
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-shift-f10"
        } else {
            "ctrl-shift-f10"
        });
        cx.run_until_parked();
    };
    cx.simulate_keystrokes("down");
    open_console(cx);
    let console = bench.read_with(cx, |b, _| b.active_path()).unwrap();
    assert!(console.ends_with("console.redis"), "{console:?}");

    type_console(cx, "INCR n\nFLUSHDB\nINCR n\nINCR n");
    cx.simulate_keystrokes("cmd-a cmd-enter");
    wait(cx, "FLUSHDB asks", |cx| asks(&bench, cx));
    // "Cancel" is chosen first; ↑ goes to "Run".
    cx.simulate_keystrokes("up enter");
    wait(cx, "all four lines", |cx| {
        told(&bench, cx, "(integer)") == 3
    });
    let answers: Vec<String> = output(&bench, cx).into_iter().map(|(l, _)| l).collect();
    assert_eq!(
        answers,
        [
            "live cache> INCR n",
            "(integer) 1",
            "live cache> FLUSHDB",
            "OK",
            "live cache> INCR n",
            "(integer) 1",
            "live cache> INCR n",
            "(integer) 2"
        ]
    );
    // AK-15: a key with a blank is offered and goes in with quotes.
    type_console(cx, "SET 'n of:x' 1");
    cx.simulate_keystrokes("cmd-enter");
    wait(cx, "the key is set", |cx| told(&bench, cx, "OK") == 2);
    type_console(cx, "GET n");
    cx.simulate_keystrokes("ctrl-space");
    wait(cx, "the keys", |cx| suggestions(&bench, cx).is_some());
    assert_eq!(suggestions(&bench, cx).unwrap(), ["n", "n of:x"]);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(console_text(&bench, cx), "GET \"n of:x\"");

    type_console(cx, "FLUSHDB");
    cx.simulate_keystrokes("cmd-enter");
    wait(cx, "FLUSHDB asks", |cx| asks(&bench, cx));
    cx.simulate_keystrokes("enter");
    wait(cx, "Enter alone does not run it", |cx| {
        told(&bench, cx, "Not run: 1 command") == 1
    });

    type_console(cx, "BLPOP none 60");
    cx.simulate_keystrokes("cmd-enter");
    wait(cx, "it can be stopped", |cx| {
        bench.read_with(cx, |b, _| b.console_cancellable())
    });
    // Stop Background Processes… lists the command; Enter stops it (SPEC-0061 behaviour 62).
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-f2"
    } else {
        "ctrl-shift-f2"
    });
    let listed = bench.read_with(cx, |b, _| b.compare_popup().is_some());
    assert!(listed, "the list of what runs opens");
    cx.simulate_keystrokes("enter");
    wait(cx, "the wait ended", |cx| {
        told(&bench, cx, "stopped waiting") == 1
    });
    type_console(cx, "DEL n");
    cx.simulate_keystrokes("cmd-enter");
    wait(cx, "the next run connects again", |cx| {
        told(&bench, cx, "(integer) 1") == 3
    });

    bench.update_in(cx, |b, window, cx| {
        let focus = b.database_view().unwrap().read(cx).focus();
        window.focus(&focus, cx);
    });
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&bench, cx).as_deref(), Some("locked"));
    open_console(cx);
    type_console(cx, "SET n 1");
    cx.simulate_keystrokes("cmd-enter");
    wait(cx, "the write is refused", |cx| {
        output(&bench, cx)
            .iter()
            .any(|(l, failed)| *failed && l.contains("read-only"))
    });
    type_console(cx, "EXISTS n");
    cx.simulate_keystrokes("cmd-enter");
    wait(cx, "nothing was written", |cx| {
        told(&bench, cx, "(integer) 0") == 1
    });
    let _ = std::fs::remove_dir_all(&root);
}

fn suggestions(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<Vec<String>> {
    bench.read_with(cx, |b, _| b.completion_items())
}

fn console_text(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity());
    editor.unwrap().read_with(cx, |e, _| e.state.buffer.text())
}

/// SPEC-0310 AK-15 without a session: commands, methods and operators are offered, and nothing is
/// connected (nothing listens on port 1, and no answer is waited for).
#[gpui::test]
fn a_store_console_completes_commands_without_a_session(cx: &mut TestAppContext) {
    with_semantics();
    let root = folder("complete-offline");
    let docs = StoreProfile::from_url("docs", "mongodb://127.0.0.1:1/shop").unwrap();
    let cache = StoreProfile::from_url("cache", "redis://127.0.0.1:1/2").unwrap();
    ferris_idea_nosql::save_stores(&root, &[docs, cache]).unwrap();
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "both stores are listed", |r| r.len() == 2);
    for (store, typed, offered, completed) in [
        ("cache", "GET a\nhgeta", "HGETALL", "GET a\nHGETALL"),
        ("docs", "db.a.find({$exi", "$exists", "db.a.find({$exists"),
        ("docs", "db.a.findO", "findOne", "db.a.findOne"),
    ] {
        click(cx, &format!("db-row-{store}"));
        click(cx, "database-console");
        type_console(cx, typed);
        cx.simulate_keystrokes("ctrl-space");
        wait(cx, offered, |cx| suggestions(&bench, cx).is_some());
        assert_eq!(suggestions(&bench, cx).unwrap(), [offered]);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        // The editor closes brackets by itself.
        let text = console_text(&bench, cx);
        assert!(text.starts_with(completed), "{text}");
        assert_eq!(bench.read_with(cx, |b, _| b.store_console_database()), None);
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0310 AK-14, results: pages, tree and JSON, once with clicks only and once with keys only.
/// The page comes from the database the command ran in, also after a `use`.
#[gpui::test]
fn documents_are_paged_and_shown_as_table_tree_and_json(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_MONGO") else {
        return;
    };
    with_semantics();
    let db = format!("ferris_idea_pages_window_{}", std::process::id());
    let root = folder("mongo-pages");
    let profile = StoreProfile::from_url("live docs", &url).unwrap();
    let store = secrets();
    ferris_idea_nosql::save_store(
        &root,
        profile.clone(),
        None,
        Some(password.expose()),
        &store,
    )
    .unwrap();
    block_on(async {
        let mut s = MongoSession::connect(&profile, Some(password))
            .await
            .unwrap();
        s.set_database(&db);
        let all: Vec<String> = (0..120)
            .map(|i| format!("{{_id: {i}, dim: {{w: {i}, l: ['x']}}}}"))
            .collect();
        let insert = format!("db.items.insertMany([{}])", all.join(","));
        s.run(&insert, 0, 50, false, None).await.unwrap();
    });
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "the store is listed", |r| r.len() == 1);
    click(cx, "db-row-live docs");
    click(cx, "database-console");
    let run = |cx: &mut VisualTestContext, text: &str, answer: &str, n: usize| {
        type_console(cx, text);
        cx.simulate_keystrokes("cmd-enter");
        wait(cx, answer, |cx| told(&bench, cx, answer) == n);
    };
    run(cx, &format!("use {db}"), "switched to db", 1);
    let services = bench.read_with(cx, |b, _| b.services_view()).unwrap();
    let first = |cx: &mut VisualTestContext| {
        services.read_with(cx, |v, _| {
            let label = v.page_text().unwrap_or_default();
            (label, v.shown_rows().first().map(|r| r[0].clone()))
        })
    };
    let page = |cx: &mut VisualTestContext, label: &str, id: &str| {
        let want = (label.to_owned(), Some(id.to_owned()));
        wait(cx, label, |cx| first(cx) == want);
    };
    let tree = |cx: &mut VisualTestContext| {
        services.read_with(cx, |v, _| {
            let rows = v.store_tree_rows();
            rows.into_iter().take(4).map(|r| r.1).collect::<Vec<_>>()
        })
    };
    const FIRST: &str = "Page 1 · 50 documents, more follow";
    const SECOND: &str = "Page 2 · 50 documents, more follow";
    const LAST: &str = "Page 3, the last · 20 documents";

    // Mouse.
    run(
        cx,
        "db.items.find().sort({_id: 1})",
        "First 50 documents",
        1,
    );
    // Another run replaces a result that is not pinned (SPEC-0190 behaviour 1).
    services.update(cx, |v, cx| v.toggle_pin(cx));
    run(cx, "use elsewhere", "switched to db", 2);
    services.update(cx, |v, cx| v.select_tab(1, cx));
    page(cx, FIRST, "0");
    click(cx, "services-next");
    page(cx, SECOND, "50");
    click(cx, "services-next");
    page(cx, LAST, "100");
    click(cx, "services-next");
    page(cx, LAST, "100");
    click(cx, "services-previous");
    page(cx, SECOND, "50");
    click(cx, "services-first");
    page(cx, FIRST, "0");
    assert_eq!(
        bench
            .read_with(cx, |b, _| b.store_console_database())
            .as_deref(),
        Some("elsewhere"),
        "the console stays where it is"
    );
    click(cx, "services-view-tree");
    click(cx, "store-tree-0");
    click(cx, "store-tree-2");
    assert_eq!(tree(cx), ["0", "_id", "dim", "w"]);
    click(cx, "store-tree-0");
    assert_eq!(tree(cx), ["0", "1", "2", "3"]);
    click(cx, "services-view-text");
    let json = services.read_with(cx, |v, _| v.text_view());
    assert!(json.trim_start().starts_with('[') && json.contains("\"w\": 49"));

    // Keyboard, in the same result.
    services.update_in(cx, |v, window, cx| window.focus(&v.focus(), cx));
    cx.simulate_keystrokes("pagedown");
    page(cx, SECOND, "50");
    cx.simulate_keystrokes("pageup");
    page(cx, FIRST, "0");
    // JSON → table → tree.
    cx.simulate_keystrokes("alt-shift-v alt-shift-v");
    cx.simulate_keystrokes("right down down right");
    assert_eq!(tree(cx), ["0", "_id", "dim", "w"]);
    cx.simulate_keystrokes("left left left");
    assert_eq!(tree(cx), ["0", "1", "2", "3"]);

    block_on(async {
        let (_, password) = live("FERRIS_IDEA_TEST_MONGO").unwrap();
        let mut s = MongoSession::connect(&profile, Some(password))
            .await
            .unwrap();
        s.set_database(&db);
        s.run("db.runCommand({dropDatabase: 1})", 0, 50, false, None)
            .await
            .unwrap();
    });
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0310 AK-12, removing: first with the keyboard alone, then with the mouse alone. The password
/// goes with the entry, and Properties opens the dialog from the same menu.
#[gpui::test]
fn a_store_is_removed_after_a_question(cx: &mut TestAppContext) {
    use ferris_idea_database::SecretStore as _;
    with_semantics();
    let root = folder("remove");
    let store = secrets();
    for name in ["docs", "cache", "kept"] {
        let profile = StoreProfile::from_url(name, "redis://127.0.0.1:1/2").unwrap();
        ferris_idea_nosql::save_store(&root, profile, None, Some("synthetic"), &store).unwrap();
    }
    let saved = ferris_idea_nosql::load_stores(&root).unwrap();
    let password = |i: usize| store.get(saved[i].secret.as_ref().unwrap()).unwrap();
    assert!(password(0).is_some() && password(1).is_some());
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "the stores are listed", |r| r.len() == 3);
    let asked = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| {
            b.database_view()
                .and_then(|v| v.read(cx).removing().map(str::to_owned))
        })
    };

    // Keyboard. Another key in between keeps the store.
    bench.update_in(cx, |b, window, cx| {
        let focus = b.database_view().unwrap().read(cx).focus();
        window.focus(&focus, cx);
    });
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&bench, cx).as_deref(), Some("docs"));
    cx.simulate_keystrokes("delete");
    assert_eq!(asked(cx).as_deref(), Some("docs"));
    cx.simulate_keystrokes("down up");
    assert_eq!(asked(cx), None);
    cx.simulate_keystrokes("delete delete");
    let left = saved_stores(&root, cx, |s| s.len() == 2);
    assert_eq!(left, saved[1..], "only the chosen store is gone");
    wait(cx, "the password is gone", |_| password(0).is_none());
    until(&bench, cx, "the row is gone", |r| r.len() == 2);

    // Mouse: the menu opens with a right click on the row, each time.
    let menu = |cx: &mut VisualTestContext, item: &str| {
        let at = drawn(cx, "db-row-cache").expect("the row is drawn");
        cx.simulate_mouse_down(at, gpui::MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, gpui::MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        assert!(bench.update_in(cx, |b, w, cx| b.choose_context_item(item, w, cx)));
        cx.run_until_parked();
    };
    menu(cx, "Properties");
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_some()));
    click(cx, "conn-cancel");
    menu(cx, "Delete…");
    assert_eq!(asked(cx).as_deref(), Some("cache"));
    assert_eq!(ferris_idea_nosql::load_stores(&root).unwrap().len(), 2);
    menu(cx, "Delete…");
    let left = saved_stores(&root, cx, |s| s.len() == 1);
    assert_eq!(left, saved[2..]);
    wait(cx, "its password is gone", |_| password(1).is_none());
    assert!(password(2).is_some(), "the kept store keeps its password");
    let _ = std::fs::remove_dir_all(&root);
}

/// A double click in the middle of the drawn control `id`.
fn double_click(cx: &mut VisualTestContext, id: &str) {
    let position = drawn(cx, id).unwrap_or_else(|| panic!("{id} is drawn"));
    let (modifiers, button) = (Modifiers::none(), gpui::MouseButton::Left);
    for click_count in 1..=2 {
        cx.simulate_event(gpui::MouseDownEvent {
            position,
            modifiers,
            button,
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position,
            modifiers,
            button,
            click_count,
        });
    }
    cx.run_until_parked();
}

/// Title of the shown tab, the line above its content, and the content as text.
fn shown_tab(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
) -> Option<(String, String, String)> {
    bench.read_with(cx, |b, cx| {
        let v = b.services_view()?.read(cx);
        let page = v.shown_store_page()?;
        (!page.reading).then(|| {
            let line = v.page_text().unwrap_or_default();
            (v.selected_tab(), line, v.text_view())
        })
    })
}

/// SPEC-0310 AK-16, once with double clicks and once with keys: a collection opens with its pages, a
/// key of every type opens, a changed key shows the new value when it is opened again, a console's
/// run leaves the tabs, and a store that was changed is not read through an old tab.
#[gpui::test]
fn collections_and_keys_open_with_mouse_or_keyboard(cx: &mut TestAppContext) {
    let (Some((docs_url, docs_pw)), Some((cache_url, cache_pw))) = (
        live("FERRIS_IDEA_TEST_MONGO"),
        live("FERRIS_IDEA_TEST_REDIS"),
    ) else {
        return;
    };
    with_semantics();
    let base = cache_url
        .rsplit_once('/')
        .map_or(cache_url.as_str(), |(b, _)| b);
    let cache = StoreProfile::from_url("cache", &format!("{base}/10")).unwrap();
    let docs = StoreProfile::from_url("docs", &docs_url).unwrap();
    let db = format!("ferris_idea_open_{}", std::process::id());
    let redis = |script: &str| {
        block_on(async {
            let mut s = RedisSession::connect(&cache, Some(cache_pw.clone()))
                .await
                .unwrap();
            s.run(script, None, true).await.unwrap();
        })
    };
    let mongo = |commands: &[String]| {
        block_on(async {
            let mut s = MongoSession::connect(&docs, Some(docs_pw.clone()))
                .await
                .unwrap();
            for command in commands {
                s.run(command, 0, 50, true, None).await.unwrap();
            }
        })
    };
    let many: Vec<String> = (0..60).map(|n| format!("{{_id: {n}}}")).collect();
    mongo(&[
        format!("use {db}"),
        format!("db.getCollection('a-b').insertMany([{}])", many.join(",")),
    ]);
    let keys = [
        ("hash", "hash · 1 field", "f: v"),
        ("list", "list · 2 elements", "0: a\n1: a"),
        ("set", "set · 1 member", "m"),
        ("stream", "stream · 1 entry", "1-1: f: v"),
        ("string", "string · 7 bytes", "{\n  \"a\": 1\n}"),
        ("zset", "sorted set · 1 member", "m: 1.5"),
    ];
    for keyboard in [false, true] {
        redis(
            "FLUSHDB\nHSET hash f v\nRPUSH list a a\nSADD set m\nXADD stream 1-1 f v\n\
             SET string '{\"a\":1}'\nZADD zset 1.5 m",
        );
        let root = folder(if keyboard { "open-keys" } else { "open-mouse" });
        let store = secrets();
        for (profile, pw) in [(&docs, &docs_pw), (&cache, &cache_pw)] {
            ferris_idea_nosql::save_store(&root, profile.clone(), None, Some(pw.expose()), &store)
                .unwrap();
        }
        let (bench, cx) = window(&root, cx);
        until(&bench, cx, "both stores are listed", |r| r.len() == 2);
        // Puts the selection on the row and opens it.
        let open = |cx: &mut VisualTestContext, name: &str, keys: &str| {
            if !keyboard {
                double_click(cx, &format!("db-row-{name}"));
                return;
            }
            bench.update_in(cx, |b, window, cx| {
                let focus = b.database_view().unwrap().read(cx).focus();
                window.focus(&focus, cx);
            });
            cx.simulate_keystrokes("home");
            for _ in 0..200 {
                if selected(&bench, cx).as_deref() == Some(name) {
                    break;
                }
                cx.simulate_keystrokes("down");
            }
            assert_eq!(selected(&bench, cx).as_deref(), Some(name));
            cx.simulate_keystrokes(keys);
            cx.run_until_parked();
        };
        let shows = |cx: &mut VisualTestContext, tab: &str, line: &str, text: &str| {
            wait(cx, tab, |cx| {
                shown_tab(&bench, cx)
                    .is_some_and(|(t, l, c)| t == tab && l.starts_with(line) && c.contains(text))
            });
        };

        open(cx, "docs", "right");
        until(&bench, cx, "the databases", |r| {
            position(r, 1, &db).is_some()
        });
        open(cx, &db, "right");
        until(&bench, cx, "the collection", |r| {
            position(r, 2, "a-b").is_some()
        });
        open(cx, "a-b", "f4");
        shows(
            cx,
            "a-b",
            "Page 1 · 50 documents, more follow",
            "\"_id\": 0",
        );
        if keyboard {
            cx.simulate_keystrokes("pagedown");
        } else {
            click(cx, "services-next");
        }
        shows(cx, "a-b", "Page 2, the last · 10 documents", "\"_id\": 50");

        open(cx, "cache", "right");
        until(&bench, cx, "the databases with keys", |r| {
            position(r, 1, "db10").is_some()
        });
        open(cx, "db10", "right");
        until(&bench, cx, "the keys", |r| position(r, 2, "zset").is_some());
        for (name, line, text) in keys {
            open(cx, name, "enter");
            shows(cx, name, line, text);
        }
        // Opened again it is read again, in the same tab.
        redis("SET string other EX 1000");
        open(cx, "string", "enter");
        shows(cx, "string", "string · 5 bytes · expires in ", "other");
        let tabs = |cx: &mut VisualTestContext| {
            bench.read_with(cx, |b, cx| {
                b.services_view().unwrap().read(cx).tab_titles().len()
            })
        };
        let open_tabs = tabs(cx);
        redis("DEL hash");
        open(cx, "hash", "enter");
        shows(cx, "hash", "The key does not exist", "");
        assert_eq!(tabs(cx), open_tabs);

        // The store points elsewhere now: the old tab reads nothing any more.
        let mut stores = ferris_idea_nosql::load_stores(&root).unwrap();
        stores[0].read_only = true;
        ferris_idea_nosql::save_stores(&root, &stores).unwrap();
        open(cx, "a-b", "f4");
        wait(cx, "it says why", |cx| {
            told(&bench, cx, "\"docs\" was changed or removed") == 1
        });
        shows(cx, "a-b", "Page 2, the last", "\"_id\": 50");
        let _ = std::fs::remove_dir_all(&root);
    }
    mongo(&[
        format!("use {db}"),
        "db.runCommand({dropDatabase: 1})".into(),
    ]);
}

/// SPEC-0310 AK-18, once with clicks (texts are typed) and once with keys alone: a change is written
/// only by "Write", after its command was shown; Enter, Esc and Cancel write nothing, somebody
/// else's change stays, and a read-only store refuses.
#[gpui::test]
fn values_are_changed_after_they_were_seen(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_REDIS") else {
        return;
    };
    with_semantics();
    let base = url.rsplit_once('/').map_or(url.as_str(), |(b, _)| b);
    let profile = StoreProfile::from_url("cache", &format!("{base}/11")).unwrap();
    let redis = |script: &str| -> Vec<String> {
        block_on(async {
            let mut s = RedisSession::connect(&profile, Some(password.clone()))
                .await
                .unwrap();
            let replies = s.run(script, None, true).await.unwrap();
            replies
                .iter()
                .map(|(_, r)| ferris_idea_nosql::render_reply(r))
                .collect()
        })
    };
    for keyboard in [false, true] {
        redis("FLUSHDB\nRPUSH list a b a");
        let root = folder(if keyboard { "edit-keys" } else { "edit-mouse" });
        let store = secrets();
        let pw = Some(password.expose());
        ferris_idea_nosql::save_store(&root, profile.clone(), None, pw, &store).unwrap();
        let (bench, cx) = window(&root, cx);
        until(&bench, cx, "the store is listed", |r| r.len() == 1);
        expand(&bench, cx, Node::Store(0, Vec::new()));
        until(&bench, cx, "the database", |r| {
            position(r, 1, "db11").is_some()
        });
        expand(&bench, cx, Node::Store(0, vec!["11".into()]));
        until(&bench, cx, "the key", |r| position(r, 2, "list").is_some());
        let shows = |cx: &mut VisualTestContext, text: &str| {
            wait(cx, text, |cx| {
                shown_tab(&bench, cx).is_some_and(|(_, _, c)| c == text)
            });
        };
        let act = |cx: &mut VisualTestContext, button: &str, keys: &str| {
            if keyboard {
                cx.simulate_keystrokes(keys);
                cx.run_until_parked();
            } else {
                click(cx, button);
            }
        };
        let seen = |cx: &mut VisualTestContext| {
            bench.read_with(cx, |b, cx| {
                b.services_view().and_then(|v| v.read(cx).seen_change())
            })
        };
        let cell = |cx: &mut VisualTestContext, row: usize, col: usize| {
            let services = bench.read_with(cx, |b, _| b.services_view().unwrap());
            services.update(cx, |v, cx| v.select_cell(row, col, cx));
        };
        let list = || redis("LRANGE list 0 9").remove(0);
        double_click(cx, "db-row-list");
        let whole = "0: a\n1: b\n2: a";
        shows(cx, whole);
        let before = list();

        // The third element, equal to the first: seen, refused with Enter, closed.
        cell(cx, 2, 1);
        act(cx, "store-remove", "cmd-backspace");
        let (words, command) = seen(cx).expect("the change is shown");
        assert!(words.contains("Element 2 of the list"), "{words}");
        assert_eq!(command.lines().count(), 2, "{command}");
        cx.simulate_keystrokes("enter");
        assert!(seen(cx).is_some(), "Enter alone writes nothing");
        act(cx, "store-change-cancel", "escape");
        assert_eq!(seen(cx), None);
        assert_eq!(list(), before);
        // Written: the third one goes, not the first.
        act(cx, "store-remove", "cmd-backspace");
        act(cx, "store-change-write", "cmd-enter");
        shows(cx, "0: a\n1: b");

        // A cell is edited; somebody else is faster.
        cell(cx, 1, 1);
        act(cx, "store-edit", "f2");
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("mine");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let (words, command) = seen(cx).expect("the change is shown");
        assert!(words.contains("from \"b\" to \"mine\""), "{words}");
        assert_eq!(command, "LSET list 1 mine");
        redis("LSET list 0 theirs");
        act(cx, "store-change-write", "cmd-enter");
        shows(cx, "0: theirs\n1: b");
        assert_eq!(told(&bench, cx, "changed since it was read"), 1);

        // A text is asked for, then the change is seen like any other.
        act(cx, "store-add", "cmd-n");
        cx.simulate_input("last one");
        act(cx, "store-change-next", "enter");
        let (_, command) = seen(cx).expect("the change is shown");
        assert_eq!(command, "RPUSH list \"last one\"");
        act(cx, "store-change-write", "cmd-enter");
        shows(cx, "0: theirs\n1: b\n2: last one");
        act(cx, "store-delete", "alt-shift-backspace");
        assert!(seen(cx).is_some_and(|(_, c)| c == "UNLINK list"));
        act(cx, "store-change-write", "cmd-enter");
        shows(cx, "");
        assert_eq!(redis("EXISTS list"), ["(integer) 0"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    // Read-only: neither a button nor a key begins a change.
    redis("FLUSHDB\nRPUSH list a");
    let root = folder("edit-read-only");
    let mut locked = profile.clone();
    locked.read_only = true;
    ferris_idea_nosql::save_store(&root, locked, None, Some(password.expose()), &secrets())
        .unwrap();
    let (bench, cx) = window(&root, cx);
    until(&bench, cx, "the store is listed", |r| r.len() == 1);
    expand(&bench, cx, Node::Store(0, Vec::new()));
    until(&bench, cx, "the database", |r| {
        position(r, 1, "db11").is_some()
    });
    expand(&bench, cx, Node::Store(0, vec!["11".into()]));
    until(&bench, cx, "the key", |r| position(r, 2, "list").is_some());
    double_click(cx, "db-row-list");
    wait(cx, "the value", |cx| {
        shown_tab(&bench, cx).is_some_and(|(_, _, c)| c == "0: a")
    });
    assert_eq!(drawn(cx, "store-delete"), None);
    let services = bench.read_with(cx, |b, _| b.services_view().unwrap());
    services.update(cx, |v, cx| v.select_cell(0, 1, cx));
    for keys in ["f2", "cmd-n", "cmd-backspace", "alt-shift-backspace"] {
        cx.simulate_keystrokes(keys);
        services.read_with(cx, |v, _| {
            assert!(!v.editing() && v.seen_change().is_none(), "{keys}");
            assert_eq!(v.note(), Some("The connection is read-only"), "{keys}");
        });
    }
    assert_eq!(redis("LRANGE list 0 9"), ["1) \"a\""]);
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0310 AK-18 for the cell of a document, once with clicks (texts are typed) and once with keys
/// alone: seen with both types, written only by "Write", never over somebody else's change; what
/// the cell cannot hold is refused with the reason.
#[gpui::test]
fn the_cell_of_a_document_is_changed_after_it_was_seen(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_MONGO") else {
        return;
    };
    with_semantics();
    let docs = StoreProfile::from_url("docs", &url).unwrap();
    let db = format!("ferris_idea_cell_{}", std::process::id());
    let mongo = |command: &str| -> String {
        block_on(async {
            let mut s = MongoSession::connect(&docs, Some(password.clone()))
                .await
                .unwrap();
            for c in [format!("use {db}").as_str(), command] {
                let reply = s.run(c, 0, 50, true, None).await.unwrap();
                if c == command {
                    return reply.to_json().to_string();
                }
            }
            unreachable!()
        })
    };
    for keyboard in [false, true] {
        mongo("db.runCommand({dropDatabase: 1})");
        mongo("db.items.insertOne({_id: 1, name: 'old', n: 1, big: {n: NumberLong(5)}})");
        let root = folder(if keyboard { "cell-keys" } else { "cell-mouse" });
        let pw = Some(password.expose());
        ferris_idea_nosql::save_store(&root, docs.clone(), None, pw, &secrets()).unwrap();
        let (bench, cx) = window(&root, cx);
        until(&bench, cx, "the store is listed", |r| r.len() == 1);
        expand(&bench, cx, Node::Store(0, Vec::new()));
        until(&bench, cx, "the database", |r| {
            position(r, 1, &db).is_some()
        });
        expand(&bench, cx, Node::Store(0, vec![db.clone()]));
        until(&bench, cx, "the collection", |r| {
            position(r, 2, "items").is_some()
        });
        double_click(cx, "db-row-items");
        let shows = |cx: &mut VisualTestContext, text: &str| {
            wait(cx, text, |cx| {
                shown_tab(&bench, cx).is_some_and(|(_, _, c)| c.contains(text))
            });
        };
        shows(cx, "\"name\": \"old\"");
        let seen = |cx: &mut VisualTestContext| {
            bench.read_with(cx, |b, cx| {
                b.services_view().and_then(|v| v.read(cx).seen_change())
            })
        };
        let services = bench.read_with(cx, |b, _| b.services_view().unwrap());
        // Types `text` into the cell of the only document and presses Enter.
        let edit = |cx: &mut VisualTestContext, col: usize, text: &str| {
            if keyboard {
                for _ in 0..8 {
                    let at = services.read_with(cx, |v, _| v.cursor());
                    let key = match at {
                        Some((0, k)) if k == col => break,
                        Some((_, k)) if k > col => "left",
                        _ => "right",
                    };
                    cx.simulate_keystrokes(key);
                }
                cx.simulate_keystrokes("f2");
            } else {
                double_click(cx, &format!("services-cell-0-{col}"));
            }
            assert!(services.read_with(cx, |v, _| v.editing()), "column {col}");
            cx.simulate_keystrokes("cmd-a");
            cx.simulate_input(text);
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        };
        let act = |cx: &mut VisualTestContext, button: &str, keys: &str| {
            if keyboard {
                cx.simulate_keystrokes(keys);
                cx.run_until_parked();
            } else {
                click(cx, button);
            }
        };
        let stored = || mongo("db.items.findOne({_id: 1})");
        let before = stored();

        edit(cx, 1, "5");
        let (words, command) = seen(cx).expect("the change is shown");
        assert!(
            words.contains("from \"old\" (string) to \"5\" (string)"),
            "a text stays a text: {words}"
        );
        assert!(command.starts_with("db.items.updateOne("), "{command}");
        cx.simulate_keystrokes("enter");
        assert!(seen(cx).is_some(), "Enter alone writes nothing");
        act(cx, "store-change-cancel", "escape");
        assert_eq!(seen(cx), None);
        assert_eq!(stored(), before);

        // Somebody else is faster: refused, and the tab is read again.
        edit(cx, 1, "mine");
        mongo("db.items.updateOne({_id: 1}, {$set: {name: 'theirs'}})");
        act(cx, "store-change-write", "cmd-enter");
        shows(cx, "\"name\": \"theirs\"");
        assert_eq!(told(&bench, cx, "changed since it was read"), 1);

        edit(cx, 1, "mine");
        act(cx, "store-change-write", "cmd-enter");
        shows(cx, "\"name\": \"mine\"");
        assert!(stored().contains("mine"), "{}", stored());

        // What the cell cannot hold: the key, a word for a number, a type the text does not show.
        let before = stored();
        for (col, text, why) in [
            (0, "2", "`_id` cannot be changed"),
            (2, "abc", "text stands in quotes"),
            (3, "{\"n\": 6}", "does not show all its types"),
        ] {
            edit(cx, col, text);
            assert_eq!(seen(cx), None, "{text}");
            let note = services.read_with(cx, |v, _| v.note().map(str::to_owned));
            assert!(note.as_ref().is_some_and(|n| n.contains(why)), "{note:?}");
        }
        assert_eq!(stored(), before);
        let _ = std::fs::remove_dir_all(&root);
    }
    mongo("db.runCommand({dropDatabase: 1})");
}

/// SPEC-0310 AK-11: a page that cannot be read keeps what is shown and says why in its row; the same
/// click or key reads on from the same place.
#[gpui::test]
fn a_page_that_cannot_be_read_is_tried_again(cx: &mut TestAppContext) {
    let Some((url, password)) = live("FERRIS_IDEA_TEST_REDIS") else {
        return;
    };
    use ferris_idea_database::SecretStore as _;
    with_semantics();
    let base = url.rsplit_once('/').map_or(url.as_str(), |(b, _)| b);
    let profile = StoreProfile::from_url("failing cache", &format!("{base}/12")).unwrap();
    let redis = |script: &str| {
        block_on(async {
            let mut s = RedisSession::connect(&profile, Some(password.clone()))
                .await
                .unwrap();
            s.run(script, None, true).await.unwrap();
        })
    };
    let keys: String = (0..1200).map(|n| format!("SET k{n} v\n")).collect();
    redis(&format!("FLUSHDB\n{keys}"));
    let store = secrets();
    let level = vec!["12".to_owned()];
    let names = |r: &Rows| {
        r.iter()
            .filter(|(d, n, _)| *d == 2 && n.starts_with('k'))
            .count()
    };
    let last = |r: &Rows| r.last().map(|(_, n, _)| n.clone()).unwrap_or_default();
    for keyboard in [false, true] {
        let root = folder(if keyboard { "fail-keys" } else { "fail-mouse" });
        let pw = Some(password.expose());
        ferris_idea_nosql::save_store(&root, profile.clone(), None, pw, &store).unwrap();
        let reference = ferris_idea_nosql::load_stores(&root).unwrap()[0]
            .secret
            .clone()
            .unwrap();
        let (bench, cx) = window(&root, cx);
        expand(&bench, cx, Node::Store(0, Vec::new()));
        until(&bench, cx, "the databases", |r| {
            position(r, 1, "db12").is_some()
        });
        expand(&bench, cx, Node::Store(0, level.clone()));
        let first = until(&bench, cx, "the first page", |r| {
            last(r).starts_with("more… (cursor ")
        });
        bench.update_in(cx, |b, window, cx| {
            let focus = b.database_view().unwrap().read(cx).focus();
            window.focus(&focus, cx);
        });
        let read_on = |cx: &mut VisualTestContext, row: &str| {
            if keyboard {
                cx.simulate_keystrokes("end enter");
            } else {
                // The wheel goes to the end of the list, then a click.
                let position = drawn(cx, "database-panel").expect("the panel is drawn");
                cx.simulate_event(gpui::ScrollEvent {
                    position,
                    delta: gpui::ScrollDelta::Lines(point(0., -10_000.)),
                    modifiers: Modifiers::none(),
                    touch_phase: gpui::TouchPhase::Moved,
                    source: Default::default(),
                });
                click(cx, &format!("db-row-{row}"));
            }
        };
        // The server refuses the next page.
        store
            .set(&reference, &Secret::new("not the password"))
            .unwrap();
        read_on(cx, &last(&first));
        let failed = until(&bench, cx, "the reason", |r| {
            last(r).starts_with("Could not read more")
        });
        assert_eq!(names(&failed), names(&first), "what was shown stays");
        store.set(&reference, &password).unwrap();
        read_on(cx, &last(&failed));
        let next = until(&bench, cx, "the next page", |r| names(r) > names(&first));
        let mut all: Vec<&String> = next.iter().map(|(_, n, _)| n).collect();
        let shown = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), shown, "no key twice: {next:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
    redis("FLUSHDB");
}
