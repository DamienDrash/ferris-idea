//! `SPEC-0089` v20 behaviours 31 and 32 in a window of the test harness: a first connection is added
//! with the keyboard alone and with the mouse alone. In the usability runs of 2026-12-26 nobody
//! managed it by keyboard, and the empty window named a file to edit.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_languages::everywhere::{UNBOUND_ACTIONS, action_title};
use ferris_idea_workbench::{Dialect, WorkbenchView, hit_targets};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::db_refactor_retest::{until, window};

const NEW: &str = "FerrisIDEA.Database.NewDataSource";

/// A project without connections, its Database window opened the way search and the stripe open it.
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
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    // An empty file is an empty SQLite database.
    std::fs::write(root.join("shop.db"), b"").unwrap();
    hit_targets::enable();
    let (bench, cx) = window(&root, cx);
    act(&bench, cx, "ActivateDatabaseToolWindow");
    (root, bench, cx)
}

fn act(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

fn button(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<&'static str> {
    let db = bench.read_with(cx, |b, _| b.database_view()).unwrap();
    cx.update(|window, cx| db.read(cx).focused_button(window))
}

fn dialog_note(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| {
        let dialog = b.connection_dialog()?;
        Some(
            dialog
                .read(cx)
                .note()
                .map_or(String::new(), |n| n.0.clone()),
        )
    })
}

/// AK-35.
#[gpui::test]
fn ak35_a_first_connection_with_the_keyboard(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("db-keys", cx);
    assert_eq!(button(&bench, cx), Some("database-add"), "ready to press");
    cx.simulate_keystrokes("enter");
    assert!(dialog_note(&bench, cx).is_some(), "Enter opens the dialog");
    cx.simulate_keystrokes("escape");
    assert!(dialog_note(&bench, cx).is_none());
    assert_eq!(button(&bench, cx), Some("database-add"), "back in place");

    cx.simulate_keystrokes("tab");
    assert_eq!(button(&bench, cx), Some("database-new"));
    cx.simulate_keystrokes("right right left");
    assert_eq!(button(&bench, cx), Some("database-edit"));
    cx.simulate_keystrokes("shift-tab shift-tab");
    assert_eq!(button(&bench, cx), Some("database-add"));

    // New, wherever the focus is in the window, is a data source here.
    act(&bench, cx, "NewElement");
    let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
    dialog.update(cx, |d, cx| {
        d.set_dialect(Dialect::Sqlite, cx);
        d.set_field("Name", "shop", cx);
        d.set_field("File", "shop.db", cx);
    });
    cx.simulate_keystrokes("enter");
    until(cx, "the connection is saved", |cx| {
        dialog_note(&bench, cx).is_none()
    });
    let db = bench.read_with(cx, |b, _| b.database_view()).unwrap();
    assert!(db.read_with(cx, |v, _| v.visible().iter().any(|r| r.1 == "shop")));
    assert!(cx.update(|window, cx| db.read(cx).focus().is_focused(window)));

    // The tree and the toolbar take turns.
    cx.simulate_keystrokes("tab");
    assert_eq!(button(&bench, cx), Some("database-new"));
    cx.simulate_keystrokes("space");
    assert!(dialog_note(&bench, cx).is_some());
    cx.simulate_keystrokes("escape");
    assert!(cx.update(|window, cx| db.read(cx).focus().is_focused(window)));
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(button(&bench, cx), Some("database-collapse"));
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-36.
#[gpui::test]
fn ak36_a_first_connection_with_the_mouse(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("db-mouse", cx);
    for name in ["database-add", "database-new"] {
        let at = crate::sql_beta_handtests::rect(cx, name);
        let middle = point(px(at.x + at.w / 2.), px(at.y + at.h / 2.));
        cx.simulate_click(middle, Modifiers::none());
        cx.run_until_parked();
        assert!(dialog_note(&bench, cx).is_some(), "{name}");
        cx.simulate_keystrokes("escape");
        assert!(dialog_note(&bench, cx).is_none(), "{name}");
    }
    // Search and the menu know the action; what needs a connection offers to add one.
    assert!(UNBOUND_ACTIONS.contains(&NEW));
    assert_eq!(action_title(NEW).0, "New Data Source…");
    for (id, note) in [
        (NEW, ""),
        ("Console.Open", "No connection yet"),
        ("Sql.ChooseDataSource", "No connection yet"),
    ] {
        act(&bench, cx, id);
        let said = dialog_note(&bench, cx).unwrap_or_else(|| panic!("{id} opens the dialog"));
        assert!(said.starts_with(note), "{id}: {said}");
        let dialog = bench.read_with(cx, |b, _| b.connection_dialog()).unwrap();
        cx.update(|window, cx| assert!(dialog.read(cx).focus(cx).contains_focused(window, cx)));
        cx.simulate_keystrokes("escape");
    }
    assert!(!root.join(".ferris-idea/connections.toml").exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0089 v21 AK-37: Ctrl+Shift+N is Go to File, not New Connection.
#[gpui::test]
fn ak37_new_with_shift_is_not_new_connection(cx: &mut TestAppContext) {
    let (root, bench, cx) = open("db-shift-n", cx);
    for keys in ["cmd-shift-n", "cmd-alt-n", "ctrl-cmd-n"] {
        cx.simulate_keystrokes(keys);
        assert!(dialog_note(&bench, cx).is_none(), "{keys}");
        act(&bench, cx, "ActivateDatabaseToolWindow");
    }
    cx.simulate_keystrokes("cmd-n");
    assert!(dialog_note(&bench, cx).is_some());
    let _ = std::fs::remove_dir_all(&root);
}
