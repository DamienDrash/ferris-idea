//! `SPEC-0058` AK-9 (behaviour 14): the marks left of the text have words, the one with the keys is
//! announced, and a run mark can be hit in 24 × 24 px.

#![cfg(target_os = "macos")]

use std::cell::RefCell;
use std::rc::Rc;

use ferris_idea_workbench::{EditorEvent, semantics};
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use super::twelfth_package_keymap::{keys, open, window, workspace};

/// Name and bounds of the mark `id`.
fn mark(id: &str, cx: &mut VisualTestContext) -> (String, ferris_idea_uidriver::tree::Rect) {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let n = tree.iter().find(|n| n.test_id() == Some(id));
        let n = n.unwrap_or_else(|| panic!("no mark {id}"));
        let name = n.name().unwrap_or_default().to_owned();
        assert_eq!(n.effects, None, "a client of the driver may not press it");
        (name, n.visible_bounds.expect("in view"))
    })
}

fn announced(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let name = tree.announced().and_then(|n| n.name());
        name.unwrap_or_default().to_owned()
    })
}

#[gpui::test]
fn the_marks_have_words_and_a_run_mark_is_24_px(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = workspace("gutter-words", &[("notes.txt", "one\ntwo\nthree\nfour\n")]);
    let (bench, cx) = window(&root, cx);
    open(&bench, cx, &root.join("notes.txt"));
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity());
    let editor = editor.unwrap();
    let run: Rc<RefCell<Vec<usize>>> = Rc::default();
    let seen = run.clone();
    let _events = cx.update(|_, cx| {
        cx.subscribe(&editor, move |_, event: &EditorEvent, _| {
            if let EditorEvent::RunMarker(line) = event {
                seen.borrow_mut().push(*line);
            }
        })
    });
    editor.update(cx, |e, cx| {
        e.set_breakpoints(vec![0], cx);
        e.set_run_markers(vec![1, 3], cx);
    });
    // The marks of a frame are described in the next one.
    cx.update(|window, _| window.refresh());

    let (name, _) = mark("gutter-breakpoint-1", cx);
    assert_eq!(name, "Breakpoint, line 1: remove");
    let (name, r) = mark("gutter-run-2", cx);
    assert_eq!(name, "Run or debug, line 2");
    assert!(r.w >= 24. && r.h >= 24., "{r:?}");

    // The corners of the target count, what lies left of it does not.
    let click = |x: f32, y: f32, cx: &mut VisualTestContext| {
        cx.simulate_click(point(px(x), px(y)), Modifiers::none());
        cx.run_until_parked();
    };
    click(r.x + 0.5, r.y + 0.5, cx);
    click(r.x + r.w - 0.5, r.y + r.h - 0.5, cx);
    assert_eq!(*run.borrow(), [1, 1]);
    click(r.x - 2., r.y + r.h / 2., cx);
    assert_eq!(*run.borrow(), [1, 1]);
    editor.update(cx, |e, cx| e.set_breakpoints(vec![0], cx));

    // With the keys: what has them is announced.
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    keys(cx, "alt-shift-6 f");
    keys(cx, "up up up");
    assert_eq!(announced(cx), "Breakpoint, line 1: remove");
    keys(cx, "down");
    assert_eq!(announced(cx), "Run or debug, line 2");
    keys(cx, "enter");
    assert_eq!(*run.borrow(), [1, 1, 1]);
    let _ = std::fs::remove_dir_all(&root);
}
