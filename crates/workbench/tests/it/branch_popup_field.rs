//! `SPEC-0068` v18 behaviours 39 and 40 (AK-27, AK-28): the field of the branch popup is one to click
//! and to clear, long names are shortened in their middle, and the whole name shows for the row
//! under the pointer and for the selected one. In a window of the test harness.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::branches_model::BranchRow;
use ferris_idea_workbench::semantics::Rect;
use ferris_idea_workbench::{BranchesEvent, BranchesView, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

use crate::undo_redo::git;

const LONG: &str =
    "feature/customer-portal/2026-12-rework-of-the-invoice-export-with-attachments-and-signature";

type Popup = Entity<BranchesView>;

fn popup(
    tag: &str,
    cx: &mut TestAppContext,
) -> Option<(Entity<WorkbenchView>, Popup, &'static mut VisualTestContext)> {
    let root = super::chords_in_text_inputs::workspace(tag)?;
    let upstream = format!("refs/remotes/origin/{LONG}");
    let merge = format!("refs/heads/{LONG}");
    for args in [
        &["branch", "short"][..],
        &["branch", LONG],
        &["config", "remote.origin.url", "https://example.invalid/r"],
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
        &["update-ref", &upstream, "HEAD"],
        &["config", &format!("branch.{LONG}.remote"), "origin"],
        &["config", &format!("branch.{LONG}.merge"), &merge],
    ] {
        assert!(git(&root, args), "{args:?}");
    }
    ferris_idea_core::trust::trust_for_process(&root);
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| b.open_branches(window, cx));
    cx.run_until_parked();
    let popup = bench.read_with(cx, |b, _| b.branches_popup()).unwrap();
    Some((bench, popup, cx))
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

fn middle(cx: &mut VisualTestContext, name: &str) -> gpui::Point<gpui::Pixels> {
    let r = place(cx, name).unwrap_or_else(|| panic!("no {name}"));
    point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))
}

fn row(popup: &Popup, cx: &mut VisualTestContext, name: &str, remote: bool) -> usize {
    popup.read_with(cx, |p, _| {
        let rows = &p.list().rows;
        let at = rows.iter().position(
            |r| matches!(r, BranchRow::Branch(b) if b.name == name && b.remote == remote),
        );
        at.unwrap_or_else(|| panic!("no {name} in {rows:?}"))
    })
}

fn whole(popup: &Popup, cx: &mut VisualTestContext) -> Option<(String, Option<String>)> {
    popup.read_with(cx, |p, _| p.whole_name())
}

#[gpui::test]
fn a_long_name_is_whole_under_the_pointer_and_for_the_selected_row(cx: &mut TestAppContext) {
    let Some((_, popup, cx)) = popup("branch-long", cx) else {
        return;
    };
    assert_eq!(whole(&popup, cx), None, "main is short");

    let long = row(&popup, cx, LONG, false);
    let at = middle(cx, &format!("branches-row-{long}"));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let upstream = Some(format!("origin/{LONG}"));
    assert_eq!(whole(&popup, cx), Some((LONG.to_owned(), upstream.clone())));
    let short = row(&popup, cx, "short", false);
    let at = middle(cx, &format!("branches-row-{short}"));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(whole(&popup, cx), None);

    // With the keyboard alone: the selected row counts, wherever the pointer rests.
    for _ in 0..40 {
        if popup.read_with(cx, |p, _| p.list().selected) == Some(long) {
            break;
        }
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
    }
    assert_eq!(whole(&popup, cx), Some((LONG.to_owned(), upstream)));
}

#[gpui::test]
fn the_field_is_clicked_typed_in_and_cleared(cx: &mut TestAppContext) {
    let Some((_, popup, cx)) = popup("branch-field", cx) else {
        return;
    };
    let focused = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| popup.read(cx).focus(cx).is_focused(window))
    };
    let all = popup.read_with(cx, |p, _| p.list().rows.len());
    assert!(place(cx, "branches-field-clear").is_none());
    // Anywhere in the frame, also on the magnifier.
    cx.update(|window, cx| window.blur(cx));
    let field = place(cx, "branches-field").unwrap();
    let edge = point(px(field.x + 4.), px(field.y + field.h / 2.));
    cx.simulate_click(edge, Modifiers::none());
    cx.run_until_parked();
    assert!(focused(cx));

    cx.simulate_input("invoice");
    cx.run_until_parked();
    assert!(popup.read_with(cx, |p, _| p.list().rows.len()) < all);
    row(&popup, cx, LONG, false);
    let clear = middle(cx, "branches-field-clear");
    cx.simulate_click(clear, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(popup.read_with(cx, |p, _| p.list().rows.len()), all);
    assert!(focused(cx), "the keys stay in the field");
}

/// The shortcut the last line of the popup names: ⌘↩, elsewhere Ctrl+Enter.
#[gpui::test]
fn the_modifier_of_the_platform_merges(cx: &mut TestAppContext) {
    let Some((_, popup, cx)) = popup("branch-merge", cx) else {
        return;
    };
    popup.update(cx, |p, cx| p.select_branch("short", cx));
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = heard.clone();
    let _listening = cx.update(|_, cx| {
        cx.subscribe(&popup, move |_, event: &BranchesEvent, _| {
            out.borrow_mut().push(event.clone())
        })
    });
    cx.simulate_keystrokes("secondary-enter");
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [BranchesEvent::Merge("short".into())]);
}
