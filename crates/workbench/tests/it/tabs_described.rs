//! `SPEC-0059` v9.15 behaviour 32 (AK-23) and `SPEC-0084` v8 (AK-19): the tabs of the editor say what
//! they are, their close button is easy to hit, and Close Tab closes the tab in front, also the diff
//! viewer's. In a window of the test harness.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;

use ferris_idea_uidriver::tree::{Rect, UiNode};
use ferris_idea_uidriver::{AxAction, Role};
use ferris_idea_workbench::semantics;
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::rollback_ways::{MINE, click, commit_window, drawn, project, put};
use crate::undo_redo::{done, keys, open, typed, until, window_of, workspace};

/// What the window says of the tabs and of what is on them, by test id.
#[track_caller]
fn said(cx: &mut VisualTestContext) -> BTreeMap<String, UiNode> {
    drawn(cx, "tab-0");
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut all = BTreeMap::new();
        for node in tree.iter() {
            let id = node.test_id().unwrap_or_default().to_owned();
            if !["tab-", "diff-tab"].iter().any(|p| id.starts_with(p)) {
                continue;
            }
            assert_ne!(node.role(), Role::GenericContainer, "no role: {id}");
            assert!(!node.name().unwrap_or_default().is_empty(), "no name: {id}");
            assert!(node.node.supports_action(AxAction::Click), "{id}");
            assert!(node.effects.is_some(), "no effects: {id}");
            all.insert(id, node.clone());
        }
        all
    })
}

fn place(cx: &mut VisualTestContext, id: &str) -> Rect {
    said(cx)[id].visible_bounds.expect("in view")
}

/// A click 1 px inside the upper left corner of `id`, away from its picture.
fn click_corner(cx: &mut VisualTestContext, id: &str) {
    let r = place(cx, id);
    assert_eq!((r.w, r.h), (24., 24.), "{id}");
    cx.simulate_click(point(px(r.x + 1.), px(r.y + 1.)), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_tab_says_what_it_is_and_its_buttons_are_easy_to_hit(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = workspace("tabs", &[("one.txt", "1\n"), ("sub/two.txt", "2\n")]);
    let (bench, cx) = window_of(&root, false, cx);
    let count = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.main_tab_titles().len());
    open(&bench, cx, &root.join("one.txt"));
    open(&bench, cx, &root.join("sub/two.txt"));
    typed(cx, "new ");

    let all = said(cx);
    let (one, two) = (&all["tab-0"], &all["tab-1"]);
    assert_eq!((one.role(), two.role()), (Role::Tab, Role::Tab));
    assert_eq!((one.name(), two.name()), (Some("one.txt"), Some("two.txt")));
    assert_eq!((one.selected(), two.selected()), (Some(false), Some(true)));
    assert_eq!(one.node.description(), Some("one.txt"));
    assert_eq!(two.node.description(), Some("sub/two.txt, unsaved changes"));
    assert_eq!(all["tab-0-close"].role(), Role::Button);
    assert_eq!(all["tab-0-close"].name(), Some("Close one.txt"));

    // The larger place to hit takes no room: it ends with the tab, whose border of 1 px is not in the
    // bounds the tree gives.
    let (tab, close) = (place(cx, "tab-0"), place(cx, "tab-0-close"));
    assert!(close.x + close.w <= tab.x + tab.w + 1., "{tab:?} {close:?}");
    assert!(close.y >= tab.y - 0.5 && close.y + close.h <= tab.y + tab.h + 0.5);

    // The pin of the tab in front, set by its action, taken off with the mouse.
    let pin = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.menu_action("PinActiveEditorTab", window, cx)
        });
    };
    pin(cx);
    let all = said(cx);
    let pinned = all
        .values()
        .find(|n| n.name() == Some("Unpin two.txt"))
        .expect("the pin has a name");
    let at = pinned.test_id().unwrap().to_owned();
    let tab = &all[at.strip_suffix("-pin").expect("the pin of a tab")];
    assert_eq!(
        tab.node.description(),
        Some("sub/two.txt, unsaved changes, pinned")
    );
    click_corner(cx, &at);
    assert!(said(cx).keys().all(|id| !id.ends_with("-pin")));
    assert_eq!(count(cx), 2, "unpinned, not closed");
    // And by its action alone.
    pin(cx);
    assert!(said(cx).keys().any(|id| id.ends_with("-pin")));
    pin(cx);
    assert!(said(cx).keys().all(|id| !id.ends_with("-pin")));

    let one = said(cx)
        .values()
        .find(|n| n.name() == Some("Close one.txt"))
        .and_then(|n| n.test_id().map(str::to_owned))
        .unwrap();
    click_corner(cx, &one);
    until(cx, "the tab closes", |cx| count(cx) == 1);
    assert_eq!(said(cx)["tab-0"].name(), Some("two.txt"));
    done(&root);
}

#[gpui::test]
fn close_tab_closes_the_difference_in_front_and_not_the_file_behind(cx: &mut TestAppContext) {
    let root = project("tabs-diff");
    put(&root, "a.txt", MINE);
    let (bench, cx) = window_of(&root, false, cx);
    open(&bench, cx, &root.join("b.txt"));
    commit_window(&bench, 1, cx);
    for by_key in [true, false] {
        click(cx, "commit-row-a.txt");
        let all = said(cx);
        assert_eq!(all["diff-tab"].role(), Role::Tab);
        assert_eq!(all["diff-tab"].name(), Some("a.txt"));
        assert_eq!(all["diff-tab"].selected(), Some(true));
        assert_eq!(all["tab-0"].selected(), Some(false));
        assert_eq!(all["diff-tab-close"].name(), Some("Close a.txt"));
        if by_key {
            keys(cx, "cmd-w");
        } else {
            click_corner(cx, "diff-tab-close");
        }
        let all = said(cx);
        assert!(!all.contains_key("diff-tab"), "by key: {by_key}");
        assert_eq!(all["tab-0"].name(), Some("b.txt"), "by key: {by_key}");
        assert_eq!(all["tab-0"].selected(), Some(true));
    }
    // The next one is for the file.
    keys(cx, "cmd-w");
    assert!(drawn(cx, "tab-0").is_none());
    done(&root);
}
