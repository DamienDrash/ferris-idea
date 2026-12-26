//! `SPEC-0072` AK-46 in a window of the test harness: the completion list is used with the mouse
//! alone. The console of a Redis store gives a long list without any server or language server.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::semantics;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// The middle of the drawn row `i`, `None` while it is not shown.
fn row(cx: &mut VisualTestContext, i: usize) -> Option<gpui::Point<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let id = format!("completion-row-{i}");
        let r = tree
            .iter()
            .find(|n| n.test_id() == Some(id.as_str()))?
            .visible_bounds
            .filter(|r| r.w > 0. && r.h > 0.)?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    })
}

fn press(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, click_count: usize) {
    cx.simulate_event(gpui::MouseDownEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: gpui::MouseButton::Left,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: gpui::MouseButton::Left,
        click_count,
    });
    cx.run_until_parked();
}

fn text(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity());
    editor.unwrap().read_with(cx, |e, _| e.state.buffer.text())
}

#[gpui::test]
fn the_list_is_used_with_the_mouse(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-completion-mouse-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let console = root.join("console.redis");
    std::fs::write(&console, "").unwrap();
    let dir = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&dir, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| {
        b.open(&console, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();

    let open = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("ctrl-space");
        cx.run_until_parked();
        bench
            .read_with(cx, |b, _| b.completion_items())
            .expect("the list is open")
    };
    let selected =
        |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.completion_selected_label());

    // A click selects and inserts nothing; the row stays where it was.
    let items = open(cx);
    assert!(items.len() > 20, "{items:?}");
    let third = row(cx, 3).expect("the fourth row is shown");
    press(cx, third, 1);
    assert_eq!(selected(cx).as_ref(), Some(&items[3]));
    assert_eq!(text(&bench, cx), "");
    assert_eq!(row(cx, 3), Some(third));

    // The wheel shows later rows and leaves the selection.
    assert_eq!(row(cx, 12), None);
    cx.simulate_event(gpui::ScrollEvent {
        position: third,
        delta: gpui::ScrollDelta::Lines(point(0., -5.)),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    assert_eq!(selected(cx).as_ref(), Some(&items[3]));
    let later = row(cx, 12).expect("a later row is shown");

    // A double click inserts the row under the pointer, also in the scrolled list.
    press(cx, later, 1);
    assert_eq!(row(cx, 12), Some(later), "the first click moves nothing");
    press(cx, later, 2);
    assert_eq!(text(&bench, cx), items[12]);
    assert_eq!(bench.read_with(cx, |b, _| b.completion_items()), None);

    // The editor kept the focus: text typed after a click narrows the list.
    cx.simulate_keystrokes("cmd-a backspace");
    open(cx);
    let second = row(cx, 1).expect("the second row is shown");
    press(cx, second, 1);
    cx.simulate_input("hgeta");
    cx.run_until_parked();
    assert_eq!(text(&bench, cx), "hgeta");
    assert_eq!(
        bench.read_with(cx, |b, _| b.completion_items()),
        Some(vec!["HGETALL".to_owned()])
    );
    let _ = std::fs::remove_dir_all(&root);
}
