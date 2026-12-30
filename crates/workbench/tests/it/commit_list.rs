//! `SPEC-0063` v17 (AK-21, AK-22): the file list of the Commit window by mouse, and the question of
//! Rollback by keyboard, in a window of the test harness.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::semantics;
use gpui::{KeyUpEvent, Keystroke, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};
use gpui::{VisualTestContext, px};

use crate::branch_switch_host::Remote;
use crate::rollback_ways::{
    BASE, MINE, UNKEPT, asked, click, commit_window, disk, drawn, project, put,
};
use crate::undo_redo::{done, git, keys, until, window_of};

fn height(cx: &mut VisualTestContext, id: &str) -> f32 {
    drawn(cx, id).unwrap_or_else(|| panic!("no {id}"));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let node = tree.iter().find(|n| n.test_id() == Some(id)).unwrap();
        node.visible_bounds.unwrap().h
    })
}

fn double_click(cx: &mut VisualTestContext, id: &str) {
    let (_, position) = drawn(cx, id).unwrap();
    for click_count in [1, 2] {
        let button = MouseButton::Left;
        cx.simulate_event(MouseDownEvent {
            position,
            button,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button,
            click_count,
            ..Default::default()
        });
    }
    cx.run_until_parked();
}

#[gpui::test]
fn one_click_shows_the_difference_and_the_keyboard_stays(cx: &mut TestAppContext) {
    let root = project("one-click");
    let deep = "src/a folder with a long name/that goes on and on/file.txt";
    std::fs::create_dir_all(root.join(deep).parent().unwrap()).unwrap();
    put(&root, deep, BASE);
    assert!(git(&root, &["add", "."]) && git(&root, &["commit", "-q", "-m", "deep"]));
    for name in ["a.txt", "b.txt", deep] {
        put(&root, name, MINE);
    }
    let (bench, cx) = window_of(&root, false, cx);
    let commit = commit_window(&bench, 3, cx);
    let shown = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let diff = bench.read_with(cx, |b, _| b.diff_view())?;
        Some(diff.read_with(cx, |d, _| d.title().to_owned()))
    };
    let in_list = |cx: &mut VisualTestContext| {
        let list = commit.read_with(cx, |c, _| c.list_focus());
        cx.update(|window, _| list.is_focused(window))
    };
    for name in ["b.txt", "a.txt"] {
        click(cx, &format!("commit-row-{name}"));
        assert_eq!(shown(cx).as_deref(), Some(name));
        assert!(in_list(cx), "{name}");
    }
    keys(cx, "down");
    let current = commit.read_with(cx, |c, _| c.current());
    assert_eq!(current.as_deref(), Some("b.txt"));

    double_click(cx, "commit-row-b.txt");
    assert_eq!(shown(cx).as_deref(), Some("b.txt"));
    assert!(!in_list(cx), "the difference has the keyboard");
    keys(cx, "escape");
    assert_eq!(shown(cx), None);

    let (one, two) = (
        height(cx, "commit-row-a.txt"),
        height(cx, &format!("commit-row-{deep}")),
    );
    assert!(px(two) >= px(one + 14.), "{one} {two}");
    done(&root);
}

/// Return, also let go again: a control is pressed then.
pub(crate) fn press(cx: &mut VisualTestContext) {
    keys(cx, "enter");
    let keystroke = Keystroke::parse("enter").unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

#[gpui::test]
fn the_question_of_rollback_by_keyboard(cx: &mut TestAppContext) {
    let root = project("keys");
    put(&root, "a.txt", MINE);
    let (bench, cx) = window_of(&root, false, cx);
    let commit = commit_window(&bench, 1, cx);
    for go in [false, true] {
        commit.update(cx, |c, cx| c.ask_rollback(cx));
        assert!(asked(cx).is_some());
        if go {
            keys(cx, "shift-tab");
        }
        press(cx);
        assert_eq!(asked(cx), None);
        let left = if go { BASE } else { MINE };
        assert_eq!(disk(&root), [left, BASE, BASE]);
        let list = commit.read_with(cx, |c, _| c.list_focus());
        assert!(cx.update(|window, _| list.is_focused(window)));
    }

    // Escape cancels too, and from the message the caret stays in it.
    put(&root, "a.txt", MINE);
    commit.update(cx, |c, _| c.refresh());
    let message = commit.read_with(cx, |c, cx| c.focus(cx));
    for typing in [false, true] {
        commit.update(cx, |c, cx| c.ask_rollback(cx));
        assert!(asked(cx).is_some());
        if typing {
            cx.update(|window, cx| window.focus(&message, cx));
        }
        keys(cx, "escape");
        assert_eq!(asked(cx), None);
        assert_eq!(cx.update(|window, _| message.is_focused(window)), typing);
    }
    assert_eq!(disk(&root), [MINE, BASE, BASE]);
    done(&root);
}

/// The second question, about a text the Local History cannot keep, has Cancel first as well: here
/// and for a project on another computer, whose answer comes later.
#[gpui::test]
fn roll_back_anyway_by_keyboard(cx: &mut TestAppContext) {
    let big = "x".repeat(ferris_idea_core::MAX_RECORDED_BYTES as usize + 1);
    for far in [false, true] {
        let root = project(&format!("anyway-keys-{far}"));
        put(&root, "a.txt", MINE);
        put(&root, "b.txt", &big);
        let changed = [MINE, &big, BASE];
        let (host, bench, cx) = if far {
            let (host, cx) = Remote::open(&root, cx);
            let bench = host.bench.clone();
            (Some(host), bench, cx)
        } else {
            let (bench, cx) = window_of(&root, false, cx);
            (None, bench, cx)
        };
        let commit = commit_window(&bench, 2, cx);
        for go in [false, true] {
            commit.update(cx, |c, cx| c.ask_rollback(cx));
            assert!(asked(cx).is_some());
            keys(cx, "shift-tab");
            press(cx);
            until(cx, "the program says what it cannot keep", |cx| {
                asked(cx).as_deref() == Some(UNKEPT)
            });
            if go {
                keys(cx, "shift-tab");
            }
            press(cx);
            assert_eq!(asked(cx), None);
            if !go {
                assert!(disk(&root) == changed, "Return alone changes nothing");
            }
        }
        until(cx, "both are rolled back", |_| disk(&root) == [BASE; 3]);
        match host {
            Some(host) => host.done(),
            None => done(&root),
        }
    }
}
