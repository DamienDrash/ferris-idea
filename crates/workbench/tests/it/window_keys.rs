//! `SPEC-0028` v13 AK-22: ⌥⌘1, 2 and 3 open Notifications, AI Chat and Database with the keyboard
//! in them and hide them again; the caret in the code stays where it was. By mouse the buttons of
//! the side bar do the same, and a click into Notifications gives it the keyboard.

#![cfg(target_os = "macos")]

use ferris_idea_ui::tool_windows::ToolWindow::{self, *};
use ferris_idea_workbench::semantics;
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::db_refactor_retest::window;
use crate::sql_beta_handtests::click;
use crate::undo_redo::{Bench, keys, open, workspace};

const WINDOWS: [(ToolWindow, &str); 3] = [
    (Notifications, "cmd-alt-1"),
    (AiChat, "cmd-alt-2"),
    (Database, "cmd-alt-3"),
];

fn shown(bench: &Bench, cx: &mut VisualTestContext, w: ToolWindow) -> bool {
    bench.read_with(cx, |b, _| b.tool_window_shown(w))
}

fn focused(bench: &Bench, cx: &mut VisualTestContext, w: ToolWindow) -> bool {
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| b.tool_window_focused(w, window, cx))
}

#[gpui::test]
fn three_windows_open_and_hide_by_key(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = workspace("window-keys", &[("a.txt", "one\ntwo\nthree\n")]);
    let (bench, cx) = window(&root, cx);
    let editor = open(&bench, cx, &root.join("a.txt"));
    editor.update(cx, |e, cx| e.go_to(1, 2, cx));
    cx.run_until_parked();
    let caret = editor.read_with(cx, |e, _| e.caret());
    let in_code = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        assert!(cx.update(|window, cx| editor.read(cx).focus().is_focused(window)));
        assert_eq!(editor.read_with(cx, |e, _| e.caret()), caret);
    };
    for (w, key) in WINDOWS {
        assert!(!shown(&bench, cx, w), "{w:?}");
        keys(cx, key);
        assert!(shown(&bench, cx, w), "{key} shows {w:?}");
        assert!(focused(&bench, cx, w), "{key} gives {w:?} the keyboard");
        // Shown while the keyboard is in the code, the key gives it the keyboard. (Escape would
        // hide Database, `SPEC-0089`.)
        bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
        in_code(cx);
        assert!(shown(&bench, cx, w), "{w:?} stays");
        keys(cx, key);
        assert!(focused(&bench, cx, w), "{key} again");
        keys(cx, key);
        assert!(!shown(&bench, cx, w), "{key} hides {w:?}");
        in_code(cx);
        // ⇧Esc hides it as well.
        keys(cx, key);
        keys(cx, "shift-escape");
        assert!(!shown(&bench, cx, w), "⇧Esc hides {w:?}");
        in_code(cx);
    }
    // By mouse: the button, a click into the code, a click into the window.
    click(cx, "stripe-notifications");
    assert!(focused(&bench, cx, Notifications), "the button");
    keys(cx, "escape");
    in_code(cx);
    let content = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut nodes = tree.iter();
        let content = nodes.find(|n| n.test_id() == Some("notifications-content"));
        content.expect("its content").bounds()
    });
    let middle = point(
        px(content.x + content.w / 2.),
        px(content.y + content.h / 2.),
    );
    cx.simulate_click(middle, Modifiers::none());
    assert!(focused(&bench, cx, Notifications), "a click into it");
    let _ = std::fs::remove_dir_all(&root);
}
