//! The answer place (`SPEC-0061` v27 AK-46 and AK-48, `SPEC-0070` v16 AK-15): an answer stands at the
//! left of the status bar until it is dismissed or the next action begins; its button and its cross
//! work by mouse and by keyboard. The zoom of 200 % is in `tests/answer_place_zoom.rs`, the trust
//! question in `tests/local_window_safe_mode.rs`.

#![cfg(target_os = "macos")]

use std::path::Path;
use std::time::Duration;

use ferris_idea_languages::lsp::Diagnostic;
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use ferris_idea_workbench::semantics::{self, Rect};
use ferris_idea_workbench::status_note_model::StatusAnswer;
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{Bench, Editor, keys, open, typed, workspace};

const PRESS: &str = "cmd-alt-a";

/// A window with settings of its own: these tests switch some.
fn window(root: &Path, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(root.join(".settings.toml")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    crate::db_refactor_retest::window(root, cx)
}

/// Where the element with this test id is drawn, and its name.
fn drawn(cx: &mut VisualTestContext, id: &str) -> Option<(Rect, String)> {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let node = tree.iter().find(|n| n.test_id() == Some(id))?;
        Some((node.bounds(), node.name().unwrap_or_default().to_owned()))
    })
}

/// The sentences a screen reader speaks: the elements of the frame that are live.
fn spoken(cx: &mut VisualTestContext) -> Vec<(String, String, ferris_idea_uidriver::Live)> {
    drawn(cx, "answer");
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let live = tree.iter().filter_map(|n| Some((n, n.node.live()?)));
        live.map(|(n, urgency)| {
            let words = n.raw_value().unwrap_or_default().to_owned();
            (n.test_id().unwrap_or_default().to_owned(), words, urgency)
        })
        .collect()
    })
}

/// The highlighted row of Notifications.
fn selected_row(cx: &mut VisualTestContext) -> Option<String> {
    drawn(cx, "notifications-content")?;
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let row = tree.iter().find(|n| {
            n.role() == semantics::Role::ListItem
                && n.selected() == Some(true)
                && n.test_id()
                    .is_some_and(|id| id.starts_with("notification-"))
        });
        row?.name().map(str::to_owned)
    })
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let (r, _) = drawn(cx, id).unwrap_or_else(|| panic!("{id} is not drawn"));
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// Presses and releases `key`: the toolkit presses the focused button on the release.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.run_until_parked();
}

fn note(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, _| b.status_note().map(str::to_owned))
}

fn action(bench: &Bench, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    cx.run_until_parked();
}

fn in_code(editor: &Editor, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| editor.read(cx).focus().is_focused(window))
}

/// SPEC-0070 AK-15.
#[gpui::test]
fn a_refused_run_stands_until_the_next_action(cx: &mut TestAppContext) {
    let root = workspace(
        "answer-stands",
        &[("a.txt", "one\ntwo\n"), ("b.txt", "b\n")],
    );
    let (bench, cx) = window(&root, cx);
    let editor = open(&bench, cx, &root.join("a.txt"));
    bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
    let refused = note(&bench, cx).expect("Run is refused");
    assert!(refused.starts_with("No run configurations"), "{refused}");
    for _ in 0..40 {
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    assert_eq!(note(&bench, cx).as_ref(), Some(&refused), "after 40 s");
    typed(cx, "x");
    assert_eq!(note(&bench, cx).as_ref(), Some(&refused), "after typing");
    for key in ["right", "down", "cmd-1", "escape", "cmd-4", "escape"] {
        keys(cx, key);
        assert_eq!(note(&bench, cx).as_ref(), Some(&refused), "after {key}");
    }
    open(&bench, cx, &root.join("b.txt"));
    open(&bench, cx, &root.join("a.txt"));
    assert_eq!(note(&bench, cx).as_ref(), Some(&refused), "after opening");
    // A problem at the caret stands beside it.
    editor.update(cx, |e, cx| {
        e.go_to(0, 1, cx);
        let problem = Diagnostic {
            severity: "error".into(),
            end_character: 4,
            message: "a problem".into(),
            source: Some("test".into()),
            ..Default::default()
        };
        e.set_diagnostics(&[problem], cx);
    });
    cx.run_until_parked();
    let status = editor.read_with(cx, |e, _| e.status());
    assert!(status.problem_at_caret.is_some(), "the caret is on it");
    let (answer, name) = drawn(cx, "answer").expect("the answer is drawn");
    assert_eq!(name, refused);
    let (problem, name) = drawn(cx, "status-message").expect("the problem is drawn");
    assert!(name.contains("a problem"), "{name}");
    assert!(problem.x >= answer.x + answer.w, "{answer:?} {problem:?}");

    // What does not apply takes nothing away; saving does.
    action(&bench, cx, "FerrisIDEA.PressAnswer");
    assert_eq!(note(&bench, cx).as_ref(), Some(&refused), "no button");
    keys(cx, "cmd-s");
    assert_eq!(note(&bench, cx), None, "saved");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0061 AK-46: every way to the button and to the cross.
#[gpui::test]
fn the_button_and_the_cross_by_mouse_and_by_key(cx: &mut TestAppContext) {
    let root = workspace("answer-button", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    let editor = open(&bench, cx, &root.join("a.txt"));
    let line = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        bench.update_in(cx, |b, window, cx| b.focus_line(window, cx).is_some())
    };
    let answer =
        StatusAnswer::failure("Nicht gestartet").with_button("Anzeigen", "FerrisIDEA.FocusLine");
    let show = |cx: &mut VisualTestContext| {
        bench.update(cx, |b, cx| b.set_answer(answer.clone(), cx));
        assert!(in_code(&editor, cx), "an answer takes no focus");
    };
    let to_the_bar = "alt-shift-f6";
    let ways: [&dyn Fn(&mut VisualTestContext); 3] = [
        &|cx| click(cx, "answer-button"),
        &|cx| keys(cx, PRESS),
        &|cx| {
            // The status bar is the last area; its first stop is the button.
            for _ in 0..12 {
                keys(cx, to_the_bar);
                let at = bench.update_in(cx, |b, window, cx| b.focused_area(window, cx));
                if at == Some(ferris_idea_workbench::Area::Status) {
                    break;
                }
            }
            press(cx, "enter");
        },
    ];
    for (i, way) in ways.iter().enumerate() {
        show(cx);
        let before = line(cx);
        way(cx);
        assert_ne!(line(cx), before, "way {i} presses it");
        assert_eq!(note(&bench, cx), None, "way {i}");
        assert!(in_code(&editor, cx), "way {i}: the focus");
    }
    let ways: [&dyn Fn(&mut VisualTestContext); 3] = [
        &|cx| click(cx, "answer-dismiss"),
        &|cx| action(&bench, cx, "FerrisIDEA.DismissAnswer"),
        &|cx| {
            for _ in 0..12 {
                keys(cx, to_the_bar);
                let at = bench.update_in(cx, |b, window, cx| b.focused_area(window, cx));
                if at == Some(ferris_idea_workbench::Area::Status) {
                    break;
                }
            }
            keys(cx, "tab");
            press(cx, "enter");
        },
    ];
    for (i, way) in ways.iter().enumerate() {
        show(cx);
        let before = line(cx);
        way(cx);
        assert_eq!(line(cx), before, "way {i} does not press the button");
        assert_eq!(note(&bench, cx), None, "way {i} dismisses");
        assert!(in_code(&editor, cx), "way {i}: the focus");
    }
    assert!(drawn(cx, "answer").is_none());
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0061 AK-46: with Success Notes off a success is only in Notifications.
#[gpui::test]
fn the_switch_hides_successes_only(cx: &mut TestAppContext) {
    let root = workspace("answer-switch", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    let shown = |cx: &mut VisualTestContext, answer: StatusAnswer| {
        bench.update(cx, |b, cx| b.set_answer(answer, cx));
        drawn(cx, "answer").map(|(_, name)| name)
    };
    let done = || StatusAnswer::outcome("Zweig gewechselt");
    assert_eq!(shown(cx, done()).as_deref(), Some("Zweig gewechselt"));
    action(&bench, cx, "FerrisIDEA.SuccessNotes");
    assert_eq!(shown(cx, done()), None);
    assert_eq!(bench.read_with(cx, |b, cx| b.status_message(cx)), None);
    let newest = bench.read_with(cx, |b, _| b.notifications()[0].text.clone());
    assert_eq!(newest, "Zweig gewechselt");
    for always in [
        StatusAnswer::failure("Nicht gestartet"),
        done().with_button("Zurück", "FerrisIDEA.FocusLine"),
    ] {
        let text = always.text.clone();
        assert_eq!(shown(cx, always), Some(text));
    }
    let plain = "A plain sentence";
    bench.update(cx, |b, cx| b.hold_status(plain.into(), cx));
    assert_eq!(
        drawn(cx, "answer").map(|(_, name)| name).as_deref(),
        Some(plain)
    );
    action(&bench, cx, "FerrisIDEA.SuccessNotes");
    assert!(shown(cx, done()).is_some());
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0061 AK-48.
#[gpui::test]
fn the_rows_of_notifications_by_keyboard(cx: &mut TestAppContext) {
    let root = workspace("answer-rows", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    let _editor = open(&bench, cx, &root.join("a.txt"));
    for (i, with) in [false, true, false].into_iter().enumerate() {
        let mut answer = StatusAnswer::failure(format!("Answer {i}"));
        if with {
            answer = answer.with_button("Anzeigen", "FerrisIDEA.FocusLine");
        }
        bench.update(cx, |b, cx| b.set_answer(answer, cx));
        drawn(cx, "answer").expect("drawn, so listed");
    }
    action(&bench, cx, "FerrisIDEA.DismissAnswer");
    let on = |cx: &mut VisualTestContext| {
        cx.read(|cx| {
            ferris_idea_workbench::appearance::ide_settings(cx)
                .appearance
                .focus_line
        })
    };
    let row = |cx: &mut VisualTestContext| selected_row(cx);
    let before = on(cx);
    keys(cx, "cmd-alt-1");
    assert_eq!(row(cx).as_deref(), Some("Answer 2"), "the newest first");
    keys(cx, "enter");
    assert_eq!(on(cx), before, "a row without a button");
    keys(cx, "down");
    assert_eq!(row(cx).as_deref(), Some("Answer 1"));
    keys(cx, "enter");
    assert_ne!(on(cx), before, "Return presses the button of the row");
    keys(cx, "end");
    assert_eq!(row(cx).as_deref(), Some("Answer 0"));
    keys(cx, "down home up");
    assert_eq!(row(cx).as_deref(), Some("Answer 2"));
    let focused = bench.update_in(cx, |b, window, cx| {
        b.tool_window_focused(ToolWindow::Notifications, window, cx)
    });
    assert!(focused);
    click(cx, "notification-button-1");
    assert_eq!(on(cx), before, "and a click");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0319 AK-32: a refused run is spoken once, however long it stands and whatever is drawn
/// meanwhile; refused again it is spoken again. A hidden success is not spoken.
#[gpui::test]
fn each_answer_is_spoken_once(cx: &mut TestAppContext) {
    use ferris_idea_uidriver::Live;
    let root = workspace("answer-spoken", &[("a.txt", "one\n")]);
    let (bench, cx) = window(&root, cx);
    open(&bench, cx, &root.join("a.txt"));
    keys(cx, "cmd-s");
    let run = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| b.run_selected(window, cx));
        spoken(cx)
    };
    let first = run(cx);
    let refused = note(&bench, cx).expect("Run is refused");
    let [(id, words, urgency)] = &*first else {
        panic!("one announcement: {first:?}");
    };
    assert_eq!((words, *urgency), (&refused, Live::Assertive));
    for key in ["x", "right", "cmd-1", "escape"] {
        keys(cx, key);
        assert_eq!(spoken(cx), first, "the same element after {key}");
    }
    let again = run(cx);
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(again[0].1, refused);
    assert_ne!(again[0].0, *id, "refused again is said again");

    // The next answer takes the place of the first; nothing else is spoken.
    bench.update(cx, |b, cx| {
        b.set_answer(StatusAnswer::outcome("Zweig gewechselt"), cx)
    });
    let done = spoken(cx);
    assert_eq!(done.len(), 1);
    assert_eq!((&*done[0].1, done[0].2), ("Zweig gewechselt", Live::Polite));
    action(&bench, cx, "FerrisIDEA.SuccessNotes");
    bench.update(cx, |b, cx| {
        b.set_answer(StatusAnswer::outcome("Fertig"), cx)
    });
    assert!(spoken(cx).iter().all(|(_, words, _)| words != "Fertig"));
    let _ = std::fs::remove_dir_all(&root);
}
