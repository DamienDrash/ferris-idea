//! Closing one tab with unsaved changes asks before anything is lost, in a window of the test
//! harness (`SPEC-0059` v9.13 AK-21, AK-22).

#![cfg(target_os = "macos")]

use ferris_idea_workbench::{drawn_prompt, hit_targets};
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{Bench, done, keys, open, text, typed, until, window_of, workspace};

/// The middle of the only tab's close button, or of the tab itself.
fn tab_at(cx: &mut VisualTestContext, name: &str) -> Point<Pixels> {
    hit_targets::enable();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let r = hit_targets::get(name).unwrap_or_else(|| panic!("{name} is drawn"));
    point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))
}

/// Close Tab of the menu bar.
fn menu_bar(bench: &Bench, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("CloseContent", window, cx)
    });
    cx.run_until_parked();
}

fn unsaved_tab_asks(in_process: bool, cx: &mut TestAppContext) {
    let tag = if in_process { "close-store" } else { "close" };
    let root = workspace(tag, &[("notes.txt", "first\n")]);
    let file = root.join("notes.txt");
    let (bench, cx) = window_of(&root, in_process, cx);
    let tabs = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.main_tab_titles().len());
    let disk = || std::fs::read_to_string(&file).unwrap();
    // The backend of an in-process window lets the document go in the background.
    let let_go = |cx: &mut VisualTestContext| {
        until(cx, "the document is let go", |_| {
            ferris_idea_editor::documents::DocumentRegistry::global()
                .get(&file)
                .is_none()
        })
    };
    let editor = open(&bench, cx, &file);
    typed(cx, "new ");
    assert_eq!(text(&editor, cx), "new first\n");

    // The close button, a middle click, Close in the tab's menu, the key and the menu bar ask, and
    // nothing closes until the answer, however often.
    for way in ["button", "middle", "menu", "menu again", "key", "menu bar"] {
        match way {
            "key" => cx.simulate_keystrokes("cmd-w"),
            "menu bar" => menu_bar(&bench, cx),
            "button" => {
                let at = tab_at(cx, "tab-0-close");
                cx.simulate_click(at, Modifiers::none());
            }
            "middle" => {
                let at = tab_at(cx, "tab-0");
                cx.simulate_mouse_down(at, MouseButton::Middle, Modifiers::none());
                cx.simulate_mouse_up(at, MouseButton::Middle, Modifiers::none());
            }
            _ => {
                let at = tab_at(cx, "tab-0");
                cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
                cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
                cx.run_until_parked();
                bench.update_in(cx, |b, window, cx| {
                    assert!(b.choose_context_item("Close", window, cx));
                });
            }
        }
        cx.run_until_parked();
        let (message, _) = cx
            .pending_prompt()
            .unwrap_or_else(|| panic!("{way}: a question, not a silent close"));
        assert!(message.contains("notes.txt"), "{way}: {message}");
        // Closing again while the question is open does nothing: one answer ends it.
        menu_bar(&bench, cx);
        assert_eq!(tabs(cx), 1, "{way}: closed again");
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt(), "{way}: one question");
        assert_eq!(tabs(cx), 1, "{way}: Cancel keeps the tab");
        assert_eq!(text(&editor, cx), "new first\n", "{way}");
    }

    // Don't Save: the disk keeps its text and the file opens again as it was saved.
    let close = |cx: &mut VisualTestContext, answer: &str| {
        let at = tab_at(cx, "tab-0-close");
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_prompt_answer(answer);
        until(cx, "the tab closes", |cx| tabs(cx) == 0);
    };
    close(cx, "Don't Save");
    assert_eq!(disk(), "first\n");
    drop(editor);
    let_go(cx);
    let editor = open(&bench, cx, &file);
    until(cx, "the saved text", |cx| text(&editor, cx) == "first\n");

    // Save writes the file and closes the tab.
    typed(cx, "kept ");
    close(cx, "Save");
    until(cx, "the file is saved", |_| disk() == "kept first\n");
    // Without changes the tab closes at once.
    drop(editor);
    open(&bench, cx, &file);
    keys(cx, "escape");
    let at = tab_at(cx, "tab-0-close");
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(tabs(cx), 0);
    done(&root);
}

#[gpui::test]
fn closing_an_unsaved_tab_asks(cx: &mut TestAppContext) {
    unsaved_tab_asks(false, cx);
}

/// The same in a `local://` window, as every project opens (`SPEC-0317` v17).
#[gpui::test]
fn closing_an_unsaved_tab_asks_in_a_store_window(cx: &mut TestAppContext) {
    unsaved_tab_asks(true, cx);
}

/// AK-22, with the question Linux and Windows draw: the key asks in the main and in a split group,
/// the same key again neither closes nor answers, Escape gives the text the focus back, and only
/// Don't Save drops the change.
fn the_key_asks(in_process: bool, cx: &mut TestAppContext) {
    let tag = if in_process { "key-store" } else { "key" };
    let root = workspace(tag, &[("a.txt", "one\n"), ("b.txt", "two\n")]);
    cx.update(|cx| cx.set_prompt_builder(drawn_prompt::renderer));
    let (bench, cx) = window_of(&root, in_process, cx);
    let asked = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| drawn_prompt::shown(window).map(|p| p.read(cx).message().to_owned()))
    };
    open(&bench, cx, &root.join("a.txt"));
    let editor = open(&bench, cx, &root.join("b.txt"));
    for (group, before, after) in [("main", "two\n", "xy"), ("split", "xytwo\n", "zw")] {
        if group == "split" {
            bench.update_in(cx, |b, window, cx| {
                b.menu_action("SplitAndMoveRight", window, cx)
            });
            cx.run_until_parked();
        }
        let editor = if group == "main" {
            editor.clone()
        } else {
            bench
                .read_with(cx, |b, _| b.active_editor_entity())
                .expect("the split editor")
        };
        assert_eq!(text(&editor, cx), before, "{group}");
        editor.update(cx, |e, cx| e.select_range(0..0, cx));
        typed(cx, &after[..1]);
        let changed = format!("{}{before}", &after[..1]);
        for press in 1..=3 {
            keys(cx, "cmd-w");
            assert_eq!(
                asked(cx).as_deref(),
                Some("Save changes to b.txt before closing?"),
                "{group}: press {press}"
            );
            assert_eq!(text(&editor, cx), changed, "{group}: press {press}");
        }
        keys(cx, "escape");
        assert_eq!(asked(cx), None, "{group}: Escape answers");
        assert_eq!(
            bench.read_with(cx, |b, _| b.active_path()),
            Some(root.join("b.txt")),
            "{group}: the tab stays"
        );
        // What is typed next goes on at the caret.
        typed(cx, &after[1..]);
        assert_eq!(text(&editor, cx), format!("{after}{before}"), "{group}");
    }
    drop(editor);

    keys(cx, "cmd-w");
    cx.executor().advance_clock(drawn_prompt::SETTLE);
    let discard = cx.update(|window, cx| {
        let p = drawn_prompt::shown(window).expect("the question").read(cx);
        let ix = p.answers().iter().position(|a| a.label() == "Don't Save");
        p.answer_bounds(ix.unwrap()).unwrap().center()
    });
    cx.simulate_click(discard, Modifiers::none());
    until(cx, "the split tab closes", |cx| {
        bench.read_with(cx, |b, _| b.active_path()) == Some(root.join("a.txt"))
    });
    assert_eq!(asked(cx), None);
    assert_eq!(
        std::fs::read_to_string(root.join("b.txt")).unwrap(),
        "two\n"
    );
    until(cx, "the document is let go", |_| {
        ferris_idea_editor::documents::DocumentRegistry::global()
            .get(&root.join("b.txt"))
            .is_none()
    });
    done(&root);
}

#[gpui::test]
fn the_key_asks_in_both_groups(cx: &mut TestAppContext) {
    the_key_asks(false, cx);
}

#[gpui::test]
fn the_key_asks_in_both_groups_of_a_store_window(cx: &mut TestAppContext) {
    the_key_asks(true, cx);
}
