//! `SPEC-0068` v15 behaviours 35 to 37 (AK-24, 25): Checkout Tag or Revision, New Branch from
//! another branch, and Checkout and Rebase look at changes and at text that is not saved as a
//! checkout does, in a local window and in one of a project on another computer.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_vcs::CommitAction;
use ferris_idea_workbench::{BranchesEvent, GitLogEvent};
use gpui::{TestAppContext, VisualTestContext};

use crate::branch_switch::{
    QUESTION, change, choose, click_answer, disk, head, question, untouched,
};
use crate::branch_switch_host::Remote;
use crate::undo_redo::{Bench, done, git, keys, status, text, typed, until, window_of};

const OTHER: &str = "main\n\nend other\n";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Revision,
    From,
    Rebase,
}
const WAYS: [Way; 3] = [Way::Revision, Way::From, Way::Rebase];

/// The project of `branch_switch.rs`; `main` has a commit more, so that a rebase has work to do.
fn project(tag: &str) -> Option<PathBuf> {
    let root = crate::branch_switch::project(&format!("ways-{tag}"))?;
    std::fs::write(root.join("more.txt"), "more\n").unwrap();
    assert!(git(&root, &["add", "."]) && git(&root, &["commit", "-q", "-m", "more"]));
    ferris_idea_core::trust::trust_for_process(&root);
    Some(root)
}

fn id(root: &Path, branch: &str) -> String {
    let id = std::fs::read_to_string(root.join(".git/refs/heads").join(branch));
    id.unwrap_or_default().trim().to_owned()
}

/// Goes `way` to `other` with the keyboard in the branch popup, or from the Git log.
fn go(bench: &Bench, cx: &mut VisualTestContext, root: &Path, way: Way, log: bool) {
    if log {
        if bench.read_with(cx, |b, _| b.git_log().is_none()) {
            bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
        }
        let event = match way {
            Way::Revision => GitLogEvent::Commit {
                commit: id(root, "other"),
                action: CommitAction::Checkout,
                mode: None,
                name: None,
            },
            Way::From => {
                GitLogEvent::Branch(BranchesEvent::CreateFrom("mine".into(), "other".into()))
            }
            Way::Rebase => GitLogEvent::Branch(BranchesEvent::CheckoutAndRebase(
                "other".into(),
                "main".into(),
            )),
        };
        let log = bench.read_with(cx, |b, _| b.git_log()).unwrap();
        log.update(cx, |_, cx| cx.emit(event));
        return cx.run_until_parked();
    }
    bench.update_in(cx, |b, window, cx| b.open_branches(window, cx));
    cx.run_until_parked();
    let popup = bench.read_with(cx, |b, _| b.branches_popup()).unwrap();
    if way == Way::Revision {
        // "Checkout Tag or Revision…", after Update, Commit, Push and New Branch.
        popup.update(cx, |p, cx| p.choose_row(4, cx));
        typed(cx, "other");
    } else {
        popup.update(cx, |p, cx| p.select_branch("other", cx));
        keys(cx, "right");
        let n = popup.read_with(cx, |p, _| {
            let named = |l: &String| match way {
                Way::From => l == "New Branch from 'other'…",
                _ => l == "Checkout and Rebase onto 'main'",
            };
            p.submenu().unwrap().iter().position(named).unwrap()
        });
        (0..n).for_each(|_| keys(cx, "down"));
        if way == Way::From {
            keys(cx, "enter");
            typed(cx, "mine");
        }
    }
    keys(cx, "enter");
}

/// What the program asks about `file`.
fn title(root: &Path, way: Way, log: bool, file: &str) -> String {
    match way {
        Way::Rebase => format!(
            "Not rebased: {file} has changes here, which must be put aside before a rebase of 'other'"
        ),
        Way::Revision if log => {
            QUESTION.replace("'other'", &format!("'{}'", &id(root, "other")[..7]))
        }
        _ => QUESTION.to_owned(),
    }
}

/// Goes `way` and waits for the question about `file`, with Cancel selected.
fn asked(bench: &Bench, cx: &mut VisualTestContext, root: &Path, way: Way, log: bool, file: &str) {
    go(bench, cx, root, way, log);
    until(cx, "the program asks", |cx| question(bench, cx).is_some());
    let expected = (title(root, way, log, file), "Cancel".to_owned());
    assert_eq!(question(bench, cx), Some(expected), "{way:?} {log}");
}

/// HEAD, disk, branches and the text that is not saved stay, whatever leaves the question; then the
/// changes are put aside and come back.
fn a_clash(
    bench: &Bench,
    cx: &mut VisualTestContext,
    root: &Path,
    file: &Path,
    way: Way,
    log: bool,
) {
    let editor = change(bench, cx, file);
    let other = id(root, "other");
    for answer in ["enter", "escape", "click"] {
        asked(bench, cx, root, way, log, "Discount.java");
        match answer {
            "click" => click_answer(cx, if way == Way::Rebase { 1 } else { 2 }),
            key => keys(cx, key),
        }
        assert_eq!(question(bench, cx), None);
        untouched(root, &editor, cx);
        assert_eq!(
            (id(root, "mine"), id(root, "other")),
            ("".into(), other.clone())
        );
    }
    asked(bench, cx, root, way, log, "Discount.java");
    match (log, way) {
        (true, _) => keys(cx, "up enter"),
        (false, Way::Rebase) => click_answer(cx, 0),
        (false, _) => click_answer(cx, 1),
    }
    until(cx, "the changes are back", |cx| {
        status(bench, cx).contains("restored")
    });
    assert!(status(bench, cx).contains("saved first: Discount.java"));
    let both = "new main\n\nend other\n";
    assert_eq!(disk(root), both);
    until(cx, "the editor shows it", |cx| text(&editor, cx) == both);
    arrived(root, way, &other);
}

/// Where `way` leads.
fn arrived(root: &Path, way: Way, other: &str) {
    match way {
        Way::Revision => assert_eq!(head(root), other),
        Way::From => {
            assert_eq!(head(root), "mine");
            assert_eq!(id(root, "mine"), other);
        }
        Way::Rebase => {
            assert_eq!(head(root), "other");
            assert!(git(root, &["merge-base", "--is-ancestor", "main", "other"]));
        }
    }
}

#[gpui::test]
fn every_way_asks_when_unsaved_text_clashes(cx: &mut TestAppContext) {
    for way in WAYS {
        for (in_process, log) in [(false, true), (true, false)] {
            let Some(root) = project(&format!("clash-{way:?}-{log}")) else {
                return;
            };
            let (bench, cx) = window_of(&root, in_process, cx);
            a_clash(&bench, cx, &root, &root.join("Discount.java"), way, log);
            drop(bench);
            done(&root);
        }
    }
}

#[gpui::test]
fn every_way_asks_on_another_computer(cx: &mut TestAppContext) {
    for way in WAYS {
        for log in [false, true] {
            let Some(root) = project(&format!("host-clash-{way:?}-{log}")) else {
                return;
            };
            let (host, cx) = Remote::open(&root, cx);
            let file = host.file("Discount.java", cx);
            a_clash(&host.bench, cx, &root, &file, way, log);
            host.done();
        }
    }
}

/// Text of a file the target has alike comes along and is named; a rebase waits for it.
fn another_file(bench: &Bench, cx: &mut VisualTestContext, root: &Path, file: &Path, way: Way) {
    let editor = change(bench, cx, file);
    let (main, other) = (id(root, "main"), id(root, "other"));
    if way == Way::Rebase {
        asked(bench, cx, root, way, false, "notes.txt");
        keys(cx, "enter");
        assert_eq!((head(root), id(root, "main")), ("main".into(), main));
        assert_eq!(id(root, "other"), other);
    } else {
        go(bench, cx, root, way, false);
        let to = if way == Way::From { "mine" } else { "other" };
        let along = format!("Checked out {to}; unsaved text came along: notes.txt");
        until(cx, "the switch is said", |cx| status(bench, cx) == along);
        assert_eq!(question(bench, cx), None);
        assert_eq!(disk(root), OTHER);
        arrived(root, way, &other);
    }
    assert_eq!(text(&editor, cx), "new notes\n");
    assert!(editor.read_with(cx, |e, _| e.is_modified()));
    let saved = std::fs::read_to_string(root.join("notes.txt")).unwrap();
    assert_eq!(saved, "notes\n", "nothing was saved on the way");
}

#[gpui::test]
fn text_of_another_file_comes_along_or_holds_a_rebase_back(cx: &mut TestAppContext) {
    for way in WAYS {
        let Some(root) = project(&format!("along-{way:?}")) else {
            return;
        };
        let (bench, cx) = window_of(&root, true, cx);
        another_file(&bench, cx, &root, &root.join("notes.txt"), way);
        drop(bench);
        done(&root);
        let Some(root) = project(&format!("host-along-{way:?}")) else {
            return;
        };
        let (host, cx) = Remote::open(&root, cx);
        let file = host.file("notes.txt", cx);
        another_file(&host.bench, cx, &root, &file, way);
        host.done();
    }
}

/// Without any change the rebase runs as before, here and on the host.
#[gpui::test]
fn a_rebase_without_changes_runs(cx: &mut TestAppContext) {
    for elsewhere in [false, true] {
        let Some(root) = project(&format!("plain-{elsewhere}")) else {
            return;
        };
        let other = id(&root, "other");
        let rebase = |bench: &Bench, cx: &mut VisualTestContext| {
            go(bench, cx, &root, Way::Rebase, false);
            until(cx, "it is done", |cx| {
                status(bench, cx) == "Rebase other onto main done"
            });
            arrived(&root, Way::Rebase, &other);
            // And the plain checkout goes on from there.
            choose(bench, cx, "main", false);
            until(cx, "back", |cx| status(bench, cx) == "Checked out main");
        };
        if elsewhere {
            let (host, cx) = Remote::open(&root, cx);
            rebase(&host.bench, cx);
            host.done();
        } else {
            let (bench, cx) = window_of(&root, false, cx);
            rebase(&bench, cx);
            drop(bench);
            done(&root);
        }
    }
}
