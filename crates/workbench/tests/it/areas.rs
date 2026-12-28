//! `SPEC-0275` v30 behaviour 28d, AK-54, and `SPEC-0061` v26 behaviour 73, AK-45: ⌥F6 and ⌥⇧F6 go
//! round the shown areas of the window and come back to the same caret. The safe mode bar is
//! in `tests/local_window_safe_mode.rs`: safe mode is switched on for a whole process.

#![cfg(target_os = "macos")]

use ferris_idea_ui::tool_windows::ToolWindow::*;
use ferris_idea_workbench::Area::{self, *};
use gpui::{TestAppContext, VisualTestContext};

use crate::db_refactor_retest::window;
use crate::sql_beta_handtests::click;
use crate::undo_redo::{Bench, keys, open, workspace};

fn area(bench: &Bench, cx: &mut VisualTestContext) -> Option<Area> {
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| b.focused_area(window, cx))
}

fn line(bench: &Bench, cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    bench
        .update_in(cx, |b, window, cx| b.focus_line(window, cx))
        .unwrap_or_default()
}

/// Presses and releases `key`: the toolkit presses the focused button on the release.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// The areas the key visits until it is back in the editor.
fn round(bench: &Bench, cx: &mut VisualTestContext, key: &str) -> Vec<Area> {
    let mut seen = Vec::new();
    loop {
        keys(cx, key);
        let at = area(bench, cx).expect("an area has the focus");
        seen.push(at);
        if at == Editor || seen.len() > 20 {
            return seen;
        }
    }
}

#[gpui::test]
fn the_key_goes_round_the_shown_areas(cx: &mut TestAppContext) {
    let root = workspace("areas", &[("a.txt", "one\ntwo\nthree\n")]);
    let (bench, cx) = window(&root, cx);
    let editor = open(&bench, cx, &root.join("a.txt"));
    editor.update(cx, |e, cx| e.go_to(1, 2, cx));
    keys(cx, "cmd-4");
    keys(cx, "cmd-alt-2");
    keys(cx, "escape");
    let caret = editor.read_with(cx, |e, _| e.caret());
    let in_code = |cx: &mut VisualTestContext| {
        assert!(cx.update(|window, cx| editor.read(cx).focus().is_focused(window)));
        assert_eq!(editor.read_with(cx, |e, _| e.caret()), caret);
    };
    in_code(cx);

    let mut all = vec![
        Status,
        Header,
        LeftBar,
        RightBar,
        Panel(Project),
        Panel(Run),
        Panel(AiChat),
        Editor,
    ];
    assert_eq!(round(&bench, cx, "alt-f6"), all);
    in_code(cx);
    let mut back: Vec<Area> = all[..7].iter().rev().copied().collect();
    back.push(Editor);
    assert_eq!(round(&bench, cx, "alt-shift-f6"), back);
    in_code(cx);

    // What is hidden is left out.
    keys(cx, "escape");
    for (key, w) in [("cmd-4", Run), ("cmd-alt-2", AiChat)] {
        keys(cx, key);
        keys(cx, "shift-escape");
        all.retain(|a| *a != Panel(w));
    }
    bench.update(cx, |b, cx| b.toggle_tool_window_bars(cx));
    all.retain(|a| !matches!(a, LeftBar | RightBar));
    assert_eq!(round(&bench, cx, "alt-f6"), all);
    in_code(cx);
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn the_buttons_of_a_bar_by_key_and_by_mouse(cx: &mut TestAppContext) {
    let root = workspace("area-buttons", &[("a.txt", "one\n")]);
    ferris_idea_core::trust::trust_for_process(&root);
    let (bench, cx) = window(&root, cx);
    let _editor = open(&bench, cx, &root.join("a.txt"));
    let shown = |cx: &mut VisualTestContext, w| bench.read_with(cx, |b, _| b.tool_window_shown(w));
    // The first button of the left side bar is the Project window's: Return hides it.
    keys(cx, "alt-f6 alt-f6 alt-f6");
    assert_eq!(area(&bench, cx), Some(LeftBar), "no safe mode bar");
    assert!(shown(cx, Project));
    press(cx, "enter");
    assert!(!shown(cx, Project));
    assert_eq!(area(&bench, cx), Some(Editor));
    // Down goes to the next button, Up back, and Tab stays in the bar all the way round.
    keys(cx, "alt-f6 alt-f6 alt-f6 down up");
    press(cx, "space");
    assert!(shown(cx, Project));
    keys(cx, "escape alt-f6 alt-f6 alt-f6 shift-tab");
    for _ in 0..30 {
        keys(cx, "tab");
        assert_eq!(area(&bench, cx), Some(LeftBar));
    }
    keys(cx, "escape");
    assert_eq!(area(&bench, cx), Some(Editor), "Escape");
    // By mouse a button acts and the focus stays in the code.
    click(cx, "project-widget");
    keys(cx, "escape");
    assert_eq!(area(&bench, cx), Some(Editor), "a click");
}

#[gpui::test]
fn the_focus_line_names_the_area(cx: &mut TestAppContext) {
    let root = workspace("focus-line", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    let _editor = open(&bench, cx, &root.join("a.txt"));
    assert_eq!(line(&bench, cx), "Focus: Editor · ⌥F6 next area");
    keys(cx, "cmd-1");
    assert_eq!(
        line(&bench, cx),
        "Focus: Project · ⌥F6 next area · Escape editor"
    );
    // A popup has the focus: no line, and the key does nothing.
    keys(cx, "cmd-shift-a");
    assert_eq!(line(&bench, cx), "");
    keys(cx, "alt-f6");
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()));
    assert_eq!(area(&bench, cx), None);
    keys(cx, "escape");
    // The switch.
    let toggle = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.menu_action("FerrisIDEA.FocusLine", window, cx)
        });
        cx.run_until_parked();
    };
    toggle(cx);
    assert_eq!(line(&bench, cx), "");
    assert!(
        !cx.update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx))
            .appearance
            .focus_line
    );
    toggle(cx);
    assert_ne!(line(&bench, cx), "");
    let _ = std::fs::remove_dir_all(&root);
}
