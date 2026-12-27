//! `SPEC-0108` v17 behaviours 29 and 30 in a window of the test harness: a SQLite file of the project
//! is offered as a connection instead of "it is not a text file" (usability runs of 2026-12-26), and
//! the dialog has a button that chooses the file.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_workbench::{ConnectionDialog, Dialect, WorkbenchView, hit_targets};
use gpui::{Entity, Modifiers, MouseButton, Point, TestAppContext, VisualTestContext, point, px};

use crate::db_refactor_retest::{has_sqlite, sqlite, until, window};
use crate::sql_beta_handtests::rect;

/// A project with `data/shop.db`, its tree focused and the folder open, `shop.db` selected.
fn project(
    tag: &str,
    cx: &mut TestAppContext,
) -> Option<(
    PathBuf,
    Entity<WorkbenchView>,
    &'static mut VisualTestContext,
)> {
    if !has_sqlite() {
        eprintln!("skipped: no sqlite3 program");
        return None;
    }
    let root = std::env::temp_dir().join(format!("ferris-idea-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("data")).unwrap();
    let root = root.canonicalize().unwrap();
    sqlite(
        &root.join("data/shop.db"),
        "create table books (id integer);",
    );
    std::fs::write(
        root.join("data/raw.db"),
        b"\0\x01\x02 no database at all \xff\0",
    )
    .unwrap();
    hit_targets::enable();
    let (bench, cx) = window(&root, cx);
    // With no file open the tree has the keyboard (SPEC-0275 v26); activating it again hides it.
    cx.run_until_parked();
    cx.simulate_keystrokes("home down right down down");
    let selected = bench.read_with(cx, |b, _| b.tree_selected_path().to_path_buf());
    assert!(selected.ends_with("data/shop.db"), "{selected:?}");
    Some((root, bench, cx))
}

fn dialog(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
) -> Option<Entity<ConnectionDialog>> {
    cx.run_until_parked();
    bench.read_with(cx, |b, _| b.connection_dialog())
}

fn middle(cx: &mut VisualTestContext, name: &str) -> Point<gpui::Pixels> {
    let r = rect(cx, name);
    point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))
}

/// AK-32: Enter offers the file, Enter saves it, and nothing connected; Enter again selects it.
#[gpui::test]
fn ak32_enter_on_a_database_file(cx: &mut TestAppContext) {
    let Some((root, bench, cx)) = project("dbfile-keys", cx) else {
        return;
    };
    let profiles = root.join(".ferris-idea/connections.toml");
    cx.simulate_keystrokes("enter");
    let filled = dialog(&bench, cx).expect("the dialog opens");
    let (form, note) = filled.read_with(cx, |d, cx| (d.form(cx), d.note().cloned()));
    assert_eq!(
        (form.name.as_str(), form.path.as_str()),
        ("shop", "data/shop.db")
    );
    assert_eq!(form.dialect, Dialect::Sqlite);
    assert!(note.unwrap().0.contains("is a SQLite database"));
    cx.simulate_keystrokes("escape");
    assert!(dialog(&bench, cx).is_none());
    assert!(!profiles.exists(), "nothing written without Save");

    let open = |cx: &mut VisualTestContext, name: &str| {
        let file = root.join("data").join(name);
        bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    };
    open(cx, "raw.db");
    assert!(dialog(&bench, cx).is_none(), "the name alone is not enough");
    open(cx, "shop.db");
    assert!(dialog(&bench, cx).is_some());
    cx.simulate_keystrokes("enter");
    until(cx, "the connection is saved", |cx| {
        dialog(&bench, cx).is_none()
    });
    assert!(profiles.exists());

    open(cx, "shop.db");
    assert!(dialog(&bench, cx).is_none(), "it is known now");
    let db = bench
        .read_with(cx, |b, _| b.database_view())
        .expect("shown");
    db.read_with(cx, |v, _| {
        assert_eq!(v.selected_profile().map(|p| p.name), Some("shop".into()));
        assert!(!v.is_expanded("shop"), "nothing connected by itself");
    });
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-33: the file's context menu offers it; the dialog's "Choose…" takes a file, and the list of
/// systems begins with SQLite's group.
#[gpui::test]
fn ak33_a_database_file_with_the_mouse(cx: &mut TestAppContext) {
    let Some((root, bench, cx)) = project("dbfile-mouse", cx) else {
        return;
    };
    let at = middle(cx, "tree-icon-shop.db");
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    let at = middle(cx, "menu-Add as Data Source…");
    cx.simulate_click(at, Modifiers::none());
    let filled = dialog(&bench, cx).expect("the dialog opens");
    assert_eq!(
        filled.read_with(cx, |d, cx| d.form(cx).path),
        "data/shop.db"
    );
    cx.simulate_keystrokes("escape");

    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    let new = dialog(&bench, cx).unwrap();
    new.update_in(cx, |d, window, cx| {
        d.toggle_picker(window, cx);
        assert!(d.picker_items(cx).0[..2].iter().any(|c| c.id == "sqlite"));
        d.toggle_picker(window, cx);
        d.set_dialect(Dialect::Sqlite, cx);
    });
    let at = middle(cx, "conn-choose-file");
    cx.simulate_click(at, Modifiers::none());
    let file = root.join("data/shop.db");
    let chosen = file.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![chosen]));
    cx.run_until_parked();
    let form = new.read_with(cx, |d, cx| d.form(cx));
    assert_eq!(form.name, "shop");
    assert_eq!(form.path, file.display().to_string());
    let _ = std::fs::remove_dir_all(&root);
}
