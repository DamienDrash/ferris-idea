//! `SPEC-0063` v18 (AK-23, AK-24): what the Commit window shows has a role and a name, and its toolbar
//! works by keyboard. In a window of the test harness.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;

use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_uidriver::{AxAction, Role};
use ferris_idea_workbench::semantics;
use gpui::{TestAppContext, VisualTestContext};

use crate::commit_list::press;
use crate::rollback_ways::{BASE, MINE, asked, click, commit_window, disk, drawn, project, put};
use crate::undo_redo::{done, git, keys, window_of};

/// The parts of the Commit window that have an id of their own.
const PARTS: [&str; 5] = ["commit-", "fold-", "check-", "node-", "changelist"];

/// What the window says of its parts, by test id.
#[track_caller]
fn said(cx: &mut VisualTestContext) -> BTreeMap<String, UiNode> {
    drawn(cx, "commit-message");
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut all = BTreeMap::new();
        for node in tree.iter() {
            let id = node.test_id().unwrap_or_default().to_owned();
            if !PARTS.iter().any(|p| id.starts_with(p)) {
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

#[gpui::test]
fn what_the_commit_window_shows_has_a_role_and_a_name(cx: &mut TestAppContext) {
    let root = project("described");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    put(&root, "sub/d.txt", BASE);
    assert!(git(&root, &["add", "."]) && git(&root, &["commit", "-q", "-m", "sub"]));
    put(&root, "a.txt", MINE);
    put(&root, "sub/d.txt", MINE);
    put(&root, "new.txt", MINE);
    let (bench, cx) = window_of(&root, false, cx);
    let commit = commit_window(&bench, 2, cx);
    commit.update(cx, |c, cx| {
        c.toggle_group_by(true, cx);
        c.check_only(&["a.txt"], cx);
    });
    click(cx, "commit-tool-options");
    click(cx, "commit-tool-group");
    click(cx, "commit-tool-changelists");
    let all = said(cx);
    let role = |id: &str| all.get(id).unwrap_or_else(|| panic!("no {id}")).role();
    for tool in [
        "refresh",
        "rollback",
        "diff",
        "group",
        "expand",
        "collapse",
        "changelists",
        "options",
    ] {
        assert_eq!(role(&format!("commit-tool-{tool}")), Role::Button);
    }
    for id in ["group", "changelists", "options"] {
        assert_eq!(all[&format!("commit-tool-{id}")].expanded(), Some(true));
    }
    assert_eq!(all["commit-header-options"].name(), Some("Options"));
    assert_eq!(all["commit-header-hide"].name(), Some("Hide"));
    assert_eq!(role("commit-message"), Role::MultilineTextInput);
    assert_eq!(role("commit-author"), Role::TextInput);
    assert_eq!(role("commit-changelists-menu-item-4"), Role::Button);
    assert_eq!(all["commit-group-directory"].checked(), Some(true));
    assert_eq!(all["commit-amend"].checked(), Some(false));
    assert_eq!(all["commit-row-a.txt"].name(), Some("a.txt"));
    assert_eq!(all["check-a.txt"].checked(), Some(true));
    assert_eq!(all["check-sub/d.txt"].checked(), Some(false));

    let list = all
        .values()
        .find(|n| {
            n.test_id()
                .is_some_and(|i| i.starts_with("changelist-check-"))
        })
        .expect("the box of the changelist");
    assert_eq!(list.checked(), Some(false));
    assert_eq!(list.node.description(), Some("1 of 2 files ticked"));
    let folder = all
        .values()
        .find(|n| n.name() == Some("sub") && n.role() == Role::ListItem)
        .expect("the folder");
    assert_eq!(folder.expanded(), Some(true));
    assert_eq!(folder.node.description(), Some("1 file"));
    done(&root);
}

#[gpui::test]
fn the_toolbar_by_keyboard(cx: &mut TestAppContext) {
    let root = project("toolbar");
    put(&root, "a.txt", MINE);
    let (bench, cx) = window_of(&root, false, cx);
    let commit = commit_window(&bench, 1, cx);
    // Back past Amend and the list.
    keys(cx, "shift-tab shift-tab shift-tab right");
    press(cx);
    assert!(asked(cx).is_some(), "Rollback asks");
    press(cx);
    assert_eq!(
        (asked(cx), disk(&root)),
        (None, [MINE, BASE, BASE].map(String::from))
    );

    // From the list back to the button last used, then on to Group By.
    keys(cx, "shift-tab right right");
    press(cx);
    assert!(
        drawn(cx, "commit-group-directory").is_some(),
        "the menu is open"
    );
    press(cx);
    let by = commit.read_with(cx, |c, _| c.group_by());
    assert!(by.directory && !by.module);
    keys(cx, "tab");
    press(cx);
    assert!(commit.read_with(cx, |c, _| c.group_by()).module);
    keys(cx, "escape");
    assert!(
        drawn(cx, "commit-group-directory").is_none(),
        "the menu is closed"
    );
    press(cx);
    assert!(
        drawn(cx, "commit-group-directory").is_some(),
        "the button had the keyboard"
    );
    done(&root);
}
