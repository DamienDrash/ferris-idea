//! `SPEC-0066` v9 behaviour 21 (AK-11): Find in Files says what it shows, and each of its buttons
//! works by keyboard alone and by mouse alone. In a window of the test harness.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_uidriver::{AxAction, Effect, Role};
use ferris_idea_workbench::{FindInFilesView, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{done, keys, until, window_of, workspace};

type Find = Entity<FindInFilesView>;

fn open<'a>(
    tag: &str,
    files: &[(&str, &str)],
    action: &str,
    cx: &'a mut TestAppContext,
) -> (
    PathBuf,
    Entity<WorkbenchView>,
    Find,
    &'a mut VisualTestContext,
) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = workspace(tag, files);
    let (bench, cx) = window_of(&root, false, cx);
    bench.update_in(cx, |b, window, cx| b.menu_action(action, window, cx));
    cx.run_until_parked();
    let view = bench.read_with(cx, |b, _| b.find_in_files()).unwrap();
    (root, bench, view, cx)
}

/// What the panel says of its parts, by test id.
#[track_caller]
fn said(cx: &mut VisualTestContext) -> BTreeMap<String, UiNode> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut all = BTreeMap::new();
        for node in tree.iter() {
            let id = node.test_id().unwrap_or_default().to_owned();
            if !id.starts_with("fif-") {
                continue;
            }
            assert_ne!(node.role(), Role::GenericContainer, "no role: {id}");
            let words = node.name().or(node.raw_value()).unwrap_or_default();
            assert!(!words.trim().is_empty(), "no name: {id}");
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

fn click(cx: &mut VisualTestContext, id: &str) {
    let all = said(cx);
    let node = all.get(id).unwrap_or_else(|| panic!("no {id}"));
    let (x, y) = node.visible_bounds.expect("in view").centre();
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
}

#[track_caller]
fn button(view: &Find, cx: &mut VisualTestContext) -> Option<&'static str> {
    cx.update(|window, cx| view.read(cx).focused_button(window))
}

fn on(cx: &mut VisualTestContext, id: &str) -> Option<bool> {
    let all = said(cx);
    all[id].checked().or(all[id].selected())
}

const FILES: [(&str, &str); 3] = [
    ("a.rs", "// total here\nlet total = 1;\n"),
    ("sub/b.txt", "  a total of two\n"),
    ("sub/my-secrets.txt", "total hunter2\n"),
];

fn matches(view: &Find, cx: &mut VisualTestContext, wanted: &str) {
    let view = view.clone();
    until(cx, wanted, |cx| {
        view.read_with(cx, |v, _| v.summary()).starts_with(wanted)
    });
}

#[gpui::test]
fn find_in_files_says_what_it_shows(cx: &mut TestAppContext) {
    let (root, _bench, view, cx) = open("find-described", &FILES, "ReplaceInPath", cx);
    cx.simulate_input("total");
    matches(&view, cx, "4 matches in 3 files");
    let all = said(cx);
    let role = |id: &str| all.get(id).unwrap_or_else(|| panic!("no {id}")).role();
    for id in ["fif-query", "fif-replacement", "fif-mask"] {
        assert_eq!(role(id), Role::TextInput, "{id}");
    }
    assert_eq!(all["fif-query"].raw_value(), Some("total"));
    for id in ["filter", "close", "newline", "replace", "replace-all"] {
        assert_eq!(role(&format!("fif-{id}")), Role::Button, "{id}");
    }
    for id in ["preview", "pin", "case", "words", "regex"] {
        assert!(all[&format!("fif-{id}")].checked().is_some(), "{id}");
    }
    assert_eq!(all["fif-scope-project"].selected(), Some(true));
    for (id, node) in &all {
        let writes = node
            .effects
            .as_ref()
            .is_some_and(|e| e.contains(&Effect::Write));
        assert_eq!(
            writes,
            id.starts_with("fif-replace") && role(id) == Role::Button,
            "{id}"
        );
    }
    assert_eq!(all["fif-summary"].live(), Some("polite"));
    let file = &all["fif-file-sub/b.txt"];
    assert_eq!(
        (file.name(), file.node.description()),
        (Some("b.txt"), Some("sub, 1 match"))
    );
    // Without the replacement there is room for every row.
    view.update(cx, |v, cx| v.set_replacing(false, cx));
    let all = said(cx);
    let hits: Vec<&UiNode> = all
        .iter()
        .filter(|(id, _)| id.starts_with("fif-hit-"))
        .map(|(_, n)| n)
        .collect();
    assert_eq!(hits.len(), 4);
    let second = hits.iter().find(|n| n.name() == Some("let total = 1;"));
    let second = second.expect("the match says its line");
    assert_eq!(second.node.description(), Some("a.rs, line 2"));
    // Of a file that may hold credentials no text is said.
    for node in all.values() {
        let words = [node.name(), node.raw_value(), node.node.description()];
        assert!(
            words.iter().flatten().all(|w| !w.contains("hunter2")),
            "{node:?}"
        );
    }
    assert!(
        all.keys()
            .any(|id| id.starts_with("fif-hit-sub/my-secrets.txt"))
    );
    // The focus stays in the field; the chosen match is told.
    keys(cx, "down");
    let first = said(cx)["fif-chosen"].raw_value().unwrap().to_owned();
    keys(cx, "down");
    let second = said(cx)["fif-chosen"].raw_value().unwrap().to_owned();
    assert_ne!(first, second);
    assert_eq!(
        said(cx)
            .values()
            .filter(|n| n.selected() == Some(true))
            .count(),
        2
    );
    done(&root);
}

#[gpui::test]
fn each_button_by_keyboard(cx: &mut TestAppContext) {
    let (root, _bench, view, cx) = open("find-keys", &FILES, "FindInPath", cx);
    cx.simulate_input("total");
    matches(&view, cx, "4 matches in 3 files");
    keys(cx, "tab tab");
    assert_eq!(button(&view, cx), Some("fif-close"));
    // Pin, preview, the filter: Escape closes its menu alone.
    keys(cx, "left space");
    assert_eq!(
        (button(&view, cx), on(cx, "fif-pin")),
        (Some("fif-pin"), Some(true))
    );
    keys(cx, "enter left space");
    assert_eq!(
        (on(cx, "fif-pin"), on(cx, "fif-preview")),
        (Some(false), Some(false))
    );
    keys(cx, "left enter");
    assert_eq!(said(cx)["fif-context-menu"].role(), Role::Menu);
    keys(cx, "escape");
    assert!(!said(cx).contains_key("fif-context-menu"));
    keys(cx, "enter down");
    let told = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        tree.announced().and_then(|n| n.name().map(str::to_owned))
    });
    assert_eq!(told.as_deref(), Some("In Comments"));
    keys(cx, "enter");
    matches(&view, cx, "1 match in 1 file");
    assert_eq!(
        said(cx)["fif-filter"].node.description(),
        Some("In Comments")
    );
    keys(cx, "enter up enter");
    matches(&view, cx, "4 matches in 3 files");

    // The options and the scopes, one after the other; the first follows the last.
    keys(cx, "right right right right");
    assert_eq!(button(&view, cx), Some("fif-newline"));
    for id in ["fif-case", "fif-words", "fif-regex"] {
        keys(cx, "right space");
        assert_eq!((button(&view, cx), on(cx, id)), (Some(id), Some(true)));
        keys(cx, "space");
        assert_eq!(on(cx, id), Some(false));
    }
    keys(cx, "right right enter");
    assert_eq!(on(cx, "fif-scope-directory"), Some(true));
    // The folder's field comes before Close.
    keys(cx, "shift-tab");
    cx.simulate_input("sub");
    matches(&view, cx, "2 matches in 2 files");
    keys(cx, "tab");
    assert_eq!(button(&view, cx), Some("fif-close"));
    keys(cx, "left left left left");
    assert_eq!(button(&view, cx), Some("fif-include-non-project"));
    keys(cx, "space");
    assert_eq!(on(cx, "fif-include-non-project"), Some(true));
    keys(cx, "left space");
    assert_eq!(on(cx, "fif-scope-open-files"), Some(true));
    // Tab leaves the buttons, Escape the panel.
    keys(cx, "tab");
    assert_eq!(button(&view, cx), None);
    assert_eq!(view.read_with(cx, |v, cx| v.query_text(cx)), "total");
    keys(cx, "escape");
    assert!(said(cx).is_empty());
    done(&root);
}

#[gpui::test]
fn each_button_by_mouse(cx: &mut TestAppContext) {
    let (root, _bench, view, cx) = open("find-mouse", &FILES, "FindInPath", cx);
    view.update(cx, |v, cx| v.set_query("total", cx));
    matches(&view, cx, "4 matches in 3 files");
    for id in [
        "pin",
        "preview",
        "case",
        "words",
        "regex",
        "include-non-project",
    ] {
        let id = format!("fif-{id}");
        let before = on(cx, &id);
        click(cx, &id);
        assert_eq!(on(cx, &id), before.map(|on| !on), "{id}");
        click(cx, &id);
        assert_eq!(on(cx, &id), before, "{id}");
        assert_eq!(button(&view, cx), None, "the click leaves the focus");
    }
    click(cx, "fif-filter");
    click(cx, "fif-filter");
    assert!(
        !said(cx).contains_key("fif-context-menu"),
        "the button closes it"
    );
    click(cx, "fif-filter");
    click(cx, "fif-context-in-comments");
    matches(&view, cx, "1 match in 1 file");
    click(cx, "fif-scope-open-files");
    assert_eq!(on(cx, "fif-scope-open-files"), Some(true));
    click(cx, "fif-newline");
    assert!(view.read_with(cx, |v, cx| v.query_text(cx)).contains('\n'));
    click(cx, "fif-close");
    assert!(said(cx).is_empty());
    done(&root);
}
