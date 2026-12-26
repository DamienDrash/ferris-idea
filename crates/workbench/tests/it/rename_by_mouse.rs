//! The rename popup is finished and left with the mouse alone, in a window of the test harness
//! (`SPEC-0074` v3 AK-5).

#![cfg(target_os = "macos")]

use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{Bench, done, open, status, text, typed, until, window_of, workspace};

const CSS: &str = ".card { color: red; }\n.card:hover { color: blue; }\n";

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let at = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} is drawn"));
    cx.simulate_click(at.center(), Modifiers::none());
    cx.run_until_parked();
}

fn rename(bench: &Bench, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("RenameElement", window, cx)
    });
    cx.run_until_parked();
}

fn field(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| {
        b.goto_popup().map(|g| g.read(cx).field_text(cx))
    })
}

#[gpui::test]
fn the_rename_popup_is_finished_with_the_mouse(cx: &mut TestAppContext) {
    let root = workspace("rename-mouse", &[("style.css", CSS)]);
    let (bench, cx) = window_of(&root, false, cx);
    let editor = open(&bench, cx, &root.join("style.css"));
    editor.update(cx, |e, cx| e.select_range(2..2, cx));

    // Cancel changes nothing, as Escape does.
    rename(&bench, cx);
    typed(cx, "other");
    click(cx, "goto-cancel");
    assert_eq!(field(&bench, cx), None);
    assert_eq!(text(&editor, cx), CSS);

    // The options are switched with a click; the field keeps the keys.
    rename(&bench, cx);
    assert_eq!(field(&bench, cx).as_deref(), Some("card"), "after Cancel");
    let options = |cx: &mut VisualTestContext| {
        let o = bench.read_with(cx, |b, cx| {
            b.goto_popup().unwrap().read(cx).rename_options().unwrap()
        });
        (o.comments_and_strings, o.text_files)
    };
    let (comments, files) = options(cx);
    click(cx, "rename-in-comments");
    click(cx, "rename-in-text-files");
    assert_eq!(options(cx), (!comments, !files));
    click(cx, "rename-in-comments");
    click(cx, "rename-in-text-files");
    typed(cx, "box");

    // A click elsewhere renames nothing, says so, and keeps the typed name for the next time.
    cx.simulate_click(point(px(900.), px(700.)), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(field(&bench, cx), None);
    assert_eq!(text(&editor, cx), CSS);
    let said = status(&bench, cx);
    assert!(
        said.contains("Not renamed") && said.contains("'box'"),
        "{said}"
    );
    editor.update(cx, |e, cx| e.select_range(2..2, cx));
    rename(&bench, cx);
    assert_eq!(field(&bench, cx).as_deref(), Some("box"));

    click(cx, "goto-apply");
    assert_eq!(field(&bench, cx), None);
    until(cx, "the class is renamed", |cx| {
        text(&editor, cx) == CSS.replace("card", "box")
    });
    done(&root);
}
