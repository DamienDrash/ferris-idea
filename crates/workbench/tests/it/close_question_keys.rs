//! `SPEC-0261` v12 behaviour 5a, AK-16: the question drawn when a window, a project or the program
//! closes with unsaved text is answered with the keyboard alone, every answer of it, and only the
//! answer with the focus ring is given.

#![cfg(target_os = "macos")]

use std::path::Path;

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::drawn_prompt::SETTLE;
use ferris_idea_workbench::project_windows::QuitsInHarness;
use gpui::{TestAppContext, VisualTestContext};

use crate::restore_offer::{done, scratch, settle, window};
use crate::undo_redo::{Bench, keys, open, typed};

const WAYS: [(&str, &str); 3] = [
    ("window", "Don't Save"),
    ("project", "Close Without Saving"),
    ("quit", "Quit Without Saving"),
];

/// Asks to close in one of [`WAYS`]; the question is drawn and has just appeared.
fn ask(way: &str, bench: &Bench, cx: &mut VisualTestContext) {
    match way {
        "window" => assert!(!cx.simulate_close(), "the window asks first"),
        "project" => bench.update_in(cx, |b, window, cx| {
            b.menu_action("CloseProject", window, cx)
        }),
        _ => cx.update(|_, cx| WorkbenchView::quit(cx)),
    }
    cx.run_until_parked();
    assert!(focused(bench, cx).is_some(), "{way}: the question is shown");
}

/// The label of the answer with the focus ring, `None` without a question.
fn focused(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, _| {
        b.drawn_question()
            .map(|q| q.buttons[q.focused_answer()].clone())
    })
}

/// Whether the window closed, or the program quit.
fn closed(way: &str, cx: &mut VisualTestContext) -> bool {
    if way == "quit" {
        cx.update(|_, cx| cx.global::<QuitsInHarness>().0.get()) == 1
    } else {
        cx.windows().is_empty()
    }
}

fn disk(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("project/a.txt")).unwrap()
}

/// Each way of closing, answered with `press`: whether it closes and what the disk has then.
fn answered(tag: &str, press: &str, closes: bool, text: &str, cx: &mut TestAppContext) {
    for (way, _) in WAYS {
        let dir = scratch(&format!("keys-{tag}-{way}"), cx);
        let (bench, vcx) = window(&dir, cx);
        let editor = open(&bench, vcx, &dir.join("project/a.txt"));
        editor.update(vcx, |e, cx| e.select_range(0..0, cx));
        typed(vcx, "new ");
        ask(way, &bench, vcx);
        vcx.executor().advance_clock(SETTLE);
        keys(vcx, press);
        settle(vcx);
        // Quitting looks at every file of this process, also those other tests hold unsaved: then
        // it says so instead, and never names ours, which the notice would do by its whole path.
        let ours = dir.join("project/a.txt").display().to_string();
        let others = bench.read_with(vcx, |b, _| {
            b.drawn_question().is_some_and(|q| {
                assert!(!q.detail.contains(&ours), "not saved: {}", q.detail);
                q.message == "Ferris IDEA did not quit"
            })
        });
        let saved_ours = way == "quit" && press == "enter" && others;
        assert_eq!(closed(way, vcx) || saved_ours, closes, "{way}: {press}");
        assert_eq!(disk(&dir), text, "{way}: {press}");
        if !closes {
            assert_eq!(focused(&bench, vcx), None, "{way}: the question is gone");
            let kept = editor.read_with(vcx, |e, _| e.is_modified());
            assert!(kept, "{way}: the text is still there, unsaved");
        }
        drop((editor, bench));
        done(&dir);
        if !closed("window", vcx) {
            vcx.update(|window, _| window.remove_window());
        }
    }
}

#[gpui::test]
fn tab_and_return_close_without_saving(cx: &mut TestAppContext) {
    answered("tab", "tab tab enter", true, "first\n", cx);
}

#[gpui::test]
fn shift_tab_and_space_close_without_saving(cx: &mut TestAppContext) {
    answered("shift-tab", "shift-tab space", true, "first\n", cx);
}

#[gpui::test]
fn return_alone_saves(cx: &mut TestAppContext) {
    answered("return", "enter", true, "new first\n", cx);
}

#[gpui::test]
fn cancel_is_reached_and_escape_cancels_from_every_answer(cx: &mut TestAppContext) {
    answered("cancel", "tab enter", false, "first\n", cx);
    answered("escape", "left escape", false, "first\n", cx);
}

/// Tab typed into the editor just as the question appears chooses nothing, arrows move the ring as
/// the buttons stand, and a new question starts on its own default again.
#[gpui::test]
fn the_ring_follows_the_keys_and_starts_anew(cx: &mut TestAppContext) {
    let dir = scratch("keys-ring", cx);
    let (bench, cx) = window(&dir, cx);
    let editor = open(&bench, cx, &dir.join("project/a.txt"));
    editor.update(cx, |e, cx| e.select_range(0..0, cx));
    typed(cx, "new ");
    for (way, discards) in WAYS {
        ask(way, &bench, cx);
        let first = focused(&bench, cx);
        assert_ne!(first.as_deref(), Some(discards));
        keys(cx, "tab tab");
        assert_eq!(focused(&bench, cx), first, "{way}: too early to choose");
        cx.executor().advance_clock(SETTLE);
        keys(cx, "left");
        assert_eq!(focused(&bench, cx).as_deref(), Some(discards));
        keys(cx, "left");
        assert_eq!(focused(&bench, cx).as_deref(), Some("Cancel"));
        keys(cx, "right");
        assert_eq!(focused(&bench, cx).as_deref(), Some(discards));
        // Another question takes the place of this one before it is answered.
        ask("quit", &bench, cx);
        assert_eq!(focused(&bench, cx).as_deref(), Some("Save All and Quit"));
        keys(cx, "escape");
        assert_eq!(focused(&bench, cx), None);
    }
    assert_eq!(disk(&dir), "first\n");
    done(&dir);
}
