//! `SPEC-0008` v11 behaviour 21, AK-23 in a window of the test harness: which presses let the keyring
//! service run its own prompt. The prompt itself is tested on Linux in the database crate.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::{Dialect, WorkbenchView, hit_targets, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::db_refactor_retest::{until, window};

/// A project with the connection `shop` to a database file that is not there.
fn open(
    tag: &str,
    cx: &mut TestAppContext,
) -> (
    PathBuf,
    Entity<WorkbenchView>,
    &'static mut VisualTestContext,
) {
    let root = std::env::temp_dir().join(format!("ferris-idea-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(
        root.join(".ferris-idea/connections.toml"),
        "[[connection]]\nid = \"shop\"\nname = \"shop\"\ndialect = \"sqlite\"\npath = \"none/shop.db\"\n",
    )
    .unwrap();
    hit_targets::enable();
    let (bench, cx) = window(&root, cx);
    act(&bench, cx, "ActivateDatabaseToolWindow");
    (root, bench, cx)
}

fn act(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, name: &str) {
    let at = crate::sql_beta_handtests::rect(cx, name);
    let middle = point(px(at.x + at.w / 2.), px(at.y + at.h / 2.));
    cx.simulate_click(middle, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn ak23_save_and_test_ask_only_for_the_person(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("keyring-dialog", cx);
    act(&bench, cx, "FerrisIDEA.Database.NewDataSource");
    let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
    dialog.update(cx, |d, cx| {
        d.set_dialect(Dialect::Sqlite, cx);
        // The name is taken, so the dialog stays open after Save.
        d.set_field("Name", "shop", cx);
        d.set_field("File", "shop.db", cx);
    });
    cx.run_until_parked();
    let last = |cx: &mut VisualTestContext| {
        dialog.read_with(cx, |d, _| d.last_keyring().cloned().expect("pressed"))
    };

    for button in ["conn-test", "conn-save"] {
        semantics::synthesizing(|| click(cx, button));
        assert!(!last(cx).is_allowed(), "{button} by an agent");
        click(cx, button);
        assert!(last(cx).is_allowed(), "{button}");
    }
    semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    assert!(!last(cx).is_allowed(), "Enter by an agent");
    cx.simulate_keystrokes("enter");
    assert!(last(cx).is_allowed(), "Enter saves");
    dialog.update(cx, |d, cx| d.save(cx));
    assert!(!last(cx).is_allowed(), "saving without a press");

    // While the prompt of a press is open, another press starts nothing; closing takes it back.
    click(cx, "conn-test");
    let open = last(cx);
    open.mark_open(true);
    click(cx, "conn-save");
    cx.simulate_keystrokes("enter");
    assert!(last(cx).is_open(), "a second press was taken");
    assert!(!open.is_withdrawn());
    cx.simulate_keystrokes("escape");
    assert!(bench.read_with(cx, |b, _| b.connection_dialog().is_none()));
    assert!(open.is_withdrawn());
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn ak23_connect_and_retry_ask_only_for_the_person(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("keyring-tree", cx);
    let db = bench.read_with(cx, |b, _| b.database_view()).unwrap();
    let asks = |cx: &mut VisualTestContext| db.read_with(cx, |v, _| v.may_ask_keyring());
    let failed = |cx: &mut VisualTestContext| {
        until(cx, "the connection fails", |cx| {
            db.read_with(cx, |v, _| v.visible().iter().any(|r| r.1.contains("Retry")))
        });
    };
    let select = |cx: &mut VisualTestContext, row: &str| {
        db.update(cx, |v, cx| assert!(v.select_label(row, cx), "{row}"));
        cx.update(|window, cx| window.focus(&db.read(cx).focus(), cx));
    };
    assert!(!asks(cx), "nothing was pressed");

    // Connect.
    select(cx, "shop");
    cx.simulate_keystrokes("right");
    assert!(asks(cx), "opened by key");
    failed(cx);
    // Refresh and what reads the tree again by itself.
    click(cx, "database-refresh");
    assert!(!asks(cx), "Refresh");
    failed(cx);

    // Retry.
    let retry = db.read_with(cx, |v, _| {
        let rows = v.visible();
        rows.iter()
            .find(|r| r.1.contains("Retry"))
            .unwrap()
            .1
            .clone()
    });
    select(cx, &retry);
    semantics::synthesizing(|| cx.simulate_keystrokes("right"));
    assert!(!asks(cx), "Retry by an agent");
    failed(cx);
    select(cx, &retry);
    cx.simulate_keystrokes("right");
    assert!(asks(cx), "Retry by key");
    failed(cx);
    db.update(cx, |v, cx| v.reload_keeping(cx));
    assert!(!asks(cx), "read again");
    failed(cx);
    let _ = std::fs::remove_dir_all(&root);
}
