//! `SPEC-0085` v4 AK-8: a deleted file comes back from the Local History of its folder, by keys
//! alone, by the mouse alone and from Search Everywhere with the tree focused, in safe mode. A
//! test binary of its own, because safe mode is switched on for the whole process.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_workbench::{WorkbenchView, hit_targets, semantics};
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

type Bench = Entity<WorkbenchView>;

/// CRLF and Latin-1, so that only the same bytes pass.
const CARD: &[u8] = b"class GiftCard {\r\n  // Gr\xfc\xdfe\r\n}\r\n";

fn workspace() -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("ferris-idea-folder-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("shop")).unwrap();
    std::fs::write(root.join("shop/GiftCard.java"), CARD).unwrap();
    std::fs::write(root.join("shop/Cart.java"), "class Cart {}\n").unwrap();
    root.canonicalize().unwrap()
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    cx.run_until_parked();
}

fn select(bench: &Bench, cx: &mut VisualTestContext, path: &str) {
    bench.update_in(cx, |b, window, cx| {
        let at = b.project_root().join(path);
        b.project_tree_call(&serde_json::json!({"action": "select", "path": at}), cx)
            .unwrap_or_else(|e| panic!("select {path}: {e}"));
        b.focus_tree(window, cx);
    });
    cx.run_until_parked();
}

fn delete(bench: &Bench, cx: &mut VisualTestContext, file: &Path) {
    bench.update_in(cx, |b, window, cx| {
        b.ask_delete(&[file.to_path_buf()], window, cx)
    });
    cx.run_until_parked();
    keys(cx, "enter");
    assert!(!file.exists(), "deleted");
}

fn status(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
}

fn rows(bench: &Bench, cx: &mut VisualTestContext) -> Vec<String> {
    let view = bench
        .read_with(cx, |b, _| b.deleted_view())
        .expect("the deleted files are shown");
    view.read_with(cx, |v, _| v.rows())
}

fn click(id: &str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let at = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let node = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = node.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    });
    let at = at.unwrap_or_else(|| panic!("no control {id} in view"));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// The file is back byte for byte, shown selected in the focused tree, and the status says so.
fn restored(bench: &Bench, cx: &mut VisualTestContext, file: &Path) {
    assert_eq!(std::fs::read(file).unwrap(), CARD);
    assert_eq!(status(bench, cx), "Restored shop/GiftCard.java");
    assert!(bench.read_with(cx, |b, _| b.deleted_view()).is_none());
    assert_eq!(bench.read_with(cx, |b, _| b.tree_selected_path()), file);
    let focus = bench.read_with(cx, |b, _| b.tree_focus());
    assert!(cx.update(|window, _| focus.is_focused(window)));
}

#[gpui::test]
fn a_deleted_file_comes_back_from_its_folder_in_safe_mode(cx: &mut TestAppContext) {
    ferris_idea_core::trust::enforce();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    hit_targets::enable();
    let root = workspace();
    let card = root.join("shop/GiftCard.java");
    let at = root.clone();
    cx.update(|cx| cx.set_global(ferris_idea_workbench::dialogs::DrawnConfirmations));
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.safe_mode()));

    // Nothing deleted and nothing chosen: the project folder answers, never silence.
    bench.update_in(cx, |b, window, cx| b.show_history(window, cx));
    cx.run_until_parked();
    let note = status(&bench, cx);
    assert!(
        note.starts_with("No deleted files in the local history of "),
        "{note}"
    );

    // By keys alone: the folder's menu, Local History › Show History, Enter restores.
    delete(&bench, cx, &card);
    select(&bench, cx, "shop");
    keys(cx, "menu up up right enter");
    assert_eq!(rows(&bench, cx).len(), 1);
    assert!(rows(&bench, cx)[0].starts_with("GiftCard.java · "));
    keys(cx, "enter");
    restored(&bench, cx, &card);

    // By the mouse alone: the row's menu, the entry of the list, Restore.
    delete(&bench, cx, &card);
    cx.run_until_parked();
    let r = hit_targets::get("tree-shop").expect("the folder's row is drawn");
    let row = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_mouse_down(row, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(row, MouseButton::Right, Modifiers::none());
    click("menu-Local History", cx);
    click("menu-Show History", cx);
    click("deleted-row-0", cx);
    click("deleted-restore", cx);
    restored(&bench, cx, &card);

    // From Search Everywhere with the tree focused on the folder; Close and Escape leave.
    delete(&bench, cx, &card);
    select(&bench, cx, "shop");
    let search = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| b.menu_action("GotoAction", window, cx));
        cx.run_until_parked();
        cx.simulate_input("Show History");
        cx.run_until_parked();
        keys(cx, "enter");
    };
    search(cx);
    click("deleted-close", cx);
    assert!(bench.read_with(cx, |b, _| b.deleted_view()).is_none());
    select(&bench, cx, "shop");
    search(cx);
    keys(cx, "escape");
    assert!(bench.read_with(cx, |b, _| b.deleted_view()).is_none());
    assert!(!card.exists(), "closing restores nothing");
    select(&bench, cx, "shop");
    search(cx);
    keys(cx, "enter");
    restored(&bench, cx, &card);
    let _ = std::fs::remove_dir_all(&root);
}
