//! `SPEC-0086` v15 behaviour 22 (AK-37, AK-38) and `SPEC-0068` v19 behaviour 41 (AK-30): the Git log
//! and the branch popup say what they show, and each button of the log works by keyboard alone and
//! by mouse alone. In a window of the test harness.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_uidriver::{Effect, Role};
use ferris_idea_workbench::{GitLogView, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use crate::undo_redo::{done, git, keys, until, window_of};

type Log = Entity<GitLogView>;
type Said = BTreeMap<String, UiNode>;

/// `main` two commits long and one ahead of `origin/main`, `feature/one` and a tag at its first.
fn repository(tag: &str) -> Option<PathBuf> {
    let root = super::chords_in_text_inputs::workspace(tag)?;
    for args in [
        &["branch", "feature/one"][..],
        &["tag", "v1"],
        &["config", "remote.origin.url", "https://example.invalid/r"],
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
        &["config", "branch.main.remote", "origin"],
        &["config", "branch.main.merge", "refs/heads/main"],
    ] {
        assert!(git(&root, args), "{args:?}");
    }
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    std::fs::write(root.join("new.txt"), "new\n").unwrap();
    assert!(git(&root, &["add", "."]));
    assert!(git(&root, &["commit", "-q", "-m", "second"]));
    ferris_idea_core::trust::trust_for_process(&root);
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    Some(root)
}

fn log<'a>(
    root: &std::path::Path,
    cx: &'a mut TestAppContext,
) -> (Entity<WorkbenchView>, Log, &'a mut VisualTestContext) {
    let (bench, cx) = window_of(root, false, cx);
    bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
    let log = bench.read_with(cx, |b, _| b.git_log()).unwrap();
    let read = log.clone();
    until(cx, "the history", |cx| {
        read.read_with(cx, |l, _| l.subjects().len() == 2 && !l.reading())
    });
    (bench, log, cx)
}

/// What the parts whose test id starts with `of` say.
#[track_caller]
fn said(cx: &mut VisualTestContext, of: &str) -> Said {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut all = BTreeMap::new();
        for node in tree.iter() {
            let id = node.test_id().unwrap_or_default().to_owned();
            if !id.starts_with(of) {
                continue;
            }
            assert_ne!(node.role(), Role::GenericContainer, "no role: {id}");
            let words = node.name().or(node.raw_value()).unwrap_or_default();
            assert!(!words.trim().is_empty(), "no name: {id}");
            assert!(
                all.insert(id.clone(), node.clone()).is_none(),
                "twice: {id}"
            );
        }
        all
    })
}

fn announced(cx: &mut VisualTestContext) -> Option<String> {
    said(cx, "git-");
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        tree.announced().and_then(|n| n.name().map(str::to_owned))
    })
}

fn told(node: &UiNode) -> &str {
    node.node.description().unwrap_or_default()
}

/// The part that says `name`.
#[track_caller]
fn named<'a>(all: &'a Said, of: &str, name: &str) -> &'a UiNode {
    all.iter()
        .find(|(id, n)| id.starts_with(of) && n.name() == Some(name))
        .unwrap_or_else(|| panic!("no {name} among {of}: {:?}", all.keys()))
        .1
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let all = said(cx, "git-log");
    let node = all.get(id).unwrap_or_else(|| panic!("no {id}"));
    let (x, y) = node.visible_bounds.expect("in view").centre();
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
}

fn on(cx: &mut VisualTestContext, id: &str) -> Option<bool> {
    said(cx, "git-log")[id].checked()
}

#[track_caller]
fn button(log: &Log, cx: &mut VisualTestContext) -> Option<&'static str> {
    cx.update(|window, cx| log.read(cx).focused_button(window))
}

#[gpui::test]
fn the_log_says_what_it_shows(cx: &mut TestAppContext) {
    let Some(root) = repository("log-described") else {
        return;
    };
    let (_bench, log, cx) = log(&root, cx);
    let all = said(cx, "git-log");
    let second = named(&all, "git-log-commit-", "second");
    assert_eq!(second.role(), Role::ListItem);
    assert!(told(second).starts_with("main, "), "{}", told(second));
    assert!(told(second).contains(", T, "), "{}", told(second));
    let base = told(named(&all, "git-log-commit-", "base"));
    assert!(
        base.contains("feature/one") && base.contains("v1"),
        "{base}"
    );
    // The branches, with what the arrows beside them mean in words.
    let main = named(&all, "git-log-branch-", "main");
    assert_eq!(main.role(), Role::TreeItem);
    assert!(told(main).contains("current"), "{}", told(main));
    assert!(told(main).ends_with("1 ahead"), "{}", told(main));
    for id in ["git-log-text", "git-log-branches-field"] {
        assert_eq!(all[id].role(), Role::TextInput, "{id}");
    }
    assert_eq!(all["git-log-regex"].checked(), Some(false));
    assert_eq!(all["git-log-filter-user"].expanded(), Some(false));
    let effects = |id: &str| all[id].effects.clone();
    assert_eq!(
        effects("git-log-branch-checkout"),
        Some(vec![Effect::VcsWrite])
    );
    assert_eq!(
        effects("git-log-branch-fetch"),
        Some(vec![Effect::VcsWrite, Effect::Remote])
    );
    assert_eq!(
        effects("git-log-branch-favorite"),
        Some(vec![Effect::Write])
    );

    // The commit under the arrow keys, then its files.
    keys(cx, "down");
    assert_eq!(announced(cx).as_deref(), Some("second"));
    let files = log.clone();
    until(cx, "the files", |cx| {
        files.read_with(cx, |l, _| l.details().is_some())
    });
    let all = said(cx, "git-log");
    assert_eq!(told(named(&all, "git-log-file-", "a.txt")), "modified");
    assert_eq!(told(named(&all, "git-log-file-", "new.txt")), "added");
    assert_eq!(all["git-log-message"].name(), Some("second"));
    keys(cx, "tab");
    assert_eq!(announced(cx).as_deref(), Some("a.txt"));

    // The keys of the lists stay undeclared: a program's Enter or Alt+Enter is refused.
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut at = tree.key_receiver();
        assert!(at.is_some());
        while let Some(node) = at {
            assert_eq!(node.effects, None, "{:?}", node.test_id());
            at = node.parent.and_then(|p| tree.get(p));
        }
    });

    // The menu of the commit: the entry under the keys, and why one cannot be chosen.
    keys(cx, "shift-tab shift-f10 down");
    let all = said(cx, "git-log-commit-");
    assert_eq!(all["git-log-commit-menu"].role(), Role::Menu);
    let first = all["git-log-commit-item-0"].name().map(str::to_owned);
    assert_eq!(announced(cx), first);
    let entries: Vec<&UiNode> = all
        .iter()
        .filter(|(id, _)| id.starts_with("git-log-commit-item-"))
        .map(|(_, n)| n)
        .collect();
    assert!(entries.iter().all(|n| n.effects.is_none()));
    let off: Vec<_> = entries.iter().filter(|n| !n.enabled()).collect();
    assert!(!off.is_empty() && off.iter().all(|n| !told(n).is_empty()));
    keys(cx, "escape");
    assert!(!said(cx, "git-log").contains_key("git-log-commit-menu"));

    // The sentence instead of the commits.
    cx.simulate_input("zzz");
    let all = said(cx, "git-log");
    assert_eq!(all["git-log-text"].raw_value(), Some("zzz"));
    assert_eq!(all["git-log-none"].live(), Some("polite"));
    done(&root);
}

#[gpui::test]
fn each_button_of_the_log_by_keyboard(cx: &mut TestAppContext) {
    let Some(root) = repository("log-keys") else {
        return;
    };
    let (_bench, log, cx) = log(&root, cx);
    // Round once: no commit is selected, so there are no files.
    keys(cx, "tab tab");
    assert_eq!(button(&log, cx), Some("git-log-regex"));
    keys(cx, "tab shift-tab");
    assert_eq!(button(&log, cx), Some("git-log-regex"));
    keys(cx, "space");
    assert_eq!(on(cx, "git-log-regex"), Some(true));
    keys(cx, "space right enter");
    assert_eq!(on(cx, "git-log-regex"), Some(false));
    assert_eq!(on(cx, "git-log-case"), Some(true));
    keys(cx, "enter");

    // A filter: its list by key, the focus comes back, the cross removes it.
    keys(cx, "right right enter");
    assert_eq!(said(cx, "git-log-filter-menu").len(), 1);
    assert_eq!(announced(cx).as_deref(), Some("All"));
    keys(cx, "escape");
    assert!(said(cx, "git-log-filter-menu").is_empty());
    assert_eq!(button(&log, cx), Some("git-log-filter-user"));
    keys(cx, "enter down enter");
    assert_eq!(button(&log, cx), Some("git-log-filter-user"));
    let user = |cx: &mut VisualTestContext| {
        said(cx, "git-log")["git-log-filter-user"]
            .name()
            .map(str::to_owned)
    };
    assert_eq!(user(cx).as_deref(), Some("User: T"));
    keys(cx, "right");
    assert_eq!(button(&log, cx), Some("git-log-filter-user-remove"));
    keys(cx, "enter");
    assert_eq!(button(&log, cx), Some("git-log-filter-user"));
    assert_eq!(user(cx).as_deref(), Some("User"));
    keys(cx, "right enter down enter");
    keys(cx, "right right right");
    assert_eq!(button(&log, cx), Some("git-log-clear-filters"));
    keys(cx, "enter");
    assert_eq!(button(&log, cx), Some("git-log-filter-paths"));
    assert!(!log.read_with(cx, |l, _| l.log_filter().active()));

    // The action bar.
    keys(cx, "right enter");
    assert_eq!(button(&log, cx), None, "the name has the keys");
    cx.simulate_input("topic");
    let name = log.read_with(cx, |l, _| l.new_branch_field().map(str::to_owned));
    assert_eq!(name.as_deref(), Some("topic"));
    keys(cx, "escape tab left");
    assert_eq!(button(&log, cx), Some("git-log-branch-only-favorites"));
    keys(cx, "space");
    assert_eq!(on(cx, "git-log-branch-only-favorites"), Some(true));
    keys(cx, "space left left space");
    assert_eq!(button(&log, cx), Some("git-log-branch-collapse"));
    let folders = |cx: &mut VisualTestContext, open: bool| {
        let all = said(cx, "git-log-branch-");
        let mut of = all.values().filter_map(|n| n.expanded()).peekable();
        assert!(of.peek().is_some());
        assert!(of.all(|o| o == open));
    };
    folders(cx, false);
    keys(cx, "left space");
    folders(cx, true);

    // With a commit selected, no key of a button acts on it.
    keys(cx, "escape down");
    let files = log.clone();
    until(cx, "the files", |cx| {
        files.read_with(cx, |l, _| {
            l.details().is_some_and(|d| !d.changes.is_empty())
        })
    });
    keys(cx, "tab tab tab");
    assert_eq!(button(&log, cx), Some("git-log-regex"));
    let head = std::fs::read_to_string(root.join(".git/refs/heads/main")).unwrap();
    keys(cx, "alt-enter shift-f10");
    assert!(!said(cx, "git-log").contains_key("git-log-commit-menu"));
    assert_eq!(
        std::fs::read_to_string(root.join(".git/refs/heads/main")).unwrap(),
        head
    );
    assert_eq!(button(&log, cx), Some("git-log-regex"));
    done(&root);
}

#[gpui::test]
fn each_button_of_the_log_by_mouse(cx: &mut TestAppContext) {
    let Some(root) = repository("log-mouse") else {
        return;
    };
    let (_bench, log, cx) = log(&root, cx);
    for id in [
        "git-log-regex",
        "git-log-case",
        "git-log-branch-only-favorites",
    ] {
        for wanted in [true, false] {
            click(cx, id);
            assert_eq!(on(cx, id), Some(wanted), "{id}");
            assert_eq!(button(&log, cx), None, "the lists keep the keys");
        }
    }
    for filter in ["user", "date"] {
        click(cx, &format!("git-log-filter-{filter}"));
        click(cx, "git-log-filter-item-1");
        assert_eq!(button(&log, cx), None, "opened with the mouse");
        assert!(log.read_with(cx, |l, _| l.log_filter().active()));
        click(cx, &format!("git-log-filter-{filter}-remove"));
        assert!(!log.read_with(cx, |l, _| l.log_filter().active()));
        assert!(said(cx, "git-log-filter-menu").is_empty(), "{filter}");
    }
    click(cx, "git-log-regex");
    click(cx, "git-log-filter-user");
    click(cx, "git-log-filter-item-1");
    click(cx, "git-log-clear-filters");
    assert!(!log.read_with(cx, |l, _| l.log_filter().active()));
    click(cx, "git-log-branch-new");
    assert_eq!(
        log.read_with(cx, |l, _| l.new_branch_field().map(str::to_owned)),
        Some(String::new())
    );
    done(&root);
}

#[gpui::test]
fn the_branch_popup_says_what_it_shows(cx: &mut TestAppContext) {
    let Some(root) = repository("popup-described") else {
        return;
    };
    let (bench, cx) = window_of(&root, false, cx);
    bench.update_in(cx, |b, window, cx| b.open_branches(window, cx));
    cx.run_until_parked();
    let all = said(cx, "branches-");
    let headings = all.values().filter(|n| n.role() == Role::Heading).count();
    assert!(headings >= 2, "{headings}");
    let main = all
        .values()
        .find(|n| n.name() == Some("main") && told(n).contains("1 ahead, origin/main"))
        .expect("main says its upstream");
    assert!(told(main).starts_with("current, "), "{}", told(main));
    assert_eq!(all["branches-field"].role(), Role::TextInput);
    for (id, node) in &all {
        if id.starts_with("branches-row-") {
            assert_eq!(node.effects, None, "{id}");
        }
        if id.starts_with("branches-star-") {
            assert_eq!(node.effects, Some(vec![Effect::Write]), "{id}");
        }
    }

    // The focus stays in the field; the chosen row is told.
    let chosen = |cx: &mut VisualTestContext| {
        said(cx, "branches-chosen")
            .get("branches-chosen")
            .and_then(|n| n.raw_value().map(str::to_owned))
    };
    cx.simulate_input("one");
    assert_eq!(
        said(cx, "branches-field")["branches-field"].raw_value(),
        Some("one")
    );
    assert!(chosen(cx).unwrap().starts_with("feature/one, "));
    keys(cx, "backspace backspace backspace");
    let before = chosen(cx).unwrap();
    keys(cx, "down");
    assert_ne!(chosen(cx).unwrap(), before);
    // The submenu of a branch: its entry is announced instead.
    for _ in 0..40 {
        if chosen(cx).is_some_and(|c| c.contains("origin/main")) {
            break;
        }
        keys(cx, "down");
    }
    keys(cx, "right");
    let menu = said(cx, "branches-submenu");
    assert_eq!(menu["branches-submenu"].role(), Role::Menu);
    assert_eq!(menu["branches-submenu-0"].effects, None);
    assert_eq!(announced(cx).as_deref(), menu["branches-submenu-0"].name());
    assert_eq!(chosen(cx), None);
    keys(cx, "left");
    assert!(said(cx, "branches-submenu").is_empty());
    assert!(chosen(cx).is_some());
    done(&root);
}
