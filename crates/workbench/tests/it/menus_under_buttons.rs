//! `SPEC-0061` v32 behaviour 81 (AK-58): a menu opened from a button starts right under the button
//! and stays inside the window, in a window of the test harness.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::semantics::Rect;
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

fn window(
    tag: &str,
    cx: &mut TestAppContext,
) -> Option<(Entity<WorkbenchView>, &'static mut VisualTestContext)> {
    let root = super::chords_in_text_inputs::workspace(tag)?;
    ferris_idea_core::trust::trust_for_process(&root);
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    cx.run_until_parked();
    Some((bench, cx))
}

/// Where the element annotated with the test id `id` was painted in the last frame, as far as it is
/// in view.
fn place(cx: &mut VisualTestContext, id: &str) -> Option<Rect> {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter()
            .find(|n| n.test_id() == Some(id))?
            .visible_bounds
    })
}

/// Clicks `button` and gives its place and the place of the menu `menu`.
fn opened(cx: &mut VisualTestContext, button: &str, menu: &str) -> (Rect, Rect) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let b = place(cx, button).unwrap_or_else(|| panic!("no {button}"));
    let middle = point(px(b.x + b.w / 2.), px(b.y + b.h / 2.));
    cx.simulate_click(middle, Modifiers::none());
    cx.run_until_parked();
    let m = place(cx, menu).unwrap_or_else(|| panic!("{button} opened no {menu}"));
    cx.simulate_click(middle, Modifiers::none());
    cx.run_until_parked();
    (b, m)
}

const TOOLBAR: [(&str, &str); 2] = [
    ("settings-button", "settings-menu"),
    ("run-more", "run-more-menu"),
];

#[gpui::test]
fn a_menu_opens_right_under_its_button(cx: &mut TestAppContext) {
    let Some((bench, cx)) = window("menus-under", cx) else {
        return;
    };
    let mut wrong = Vec::new();
    let mut check = |cx: &mut VisualTestContext, button: &str, menu: &str| {
        let (b, m) = opened(cx, button, menu);
        // The frame's line is drawn around the annotated box.
        let gap = m.y - (b.y + b.h);
        if !(-0.5..=4.).contains(&gap) {
            wrong.push(format!("{button}: {gap} px, {b:?} {m:?}"));
        }
        assert!(m.x >= 0. && m.x + m.w <= 1372., "{button}: {m:?}");
        // One edge is the button's.
        let edges = [m.x - b.x, m.x + m.w - (b.x + b.w)];
        if !edges.iter().any(|d| d.abs() <= 2.) {
            wrong.push(format!("{button}: beside it, {b:?} {m:?}"));
        }
    };
    for (button, menu) in TOOLBAR {
        check(cx, button, menu);
    }
    check(cx, "project-view-chooser", "project-view-menu");
    check(cx, "project-header-options", "header-options-menu");
    bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
    cx.run_until_parked();
    for filter in ["branch", "user", "date", "paths"] {
        check(
            cx,
            &format!("git-log-filter-{filter}"),
            "git-log-filter-menu",
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui::test]
fn in_a_low_window_the_menu_stays_inside(cx: &mut TestAppContext) {
    let Some((_, cx)) = window("menus-inside", cx) else {
        return;
    };
    let (w, h) = (1000., 150.);
    cx.simulate_resize(size(px(w), px(h)));
    cx.run_until_parked();
    let mut seen = 0;
    for (button, menu) in TOOLBAR {
        let (b, m) = opened(cx, button, menu);
        assert!(m.x >= 0. && m.x + m.w <= w, "{button}: {m:?}");
        assert!(m.y >= 0. && m.y + m.h <= h, "{button}: {m:?}");
        // Pushed up from under its button: there was too little room.
        seen += usize::from(m.y < b.y + b.h);
    }
    assert!(seen > 0, "a menu had no room below its button");
}
