//! `SPEC-0067` v17 behaviour 26 (AK-17): what Search Everywhere shows has a role and a name for screen
//! readers and the driver. In a window of the test harness.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;

use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_uidriver::{AxAction, Reserved, Role};
use ferris_idea_workbench::semantics::{self, Consumer};
use ferris_idea_workbench::{EverywhereView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::db_refactor_retest::{until, window};

pub(crate) type Nodes = BTreeMap<String, UiNode>;

pub(crate) fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// What the popup says, by test id. Everything that can be pressed or read has a role and a name, and
/// what can be pressed declares what that does.
#[track_caller]
pub(crate) fn said(cx: &mut VisualTestContext) -> Nodes {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let popup = tree
            .iter()
            .find(|n| n.test_id() == Some("everywhere-popup"));
        let popup = popup.expect("the popup is described").id;
        let mut all = Nodes::new();
        let mut open = vec![popup];
        while let Some(id) = open.pop() {
            let node = tree.get(id).unwrap();
            open.extend(node.children.iter().copied());
            // A tooltip's mark drawn after the description of its control takes its place.
            let id = node.test_id().unwrap_or_default().to_owned();
            assert_ne!(node.role(), Role::GenericContainer, "no role: {id}");
            // The sentence of a spoken label is its value (SPEC-0319 behaviour 45c).
            let spoken = node.live().and(node.raw_value());
            let name = node.name().or(spoken).unwrap_or_default();
            assert!(!name.trim().is_empty(), "no name: {id} {:?}", node.role());
            if node.node.supports_action(AxAction::Click) {
                assert!(node.effects.is_some(), "no effects: {id}");
            }
            assert!(
                all.insert(id.clone(), node.clone()).is_none(),
                "twice: {id}"
            );
        }
        all
    })
}

pub(crate) fn act(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    draw(cx);
}

pub(crate) fn ask(popup: &Entity<EverywhereView>, cx: &mut VisualTestContext, query: &str) {
    popup.update(cx, |v, cx| v.set_query(query, cx));
}

/// The row called `name`, once it is there.
#[track_caller]
pub(crate) fn row(cx: &mut VisualTestContext, name: &str) -> UiNode {
    let mut found = None;
    until(cx, name, |cx| {
        let rows = said(cx).into_values();
        found = rows
            .filter(|n| n.role() == Role::ListItem)
            .find(|n| n.name() == Some(name));
        found.is_some()
    });
    found.unwrap()
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let (x, y) = said(cx)[id].visible_bounds.unwrap().centre();
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
}

#[gpui::test]
fn what_search_everywhere_shows_has_a_role_and_a_name(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("ferris-described-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("notes")).unwrap();
    let root = root.canonicalize().unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    std::fs::write(root.join("notes/quokka.txt"), "one\n  a line with wombat\n").unwrap();
    std::fs::write(root.join("zoo.py"), "class Quokka:\n    pass\n").unwrap();
    semantics::set_consumer(Consumer::SelfTest, true);
    let (bench, cx) = window(&root, cx);

    act(&bench, cx, "SearchEverywhere");
    let popup = bench.read_with(cx, |b, _| b.everywhere()).unwrap();
    let all = said(cx);
    let field = &all["ew-query"];
    assert_eq!(
        (field.role(), field.raw_value()),
        (Role::TextInput, Some(""))
    );
    assert!(field.node.description().unwrap().starts_with("Name, "));
    let tabs: Vec<_> = all.values().filter(|n| n.role() == Role::Tab).collect();
    assert_eq!(tabs.len(), 7);
    let chosen: Vec<_> = tabs.iter().filter(|n| n.selected() == Some(true)).collect();
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0].name(), Some("All"));
    assert_eq!(all["ew-scope"].checked(), Some(false));

    // A file, a class, a heading and the line under the list.
    ask(&popup, cx, "quokka");
    let file = row(cx, "quokka.txt");
    assert_eq!(file.node.description(), Some("in notes"));
    assert_eq!(file.reserved, None, "a file only opens");
    let class = row(cx, "Quokka");
    assert_eq!(class.node.description(), Some("of zoo, zoo.py, line 1"));
    let all = said(cx);
    assert_eq!(all["ew-query"].raw_value(), Some("quokka"));
    let list = all["ew-results"].id;
    let rows = all.values().filter(|n| n.role() == Role::ListItem);
    assert!(rows.clone().count() > 1);
    for row in rows {
        assert_eq!(row.parent, Some(list), "inside the list: {row:?}");
    }
    let heading = all.values().any(|n| n.role() == Role::Heading);
    assert!(heading && all.contains_key("ew-results") && all.contains_key("ew-footer"));
    // The arrow keys move the choice, and the tree says so.
    let chosen = |cx: &mut VisualTestContext| {
        let rows = said(cx)
            .into_values()
            .filter(|n| n.selected() == Some(true));
        let rows: Vec<_> = rows.filter(|n| n.role() == Role::ListItem).collect();
        assert_eq!(rows.len(), 1);
        rows[0].test_id().unwrap().to_owned()
    };
    let before = chosen(cx);
    cx.simulate_keystrokes("down");
    assert_ne!(chosen(cx), before);

    // Its controls by mouse, each with its state.
    click(cx, "ew-scope");
    assert_eq!(said(cx)["ew-scope"].checked(), Some(true));
    click(cx, "ew-scope");
    click(cx, "ew-filter");
    assert_eq!(said(cx)["ew-group-Files"].checked(), Some(true));
    click(cx, "ew-group-Files");
    assert_eq!(said(cx)["ew-group-Files"].checked(), Some(false));
    click(cx, "ew-group-Files");
    click(cx, "ew-filter");
    assert!(!said(cx).contains_key("ew-group-Files"));

    // A line of text, with the switches of that tab and the preview.
    click(cx, "ew-tab-Text");
    ask(&popup, cx, "wombat");
    let line = row(cx, "a line with wombat");
    assert_eq!(line.node.description(), Some("quokka.txt, line 2"));
    for id in ["ew-case", "ew-words", "ew-regex"] {
        assert_eq!(said(cx)[id].checked(), Some(false), "{id}");
        click(cx, id);
        assert_eq!(said(cx)[id].checked(), Some(true), "{id}");
        click(cx, id);
    }
    popup.update(cx, |v, cx| v.set_preview(true, cx));
    assert!(said(cx).contains_key("ew-preview-pane"));

    // An action: a click runs it, so the click is the person's.
    click(cx, "ew-tab-Actions");
    ask(&popup, cx, "Save All");
    let action = row(cx, "Save All");
    assert_eq!(action.reserved, Some(Reserved::Decision));
    ask(&popup, cx, "/a");
    until(cx, "the commands", |cx| {
        said(cx).contains_key("ew-command-hint")
    });
    let _ = std::fs::remove_dir_all(&root);
}
