//! `SPEC-0068` v16 behaviour 38 (AK-26), `SPEC-0231` v7 behaviour 1 (AK-12) and `SPEC-0318` v17
//! behaviour 53 (AK-32): merge, rebase, cherry-pick, revert and reset of the branch here look at text
//! that is not saved first. Before, the next save wrote the old text over their result. Update Project:
//! `SPEC-0144` v7 behaviour 11 (AK-12).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_core::UpdateMethod;
use ferris_idea_vcs::{CommitAction, ResetMode};
use ferris_idea_workbench::{BranchesEvent, GitLogEvent};
use gpui::{TestAppContext, VisualTestContext};

use crate::branch_switch::{change, click_answer, disk, head, question};
use crate::branch_switch_host::Remote;
use crate::undo_redo::{Bench, done, git, keys, status, text, typed, until, window_of};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Reset(ResetMode),
    Drop,
    Pull,
    PullRebase,
    PullReset,
}
use Act::*;

/// The actions that write files.
const WRITE: [Act; 10] = [
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Reset(ResetMode::Hard),
    Reset(ResetMode::Keep),
    Drop,
    Pull,
    PullRebase,
    PullReset,
];

impl Act {
    /// `Discount.java` before it, and after it with "new " typed at the start.
    fn texts(self) -> (&'static str, &'static str) {
        match self {
            Revert | Drop => ("main\n\nend second\n", "new main\n\nend\n"),
            _ => ("main\n\nend\n", "new main\n\nend other\n"),
        }
    }

    /// What the program asks about `file`, and the words of the other answer.
    fn asks(self, file: &str) -> (String, &'static str) {
        let (not, word) = match self {
            Rebase | PullRebase => {
                let title = format!(
                    "Not rebased: {file} has changes here, which must be put aside before a rebase of 'main'"
                );
                return (title, "Put my changes aside, rebase, bring them back");
            }
            Merge | Pull => ("merged", "Put my changes aside, merge, bring them back"),
            CherryPick => (
                "cherry-picked",
                "Put my changes aside, cherry-pick, bring them back",
            ),
            Revert => ("reverted", "Put my changes aside, revert, bring them back"),
            Reset(_) | PullReset => ("reset", "Put my changes aside, reset, bring them back"),
            Drop => (
                "dropped",
                "Put my changes aside, drop the commit, bring them back",
            ),
        };
        let title = format!("Not {not}: {file} has changes here, which must be put aside first");
        (title, word)
    }
}

/// The project of `branch_switch.rs`; `main` has a commit more, for a revert one of `Discount.java`.
fn project(tag: &str, act: Act) -> Option<PathBuf> {
    let root = crate::branch_switch::project(&format!("acts-{tag}"))?;
    let (file, text) = match act {
        Revert | Drop => ("Discount.java", act.texts().0),
        _ => ("more.txt", "more\n"),
    };
    std::fs::write(root.join(file), text).unwrap();
    assert!(git(&root, &["add", "."]) && git(&root, &["commit", "-q", "-m", "more"]));
    if matches!(act, Pull | PullRebase | PullReset) {
        // The remote's `main` is this `other`; nothing of it is fetched yet.
        let bare = root.join(".git/remote.git");
        let there = bare.to_str().unwrap();
        for args in [
            &["init", "-q", "--bare", there][..],
            &["push", "-q", there, "other:main"],
            &["remote", "add", "origin", there],
            &["config", "branch.main.remote", "origin"],
            &["config", "branch.main.merge", "refs/heads/main"],
            &["update-ref", "refs/remotes/origin/main", "main~1"],
        ] {
            assert!(git(&root, args), "git {args:?}");
        }
    }
    ferris_idea_core::trust::trust_for_process(&root);
    Some(root)
}

fn id(root: &Path, branch: &str) -> String {
    let id = std::fs::read_to_string(root.join(".git/refs/heads").join(branch));
    id.unwrap_or_default().trim().to_owned()
}

/// Starts `act`, with keys in the branch popup or from the Git log; the commit menu is the log's.
fn start(bench: &Bench, cx: &mut VisualTestContext, root: &Path, act: Act, log: bool) {
    if !log && matches!(act, Merge | Rebase) {
        bench.update_in(cx, |b, window, cx| b.open_branches(window, cx));
        cx.run_until_parked();
        typed(cx, "other");
        return keys(
            cx,
            if act == Merge {
                "cmd-enter"
            } else {
                "alt-enter"
            },
        );
    }
    if matches!(act, Pull | PullRebase | PullReset) {
        bench.update_in(cx, |b, window, cx| match act {
            Pull => b.update_project(UpdateMethod::Merge, window, cx),
            PullRebase => b.update_project(UpdateMethod::Rebase, window, cx),
            _ => b.reset_to_upstream(window, cx),
        });
        return cx.run_until_parked();
    }
    let commit = |branch: &str, action, mode| GitLogEvent::Commit {
        commit: id(root, branch),
        action,
        mode,
        name: None,
    };
    let event = match act {
        Merge => GitLogEvent::Branch(BranchesEvent::Merge("other".into())),
        Rebase => GitLogEvent::Branch(BranchesEvent::Rebase("other".into())),
        CherryPick if log => GitLogEvent::CherryPick(id(root, "other")),
        CherryPick => commit("other", CommitAction::CherryPick, None),
        Revert => commit("main", CommitAction::Revert, None),
        Drop => commit("main", CommitAction::Drop, None),
        Reset(mode) => commit("other", CommitAction::Reset, Some(mode)),
        Pull | PullRebase | PullReset => unreachable!(),
    };
    if bench.read_with(cx, |b, _| b.git_log().is_none()) {
        bench.update_in(cx, |b, window, cx| b.toggle_git_log(window, cx));
    }
    let log = bench.read_with(cx, |b, _| b.git_log()).unwrap();
    log.update(cx, |_, cx| cx.emit(event));
    cx.run_until_parked();
}

/// Starts `act` and waits for the question about `file`, with Cancel selected.
fn asked(bench: &Bench, cx: &mut VisualTestContext, root: &Path, act: Act, log: bool, file: &str) {
    start(bench, cx, root, act, log);
    until(cx, "the program asks", |cx| question(bench, cx).is_some());
    let expected = (act.asks(file).0, "Cancel".to_owned());
    assert_eq!(question(bench, cx), Some(expected), "{act:?}");
}

/// HEAD, disk and text stay, whatever leaves the question; put aside, the changes come back onto the
/// result.
fn a_clash(
    bench: &Bench,
    cx: &mut VisualTestContext,
    root: &Path,
    file: &Path,
    act: Act,
    log: bool,
) {
    let editor = change(bench, cx, file);
    let (before, after) = act.texts();
    let was = id(root, "main");
    for answer in ["enter", "escape", "click"] {
        asked(bench, cx, root, act, log, "Discount.java");
        match answer {
            "click" => click_answer(cx, 1),
            key => keys(cx, key),
        }
        assert_eq!(question(bench, cx), None);
        assert_eq!((head(root), id(root, "main")), ("main".into(), was.clone()));
        assert_eq!(disk(root), before, "{act:?}");
        assert_eq!(text(&editor, cx), format!("new {before}"));
        assert!(editor.read_with(cx, |e, _| e.is_modified()));
    }
    asked(bench, cx, root, act, log, "Discount.java");
    match log {
        true => keys(cx, "up"),
        false => click_answer(cx, 0),
    }
    if log {
        assert_eq!(question(bench, cx).unwrap().1, act.asks("").1);
        keys(cx, "enter");
    }
    until(cx, "the changes are back", |cx| {
        status(bench, cx).contains("restored")
    });
    assert!(status(bench, cx).contains("saved first: Discount.java"));
    assert_eq!(disk(root), after, "{act:?}");
    until(cx, "the editor shows it", |cx| text(&editor, cx) == after);
    assert_eq!(head(root), "main");
    assert_ne!(id(root, "main"), was);
}

#[gpui::test]
fn every_action_asks_when_it_would_write_a_file_with_unsaved_text(cx: &mut TestAppContext) {
    for act in WRITE {
        for (in_process, log) in [(false, true), (true, false)] {
            let Some(root) = project(&format!("clash-{act:?}-{log}"), act) else {
                return;
            };
            let (bench, cx) = window_of(&root, in_process, cx);
            a_clash(&bench, cx, &root, &root.join("Discount.java"), act, log);
            drop(bench);
            done(&root);
        }
    }
}

#[gpui::test]
fn every_action_asks_on_another_computer(cx: &mut TestAppContext) {
    for (i, act) in WRITE.into_iter().enumerate() {
        let log = i % 2 == 0;
        let Some(root) = project(&format!("host-{act:?}"), act) else {
            return;
        };
        let (host, cx) = Remote::open(&root, cx);
        let file = host.file("Discount.java", cx);
        a_clash(&host.bench, cx, &root, &file, act, log);
        host.done();
    }
}

/// Text of a file the action does not write stays, unsaved, and nobody asks; a rebase and Drop wait for it.
fn another_file(bench: &Bench, cx: &mut VisualTestContext, root: &Path, file: &Path, act: Act) {
    let editor = change(bench, cx, file);
    let was = id(root, "main");
    if matches!(act, Rebase | Drop | PullRebase) {
        asked(bench, cx, root, act, true, "notes.txt");
        keys(cx, "enter");
        assert_eq!(id(root, "main"), was);
    } else {
        start(bench, cx, root, act, true);
        until(cx, "it is done", |cx| {
            let said = status(bench, cx);
            said.ends_with(" done") || said.contains("origin/main")
        });
        assert_ne!(id(root, "main"), was);
        assert_eq!(format!("new {}", disk(root)), act.texts().1, "{act:?}");
    }
    assert_eq!(text(&editor, cx), "new notes\n");
    assert!(editor.read_with(cx, |e, _| e.is_modified()));
    let saved = std::fs::read_to_string(root.join("notes.txt")).unwrap();
    assert_eq!(saved, "notes\n", "nothing was saved on the way");
}

#[gpui::test]
fn text_of_another_file_stays_unsaved_beside_an_action(cx: &mut TestAppContext) {
    for act in WRITE {
        let Some(root) = project(&format!("along-{act:?}"), act) else {
            return;
        };
        let (bench, cx) = window_of(&root, true, cx);
        another_file(&bench, cx, &root, &root.join("notes.txt"), act);
        drop(bench);
        done(&root);
        let Some(root) = project(&format!("host-along-{act:?}"), act) else {
            return;
        };
        let (host, cx) = Remote::open(&root, cx);
        let file = host.file("notes.txt", cx);
        another_file(&host.bench, cx, &root, &file, act);
        host.done();
    }
}

/// `SPEC-0068` behaviour 22: after a merge the popup has Keep selected, so a Return typed meanwhile
/// deletes no branch.
#[gpui::test]
fn return_after_a_merge_keeps_the_branch(cx: &mut TestAppContext) {
    let Some(root) = project("merged-keeps", Merge) else {
        return;
    };
    let (bench, cx) = window_of(&root, true, cx);
    start(&bench, cx, &root, Merge, false);
    until(cx, "the offer after the merge", |cx| {
        bench.read_with(cx, |b, _| b.jvm_popup().is_some())
    });
    keys(cx, "enter");
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert!(
        git(&root, &["show-ref", "--verify", "-q", "refs/heads/other"]),
        "Return deleted the merged branch"
    );
    drop(bench);
    done(&root);
}

/// These write no file, so there is nothing to ask.
#[gpui::test]
fn a_soft_and_a_mixed_reset_change_neither_disk_nor_text(cx: &mut TestAppContext) {
    for mode in [ResetMode::Soft, ResetMode::Mixed] {
        let act = Reset(mode);
        let Some(root) = project(&format!("plain-{mode:?}"), act) else {
            return;
        };
        let (bench, cx) = window_of(&root, false, cx);
        let editor = change(&bench, cx, &root.join("Discount.java"));
        start(&bench, cx, &root, act, true);
        until(cx, "it is done", |cx| status(&bench, cx).ends_with(" done"));
        assert_eq!(question(&bench, cx), None);
        assert_eq!(id(&root, "main"), id(&root, "other"));
        assert_eq!(disk(&root), act.texts().0);
        assert_eq!(text(&editor, cx), "new main\n\nend\n");
        drop(bench);
        done(&root);
    }
}
