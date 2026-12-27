//! The OBS-0026 gaps of ROADMAP M5.16 (F-051, F-052, F-054) in a window of the test harness, with
//! clicks on the drawn controls (found through the semantic tree) and real keys where a control has
//! no mark:
//!
//! - F-051: the result grid's value filter per column, its tree and text views (`SPEC-0099` v3
//!   AK-9) and the editable value of the side panel (`SPEC-0190` v4 behaviour 14), submitted to the
//!   database;
//! - F-052: the console bar (`SPEC-0093` v3 behaviours 9–13): Tx Auto/Manual, Commit and Rollback,
//!   the Cancel button ending a statement that would never end, the query history;
//! - F-054: a connection with an SSH tunnel and TLS files saved from the dialog's SSH/SSL page and
//!   shown again when it is edited (`SPEC-0108` v4, `SPEC-0016` v2); with `FERRIS_IDEA_TEST_PG` of the
//!   reference environment, the Database window reads its tables through a tunnel to a local `sshd`
//!   of the test (`ferris_idea_remote::testing::TestHost`; skipped with the reason without it).
//!
//! SQLite needs no server; F-051 and F-052 run wherever `sqlite3` is installed. Passwords go to a
//! test password folder (`test_store::use_dir`, one setting for the whole process, so the test has a
//! process of its own); the tunnel part needs `FERRIS_IDEA_TEST_SSH_CONFIG` naming `ssh_config` in a
//! folder of its own, where the test starts its `sshd` (the window's `ssh` reads that file instead
//! of the user's; a test cannot set the variable itself).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ferris_idea_database::SslMode;
use ferris_idea_workbench::result_model::SideView;
use ferris_idea_workbench::{
    Dialect, DialogPage, ResultView, ServicesView, ToolbarGroup, WorkbenchView, hit_targets,
    semantics,
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

type Bench = Entity<WorkbenchView>;

/// The test's own folder with `secrets` (passwords, mode 0700). Settings (and so the query
/// history) go to `target/test-config` already (`.cargo/config.toml`).
fn base() -> &'static Path {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("ferris-idea-obs0026-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("secrets")).unwrap();
        std::fs::set_permissions(base.join("secrets"), std::fs::Permissions::from_mode(0o700))
            .unwrap();
        ferris_idea_database::test_store::use_dir(base.join("secrets"));
        hit_targets::enable();
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        base
    })
}

fn has_sqlite() -> bool {
    std::process::Command::new("sqlite3")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn sqlite(db: &Path, sql: &str) -> String {
    let out = std::process::Command::new("sqlite3")
        .arg(db)
        .arg(sql)
        .output()
        .unwrap();
    assert!(out.status.success(), "{sql}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A workspace with the SQLite connection `shop` (table `people`) and an empty `q.sql`.
fn workspace(tag: &str) -> PathBuf {
    let root = base().join(tag);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    let root = root.canonicalize().unwrap();
    sqlite(
        &root.join("shop.db"),
        "create table people (id integer primary key, name text, note text); \
         insert into people values (1, 'Ada', null), (2, 'Linus', 'kernel'), (3, 'Ada', 'engines');",
    );
    std::fs::write(
        root.join(".ferris-idea/connections.toml"),
        format!(
            "[[connection]]\nid = \"shop\"\nname = \"shop\"\ndialect = \"sqlite\"\npath = \"{}\"\n",
            root.join("shop.db").display()
        ),
    )
    .unwrap();
    std::fs::write(root.join("q.sql"), "").unwrap();
    root
}

fn window(root: &Path, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext) {
    cx.executor().allow_parking();
    let dir = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&dir, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..1200 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("timed out: {what}");
}

/// Where the control `id` is drawn now, if it is.
fn drawn(cx: &mut VisualTestContext, id: &str) -> Option<gpui::Point<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let r = tree
            .iter()
            .find(|n| n.test_id() == Some(id))?
            .visible_bounds
            .filter(|r| r.w > 0. && r.h > 0.)?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    })
}

/// A real click in the middle of the drawn control `id`.
fn click(cx: &mut VisualTestContext, id: &str) {
    let at = drawn(cx, id).unwrap_or_else(|| panic!("{id} is drawn"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn services(bench: &Bench, cx: &mut VisualTestContext) -> Entity<ServicesView> {
    bench
        .read_with(cx, |b, _| b.services_view())
        .expect("the Services window shows the result")
}

fn output(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.services_view()
            .map(|v| v.read(cx).output_lines().join("\n"))
            .unwrap_or_default()
    })
}

/// Opens `q.sql` with the connection `shop` selected in the Database window.
fn open_console(bench: &Bench, cx: &mut VisualTestContext, root: &Path) {
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("q.sql"), window, cx);
        if b.database_view().is_none() {
            b.toggle_database(window, cx);
        }
    });
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        let view = b.database_view().expect("the Database window is open");
        view.update(cx, |v, cx| assert!(v.select_label("shop", cx)));
        b.focus_editor(window, cx);
    });
}

/// Replaces the console's text with `sql` and runs all of it with ⌘A ⌘↩.
fn start(bench: &Bench, cx: &mut VisualTestContext, sql: &str) {
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.set_text(sql, cx));
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_keystrokes("cmd-a cmd-enter");
    cx.run_until_parked();
}

fn idle(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, cx| {
        b.services_view().is_some_and(|v| !v.read(cx).running()) && !b.console_cancellable()
    })
}

fn run(bench: &Bench, cx: &mut VisualTestContext, sql: &str) {
    start(bench, cx, sql);
    until(cx, &format!("`{sql}` ran"), |cx| idle(bench, cx));
}

fn rows(bench: &Bench, cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    services(bench, cx).read_with(cx, |v, _| v.shown_rows())
}

/// The rows of `people` as another client sees them.
fn count(root: &Path) -> String {
    sqlite(&root.join("shop.db"), "select count(*) from people;")
}

/// F-051: value filter per column, tree and text view, the side panel's editable value.
#[gpui::test]
fn result_grid_value_filter_views_and_the_editable_value(cx: &mut TestAppContext) {
    base();
    if !has_sqlite() {
        eprintln!("skipped: no sqlite3 program");
        return;
    }
    let root = workspace("grid");
    let (bench, cx) = window(&root, cx);
    open_console(&bench, cx, &root);
    run(
        &bench,
        cx,
        "select id, name, note from people order by id;\n",
    );
    let view = services(&bench, cx);
    until(cx, "the result is editable", |cx| {
        view.read_with(cx, |v, _| v.shown_edits().is_some())
    });
    assert_eq!(rows(&bench, cx).len(), 3, "{}", output(&bench, cx));

    // The value list of `name` counts each value; unchecking Ada keeps Linus and marks the column.
    view.update(cx, |v, cx| v.open_value_menu(Some(1), cx));
    assert_eq!(view.read_with(cx, |v, _| v.value_menu()), Some(1));
    assert_eq!(
        view.read_with(cx, |v, _| v.column_values(1)),
        [(Some("Ada".to_owned()), 2), (Some("Linus".to_owned()), 1)]
    );
    view.update(cx, |v, cx| v.toggle_value(1, Some("Ada".into()), cx));
    assert!(view.read_with(cx, |v, _| v.filters_column(1)));
    assert_eq!(
        rows(&bench, cx),
        [vec!["2".to_owned(), "Linus".into(), "kernel".into()]]
    );
    view.update(cx, |v, cx| {
        v.clear_values(Some(1), cx);
        v.open_value_menu(None, cx);
    });
    assert_eq!(
        rows(&bench, cx).len(),
        3,
        "Select all shows every row again"
    );

    // The text view draws the rows as a table, NULL as <null>; the tree view numbers the rows.
    // The toolbar offers the views (in its row, or in its ⋮ menu when the row is narrow); both
    // call the same action.
    let (row, more) = view.read_with(cx, |v, _| v.toolbar_groups(0));
    assert!(
        row.contains(&ToolbarGroup::View) || more.contains(&ToolbarGroup::View),
        "{row:?} {more:?}"
    );
    let switch = |cx: &mut VisualTestContext, id: &str| {
        view.update_in(cx, |v, window, cx| v.toolbar_action(id, window, cx));
        cx.run_until_parked();
    };
    switch(cx, "services-view-text");
    let text = view.read_with(cx, |v, _| {
        assert_eq!(v.result_view(), ResultView::Text);
        v.text_view()
    });
    assert!(
        text.lines().nth(1).is_some_and(|l| l.starts_with("| id |")),
        "{text}"
    );
    assert!(
        text.contains("| Linus") && text.contains("<null>"),
        "{text}"
    );
    switch(cx, "services-view-tree");
    view.update(cx, |v, cx| v.toggle_tree_row(0, cx));
    let lines = view.read_with(cx, |v, _| {
        assert_eq!(v.result_view(), ResultView::Tree);
        v.tree_lines()
    });
    assert_eq!(
        lines.len(),
        6,
        "three rows, the first open with three columns"
    );
    assert!(lines[0].text.starts_with("1 {id: "), "{}", lines[0].text);
    assert!(lines[1].text.starts_with("id: "), "{}", lines[1].text);
    switch(cx, "services-view-table");
    assert_eq!(
        view.read_with(cx, |v, _| v.result_view()),
        ResultView::Table
    );

    // The side panel's value is edited with keys and submitted.
    cx.update(|window, cx| window.focus(&view.read(cx).focus(), cx));
    view.update_in(cx, |v, window, cx| {
        v.select_cell(1, 2, cx);
        v.show_side(Some(SideView::Value), cx);
        v.start_value_edit(window, cx);
    });
    assert!(view.read_with(cx, |v, _| v.value_editing()));
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("kernel 6");
    cx.simulate_keystrokes("cmd-enter");
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.value_editing()));
    assert_eq!(
        view.read_with(cx, |v, _| v.shown_edits().map(|e| e.count())),
        Some(1)
    );
    view.update(cx, |v, cx| v.submit(cx));
    until(cx, "the change is committed", |cx| {
        view.read_with(cx, |v, _| v.note() == Some("1 change(s) committed"))
    });
    assert_eq!(
        sqlite(
            &root.join("shop.db"),
            "select note from people where id = 2;"
        ),
        "kernel 6"
    );
}

/// F-052: Tx Auto/Manual, Rollback and Commit, the Cancel button and the history from the console
/// bar.
#[gpui::test]
fn console_bar_transactions_cancel_and_history(cx: &mut TestAppContext) {
    base();
    if !has_sqlite() {
        eprintln!("skipped: no sqlite3 program");
        return;
    }
    let root = workspace("console");
    let (bench, cx) = window(&root, cx);
    open_console(&bench, cx, &root);
    run(&bench, cx, "select count(*) from people;\n");
    assert_eq!(bench.read_with(cx, |b, cx| b.console_mode(cx)), (false, 0));
    assert!(drawn(cx, "sql-commit").is_none(), "no Commit in Auto");

    // Manual: the insert waits in the console's transaction; Rollback takes it back.
    click(cx, "sql-tx");
    assert_eq!(bench.read_with(cx, |b, cx| b.console_mode(cx)), (true, 0));
    run(
        &bench,
        cx,
        "insert into people values (4, 'Grace', null);\n",
    );
    assert_eq!(
        bench.read_with(cx, |b, _| b.console_transaction()),
        (true, 1)
    );
    click(cx, "sql-rollback");
    until(cx, "rolled back", |cx| {
        output(&bench, cx).contains("Rolled back 1 statement(s)")
    });
    assert_eq!(count(&root), "3");
    assert!(drawn(cx, "sql-commit").is_none(), "nothing left to commit");

    // Commit makes it visible to everyone.
    run(
        &bench,
        cx,
        "insert into people values (4, 'Grace', null);\n",
    );
    assert_eq!(count(&root), "3", "not committed yet");
    click(cx, "sql-commit");
    until(cx, "committed", |cx| {
        output(&bench, cx).contains("Committed 1 statement(s)")
    });
    assert_eq!(count(&root), "4");

    // Back to Auto. ■ is drawn and does nothing while no statement runs.
    click(cx, "sql-tx");
    assert_eq!(bench.read_with(cx, |b, cx| b.console_mode(cx)), (false, 0));
    assert!(drawn(cx, "sql-cancel").is_some());
    assert!(!bench.read_with(cx, |b, _| b.console_cancellable()));
    click(cx, "sql-cancel");
    let status = bench.read_with(cx, |b, _| b.status_note().map(str::to_owned));
    assert!(
        !status.as_deref().is_some_and(|s| s.contains("Cancel")),
        "{status:?}"
    );

    // A statement that never ends runs on a thread of its own; ■ ends it with the database's own
    // error, and the console takes the next statement (SPEC-0093 v3 behaviour 12, hand test 230).
    start(
        &bench,
        cx,
        "with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c;\n",
    );
    until(cx, "the endless statement runs", |cx| {
        bench.read_with(cx, |b, _| b.console_cancellable())
    });
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(
        bench.read_with(cx, |b, _| b.console_cancellable()),
        "it still runs"
    );
    click(cx, "sql-cancel");
    until(cx, "the cancelled statement ended", |cx| idle(&bench, cx));
    let said = output(&bench, cx).to_lowercase();
    assert!(said.contains("interrupt"), "{said}");
    until(cx, "the cancel is reported", |cx| {
        bench.read_with(cx, |b, _| b.status_note() == Some("Cancel request sent"))
    });
    run(&bench, cx, "select count(*) from people;\n");
    assert_eq!(rows(&bench, cx), [["4"]]);

    // The history lists what ran, newest first; a pick puts it into the editor.
    click(cx, "sql-history");
    assert!(bench.read_with(cx, |b, _| b.history_open()));
    let entries = bench.read_with(cx, |b, _| b.history_entries());
    let sql: Vec<&str> = entries.iter().map(|e| e.sql.as_str()).collect();
    assert!(
        sql.iter()
            .any(|s| s.starts_with("insert into people values (4")),
        "{sql:?}"
    );
    assert!(
        sql.iter()
            .any(|s| s.starts_with("select count(*) from people")),
        "{sql:?}"
    );
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.set_text("", cx));
    let first = entries[0].sql.clone();
    bench.update_in(cx, |b, window, cx| b.pick_history(0, window, cx));
    assert!(!bench.read_with(cx, |b, _| b.history_open()));
    assert_eq!(editor.read_with(cx, |e, _| e.state.buffer.text()), first);
    // The history is kept in the settings folder, here the test's own.
    let file = ferris_idea_database::history_file(&root, "shop").unwrap();
    assert!(
        file.components().any(|c| c.as_os_str() == "test-config"),
        "{}",
        file.display()
    );
    until(
        cx,
        "the history is written into the test's settings folder",
        |_| file.exists(),
    );
}

/// F-054: SSH tunnel and TLS files from the dialog's SSH/SSL page; the tunnel in use with the
/// reference PostgreSQL.
#[gpui::test]
fn connections_with_an_ssh_tunnel_and_tls_files(cx: &mut TestAppContext) {
    base();
    let root = base().join("connections");
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let files = root.join("tls");
    std::fs::create_dir_all(&files).unwrap();
    for f in ["ca.pem", "client.pem", "client.key"] {
        std::fs::write(files.join(f), "test file, no key material\n").unwrap();
    }
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
    dialog.update_in(cx, |d, window, cx| {
        d.set_dialect(Dialect::PostgreSql, cx);
        d.set_field("Name", "far", cx);
        d.set_field("Host", "db.internal", cx);
        d.set_field("Port", "5432", cx);
        d.set_field("Database", "shop", cx);
        d.set_field("User", "app", cx);
        d.set_page(DialogPage::SshSsl, window, cx);
        d.set_field("SSH host", "bastion", cx);
        d.set_field("SSH port", "2222", cx);
        d.set_field("SSH user", "ops", cx);
        d.set_field("CA file", &files.join("ca.pem").display().to_string(), cx);
        d.set_field(
            "Cert file",
            &files.join("client.pem").display().to_string(),
            cx,
        );
        d.set_field(
            "Key file",
            &files.join("client.key").display().to_string(),
            cx,
        );
    });
    cx.run_until_parked();
    // New connections check certificates and host names (SPEC-0016 v2, IMP-0370).
    let form = dialog.read_with(cx, |d, cx| d.form(cx));
    assert_eq!(form.ssl, SslMode::VerifyFull);
    assert_eq!(dialog.read_with(cx, |d, _| d.page()), DialogPage::SshSsl);
    dialog.update(cx, |d, cx| d.save(cx));
    until(cx, "the connection is saved", |cx| {
        bench.read_with(cx, |b, _| b.connection_dialog().is_none())
    });
    let saved = ferris_idea_database::load_profiles(&root).unwrap();
    let far = saved.iter().find(|p| p.name == "far").expect("saved");
    let ssh = far.ssh.as_ref().expect("an SSH tunnel");
    assert_eq!(
        (ssh.host.as_str(), ssh.port, ssh.user.as_deref()),
        ("bastion", Some(2222), Some("ops"))
    );
    assert_eq!(
        far.tls.ca_file.as_deref(),
        Some(files.join("ca.pem").as_path())
    );
    assert_eq!(
        far.tls.cert_file.as_deref(),
        Some(files.join("client.pem").as_path())
    );
    assert_eq!(
        far.tls.key_file.as_deref(),
        Some(files.join("client.key").as_path())
    );
    assert_eq!(far.ssl, SslMode::VerifyFull);

    // Edited again, the SSH/SSL page shows what was saved.
    let profile = far.clone();
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(Some(profile), window, cx)
    });
    cx.run_until_parked();
    let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
    let form = dialog.read_with(cx, |d, cx| d.form(cx));
    assert_eq!(form.extras.ssh, far.ssh);
    assert_eq!(form.extras.tls, far.tls);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    tunnel_to_the_reference_postgres(&bench, cx, &root);
}

/// With `FERRIS_IDEA_TEST_PG`: a connection to the reference PostgreSQL through the test `sshd`;
/// the Database window lists its tables, read through the tunnel.
fn tunnel_to_the_reference_postgres(bench: &Bench, cx: &mut VisualTestContext, root: &Path) {
    let Ok(url) = ferris_idea_core::product_var("FERRIS_IDEA_TEST_PG") else {
        eprintln!(
            "skipped (tunnel part): FERRIS_IDEA_TEST_PG not set (scripts/reference-env/db.sh start, \
             then the variables of scripts/ci-local.sh)"
        );
        return;
    };
    let Ok(config) = ferris_idea_core::product_var("FERRIS_IDEA_TEST_SSH_CONFIG") else {
        eprintln!(
            "skipped (tunnel part): FERRIS_IDEA_TEST_SSH_CONFIG not set (a path `<new folder>/ssh_config`)"
        );
        return;
    };
    let config = PathBuf::from(config);
    assert_eq!(
        config.file_name().and_then(|n| n.to_str()),
        Some("ssh_config")
    );
    let dir = config.parent().unwrap();
    // Never a folder with other files (such as the user's `~/.ssh`): the test writes keys there.
    assert!(
        std::fs::read_dir(dir).map_or(true, |mut d| d.next().is_none()),
        "FERRIS_IDEA_TEST_SSH_CONFIG must name a file in a new, empty folder: {}",
        dir.display()
    );
    std::fs::create_dir_all(dir).unwrap();
    let Some(host) = ferris_idea_remote::testing::TestHost::start(dir) else {
        eprintln!("skipped (tunnel part): sshd or ssh-keygen missing");
        return;
    };
    let same = |a: &str, b: &Path| std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok();
    assert!(
        host.target.extra.len() == 2
            && host.target.extra[0] == "-F"
            && same(&host.target.extra[1], &config),
        "the window's ssh reads the test's config: {:?}",
        host.target.extra
    );
    let password = ferris_idea_core::product_var("FERRIS_IDEA_TEST_PG_PASSWORD_FILE")
        .ok()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|p| p.trim().to_owned())
        .unwrap_or_default();
    let mut p = ferris_idea_database::ConnectionProfile::from_url("via ssh", &url).unwrap();
    p.ssh = Some(ferris_idea_database::SshTunnel {
        host: host.target.host.clone(),
        port: None,
        user: None,
    });
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
    dialog.update_in(cx, |d, window, cx| {
        d.set_dialect(Dialect::PostgreSql, cx);
        d.set_field("Name", "via ssh", cx);
        d.set_field("Host", p.host.as_deref().unwrap_or("127.0.0.1"), cx);
        d.set_field(
            "Port",
            &p.port.map(|n| n.to_string()).unwrap_or_default(),
            cx,
        );
        d.set_field("Database", p.database.as_deref().unwrap_or(""), cx);
        d.set_field("User", p.user.as_deref().unwrap_or(""), cx);
        d.set_field("Password", &password, cx);
        // The reference server has no TLS; the traffic stays inside the SSH tunnel.
        d.set_ssl(SslMode::Disable, cx);
        d.set_page(DialogPage::SshSsl, window, cx);
        d.set_field("SSH host", &host.target.host, cx);
    });
    dialog.update(cx, |d, cx| d.save(cx));
    until(cx, "the tunnelled connection is saved", |cx| {
        bench.read_with(cx, |b, _| b.connection_dialog().is_none())
    });
    let saved = ferris_idea_database::load_profiles(root).unwrap();
    assert!(
        saved.iter().any(|s| s.name == "via ssh" && s.ssh.is_some()),
        "{saved:?}"
    );
    bench.update_in(cx, |b, window, cx| {
        if b.database_view().is_none() {
            b.toggle_database(window, cx);
        }
    });
    let db = bench.read_with(cx, |b, _| b.database_view()).unwrap();
    db.update(cx, |v, cx| assert!(v.select_label("via ssh", cx)));
    cx.update(|window, cx| window.focus(&db.read(cx).focus(), cx));
    cx.simulate_keystrokes("right");
    until(cx, "the tables are read through the tunnel", |cx| {
        db.update(cx, |v, cx| {
            v.expand_all_tables(cx);
            v.visible()
                .iter()
                .any(|(depth, n, _)| *depth >= 2 && n == "item")
        })
    });
    drop(host);
}

/// Saves the connection `name` to the reference PostgreSQL with TLS through the dialog (SSL mode
/// verify-full, the CA file given) and runs `sql` in its console; returns the Output log.
fn tls_console(
    bench: &Bench,
    cx: &mut VisualTestContext,
    root: &Path,
    name: &str,
    (port, password): (&str, &str),
    ca: &Path,
    sql: &str,
) -> String {
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
    dialog.update_in(cx, |d, window, cx| {
        d.set_dialect(Dialect::PostgreSql, cx);
        d.set_field("Name", name, cx);
        d.set_field("Host", "localhost", cx);
        d.set_field("Port", port, cx);
        d.set_field("Database", "shop", cx);
        d.set_field("User", "ferris_tls", cx);
        d.set_field("Password", password, cx);
        d.set_page(DialogPage::SshSsl, window, cx);
        d.set_field("CA file", &ca.display().to_string(), cx);
    });
    cx.run_until_parked();
    let form = dialog.read_with(cx, |d, cx| d.form(cx));
    assert_eq!(form.ssl, SslMode::VerifyFull, "the dialog's default");
    dialog.update(cx, |d, cx| d.save(cx));
    until(cx, "the connection is saved", |cx| {
        bench.read_with(cx, |b, _| b.connection_dialog().is_none())
    });
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("q.sql"), window, cx);
        if b.database_view().is_none() {
            b.toggle_database(window, cx);
        }
    });
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        let view = b.database_view().expect("the Database window is open");
        view.update(cx, |v, cx| assert!(v.select_label(name, cx)));
        b.focus_editor(window, cx);
    });
    run(bench, cx, sql);
    output(bench, cx)
}

/// M5.16, `SPEC-0108`/`SPEC-0016`: a connection made in the dialog with a CA file really verifies
/// TLS against a throwaway PostgreSQL with TLS of the reference environment: with the right
/// CA the session is encrypted; with another CA the connection is refused with a readable
/// certificate error and does not fall back to plain text.
#[gpui::test]
fn a_ca_file_makes_the_connection_verify_tls(cx: &mut TestAppContext) {
    base();
    let (Ok(dir), Ok(port)) = (
        ferris_idea_core::product_var("FERRIS_IDEA_TEST_PG_TLS_DIR"),
        ferris_idea_core::product_var("FERRIS_IDEA_TEST_PG_TLS_PORT"),
    ) else {
        eprintln!(
            "skipped: no PostgreSQL with TLS (start the reference environment's one and set \
             FERRIS_IDEA_TEST_PG_TLS_DIR and FERRIS_IDEA_TEST_PG_TLS_PORT)"
        );
        return;
    };
    let dir = PathBuf::from(dir);
    let Ok(password) = std::fs::read_to_string(dir.join("test.pw")) else {
        eprintln!(
            "skipped: {} has no test.pw (the script is not running)",
            dir.display()
        );
        return;
    };
    let password = password.trim();
    let root = base().join("tls-window");
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("q.sql"), "").unwrap();
    let (bench, cx) = window(&root, cx);
    let who = (port.as_str(), password);

    // 1. The right CA: the connection opens, a row comes back and the server says encrypted.
    let log = tls_console(
        &bench,
        cx,
        &root,
        "tls",
        who,
        &dir.join("ca.pem"),
        "select ssl from pg_stat_ssl where pid = pg_backend_pid();\n",
    );
    assert!(!log.contains("error"), "{log}");
    let shown = rows(&bench, cx);
    assert_eq!(shown.len(), 1, "{shown:?} {log}");
    assert!(
        matches!(shown[0][0].as_str(), "t" | "true" | "TRUE"),
        "the server must see an encrypted session: {shown:?}"
    );

    // 2. Another CA's file, in a window of its own (a console keeps the connection it started
    // with): refused with a readable certificate error, no plain-text fallback.
    let other = base().join("tls-window-wrong");
    std::fs::create_dir_all(&other).unwrap();
    let other = other.canonicalize().unwrap();
    std::fs::write(other.join("q.sql"), "").unwrap();
    let (bench, cx) = window(&other, cx);
    let log = tls_console(
        &bench,
        cx,
        &other,
        "tls-wrong-ca",
        who,
        &dir.join("wrong-ca.pem"),
        "select 1;\n",
    );
    let lower = log.to_lowercase();
    assert!(
        lower.contains("certificate") && !lower.contains("— 1 row"),
        "a readable certificate error, no result: {log}"
    );
    eprintln!("refused with: {}", log.lines().last().unwrap_or_default());
    assert!(
        !lower.contains(password),
        "the output never shows the password"
    );
}
