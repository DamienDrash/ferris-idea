//! SPEC-0389 AK-5 and behaviours 19, 20, 22, 63: what Git itself carries out is in the journal and
//! comes back exactly: reset, merge, rebase, cherry-pick, revert, stash and pull.

use std::path::Path;
use std::time::Duration;

use ferris_idea_vcs::{CommitOptions, JournalAction, OpOutcome, Operation, Repo, ResetMode};

use crate::scratch::{commit_all, git, isolated, write};
use crate::undo::{agent, commit, last, refused, repo, state, there_and_back};

const MINUTE: Duration = Duration::from_secs(60);

fn ten(first: &str, last: &str) -> String {
    format!("{first}\n2\n3\n4\n5\n6\n7\n8\n9\n{last}\n")
}

/// `main` and `topic` each one commit after their base; `topic` has renamed a file `main` changed.
fn two_lines(dir: &Path) {
    git(dir, &["config", "core.autocrlf", "false"]);
    write(dir, "a.txt", ten("a", "z"));
    write(dir, "both.txt", ten("a", "z"));
    write(dir, "local.txt", "1\n");
    commit_all(dir, "base");
    git(dir, &["checkout", "-q", "-b", "topic"]);
    git(dir, &["mv", "a.txt", "renamed.txt"]);
    write(dir, "both.txt", ten("topic", "z"));
    write(dir, "new/file.txt", "new\n");
    commit_all(dir, "on topic");
    git(dir, &["checkout", "-q", "main"]);
    write(dir, "a.txt", ten("a", "main"));
    write(dir, "both.txt", ten("a", "main"));
    commit_all(dir, "on main");
}

/// Staged, unstaged and untracked changes, none in the way of [`two_lines`].
fn local_changes(dir: &Path) {
    write(dir, "local.txt", "staged\n");
    git(dir, &["add", "local.txt"]);
    write(dir, "local.txt", "staged\nand more\n");
    write(dir, "untracked/x.txt", "mine\n");
}

fn fine(done: OpOutcome) {
    assert!(done.ok, "{}", done.output);
}

/// Runs `act` in a fresh repository: one entry of `action`, undone and redone byte for byte.
fn comes_back(dir: &Path, action: JournalAction, act: impl FnOnce(&Repo)) {
    let before = state(dir);
    let entries = repo(dir).journal().unwrap().len();
    act(&repo(dir));
    let after = state(dir);
    assert_ne!(before, after, "{action:?} did nothing");
    let journal = repo(dir).journal().unwrap();
    assert_eq!(journal.len(), entries + 1, "{action:?}: {journal:#?}");
    let entry = journal.last().unwrap();
    assert_eq!(entry.action, action);
    assert_eq!(entry.no_undo, None, "{action:?}");
    let id = entry.id;
    there_and_back(dir, &before, &after);
    assert!(repo(dir).undo(id, false).unwrap().done);
}

#[test]
fn what_git_carries_out_comes_back_byte_for_byte() {
    let name = "what_git_carries_out_comes_back_byte_for_byte";
    isolated(module_path!(), name, |dir| {
        use JournalAction::*;
        two_lines(dir);
        // Each starts from the state the undo of the one before left.
        comes_back(dir, Merge, |r| {
            assert!(r.merge("topic", false).unwrap().merged);
        });
        comes_back(dir, Merge, |r| fine(r.merge_stopping("topic").unwrap()));
        comes_back(dir, Rebase, |r| fine(r.rebase("topic").unwrap()));
        comes_back(dir, Rebase, |r| {
            fine(r.checkout_and_rebase("topic", "main").unwrap());
        });
        comes_back(dir, CherryPick, |r| fine(r.cherry_pick("topic").unwrap()));
        comes_back(dir, Revert, |r| fine(r.revert_commit("HEAD").unwrap()));
        comes_back(dir, Rebase, |r| fine(r.drop_commit("HEAD").unwrap()));
        comes_back(dir, Reset, |r| fine(r.undo_commit("HEAD").unwrap()));
        comes_back(dir, Switch, |r| {
            fine(r.checkout_revision("topic").unwrap());
        });
        local_changes(dir);
        for mode in [ResetMode::Soft, ResetMode::Mixed, ResetMode::Hard] {
            comes_back(dir, Reset, |r| fine(r.reset_to("topic", mode).unwrap()));
        }
        comes_back(dir, Rebase, |r| {
            fine(r.rebase_autostash("topic").unwrap());
        });
        comes_back(dir, Merge, |r| {
            let done = r.smart_merge("topic").unwrap();
            assert!(done.stash.unwrap().restored);
        });
        comes_back(dir, StashPush, |r| {
            fine(r.stash_push(Some("one"), true).unwrap());
        });
        comes_back(dir, StashPush, |r| fine(r.stash_push(None, false).unwrap()));
    });
}

#[test]
fn the_stash_list_comes_back_in_its_order() {
    let name = "the_stash_list_comes_back_in_its_order";
    isolated(module_path!(), name, |dir| {
        use JournalAction::*;
        two_lines(dir);
        for text in ["one\n", "two\n", "three\n"] {
            write(dir, "local.txt", text);
            write(dir, "untracked.txt", text);
            fine(repo(dir).stash_push(Some(text.trim()), true).unwrap());
        }
        comes_back(dir, StashDrop, |r| fine(r.stash_drop(1).unwrap()));
        comes_back(dir, StashApply, |r| fine(r.stash_apply(2, true).unwrap()));
        comes_back(dir, StashApply, |r| fine(r.stash_apply(0, false).unwrap()));
        git(dir, &["pack-refs", "--all"]);
        git(dir, &["stash", "drop", "-q"]);
        git(dir, &["stash", "drop", "-q"]);
        comes_back(dir, StashDrop, |r| fine(r.stash_drop(0).unwrap()));

        // Another stash made since stops the undo; nothing changes.
        fine(repo(dir).stash_drop(0).unwrap());
        write(dir, "local.txt", "later\n");
        git(dir, &["stash", "push", "-q"]);
        let before = state(dir);
        let m = refused(repo(dir).undo(last(dir), false));
        assert!(m.contains("the stash changed since"), "{m}");
        assert_eq!(state(dir), before);
    });
}

#[test]
fn what_stops_on_conflicts_is_one_entry_when_it_is_through() {
    let name = "what_stops_on_conflicts_is_one_entry_when_it_is_through";
    isolated(module_path!(), name, |dir| {
        write(dir, "a.txt", "0\n");
        write(dir, "local.txt", "0\n");
        commit_all(dir, "base");
        git(dir, &["checkout", "-q", "-b", "topic"]);
        write(dir, "a.txt", "topic\n");
        commit_all(dir, "topic");
        git(dir, &["checkout", "-q", "main"]);
        for text in ["1\n", "2\n"] {
            write(dir, "a.txt", text);
            commit_all(dir, text.trim());
        }
        write(dir, "local.txt", "mine\n");
        let solve = |text: &str| {
            write(dir, "a.txt", text);
            git(dir, &["add", "a.txt"]);
        };
        // The rebase stops twice.
        comes_back(dir, JournalAction::Rebase, |r| {
            assert!(!r.rebase_autostash("topic").unwrap().ok);
            solve("topic 1\n");
            let done = r.continue_operation().unwrap();
            assert_eq!(done.in_progress, Some(Operation::Rebase));
            solve("topic 2\n");
            fine(r.continue_operation().unwrap());
        });
        comes_back(dir, JournalAction::Merge, |r| {
            assert!(r.smart_merge("topic").unwrap().stash.is_some());
            solve("merged\n");
            fine(r.continue_operation().unwrap());
        });
        comes_back(dir, JournalAction::CherryPick, |r| {
            assert!(!r.cherry_pick("topic").unwrap().ok);
            solve("picked\n");
            fine(r.continue_operation().unwrap());
        });
        let (before, entries) = (state(dir), repo(dir).journal().unwrap());
        for _ in 0..2 {
            assert!(!repo(dir).merge_stopping("topic").unwrap().ok);
            let m = refused(repo(dir).undo(entries[0].id, false));
            assert!(m.contains("in progress") || m.contains("undone"), "{m}");
            fine(repo(dir).abort_operation().unwrap());
        }
        assert_eq!(state(dir), before);
        assert_eq!(repo(dir).journal().unwrap(), entries);

        // Aborted and begun again in a terminal: the note of the first does not count.
        assert!(!repo(dir).cherry_pick("topic").unwrap().ok);
        git(dir, &["cherry-pick", "--abort"]);
        commit(dir, "b.txt", "b\n");
        let there = Repo::discover(dir).unwrap();
        let _ = std::process::Command::new("git")
            .args(["cherry-pick", "topic"])
            .current_dir(dir)
            .output();
        solve("picked\n");
        fine(there.continue_operation().unwrap());
        let entry = there.journal().unwrap().pop().unwrap();
        assert!(entry.no_undo.unwrap().contains("outside Ferris IDEA"));
        assert_eq!(entry.before.id, entries_tip(dir, "HEAD~1"));
    });
}

fn entries_tip(dir: &Path, rev: &str) -> Option<String> {
    Some(git(dir, &["rev-parse", rev]).trim().to_owned())
}

#[test]
fn line_ends_git_converts_come_back_after_a_merge() {
    let name = "line_ends_git_converts_come_back_after_a_merge";
    isolated(module_path!(), name, |dir| {
        two_lines(dir);
        git(dir, &["config", "core.autocrlf", "input"]);
        // Unchanged for Git, other bytes on the disk.
        write(dir, "both.txt", ten("a", "main").replace('\n', "\r\n"));
        git(dir, &["add", "both.txt"]);
        assert_eq!(git(dir, &["status", "--porcelain"]), "");
        comes_back(dir, JournalAction::Merge, |r| {
            fine(r.merge_stopping("topic").unwrap());
        });
        let text = std::fs::read_to_string(dir.join("both.txt")).unwrap();
        assert!(text.starts_with("a\r\n"));
    });
}

/// A bare repository beside `dir` as `origin`, with the commit of `topic` on its `main`.
fn origin(dir: &Path) {
    let bare = dir.join(".git/origin.git");
    let bare = bare.to_str().unwrap();
    git(dir, &["init", "-q", "--bare", bare]);
    git(dir, &["remote", "add", "origin", bare]);
    git(dir, &["push", "-q", "origin", "topic:main"]);
    git(dir, &["fetch", "-q", "origin"]);
    git(dir, &["branch", "-q", "--set-upstream-to=origin/main"]);
}

#[test]
fn a_pull_comes_back_in_each_of_its_ways() {
    let name = "a_pull_comes_back_in_each_of_its_ways";
    isolated(module_path!(), name, |dir| {
        two_lines(dir);
        origin(dir);
        let pull = JournalAction::Pull;
        comes_back(dir, pull, |r| {
            assert!(r.pull(false, MINUTE).unwrap().merge.unwrap().merged);
        });
        local_changes(dir);
        comes_back(dir, pull, |r| {
            fine(r.pull_rebase(false, MINUTE).unwrap().rebase.unwrap());
        });
        comes_back(dir, pull, |r| {
            fine(r.reset_to_upstream(false, MINUTE).unwrap().reset.unwrap());
        });
        // The merged commits are on the remote: taking them out again rewrites.
        repo(dir).pull(false, MINUTE).unwrap();
        let report = repo(dir).undo(last(dir), true).unwrap();
        assert_eq!(report.pushed_in.as_deref(), Some("origin/main"));
    });
}

#[test]
fn commits_leave_a_branch_only_with_the_right_to_rewrite_history() {
    let name = "commits_leave_a_branch_only_with_the_right_to_rewrite_history";
    isolated(module_path!(), name, |dir| {
        two_lines(dir);
        let claude = agent(dir, "Claude Code", Some("s1"));
        assert!(claude.merge("topic", false).unwrap().merged);
        let before = state(dir);
        let m = refused(claude.undo_granted(last(dir), false, false));
        assert!(m.contains("rewrites history"), "{m}");
        assert_eq!(state(dir), before);
        assert!(claude.undo_granted(last(dir), false, true).unwrap().done);
        // Nothing leaves when a reset is undone; made again it cuts the commit off again.
        fine(claude.undo_commit("HEAD").unwrap());
        let id = last(dir);
        assert!(claude.undo_granted(id, false, false).unwrap().done);
        assert!(refused(claude.undo_granted(id, true, false)).contains("rewrites history"));
        write(dir, "local.txt", "2\n");
        fine(claude.stash_push(None, true).unwrap());
        assert!(claude.undo_granted(last(dir), false, false).unwrap().done);
    });
}

#[test]
fn an_amend_of_a_pushed_or_foreign_commit_needs_the_right() {
    let name = "an_amend_of_a_pushed_or_foreign_commit_needs_the_right";
    isolated(module_path!(), name, |dir| {
        let claude = agent(dir, "Claude Code", Some("s1"));
        assert_eq!(claude.amend_needs_history().unwrap(), None);
        two_lines(dir);
        // Made in a terminal, then by the person, then by another session.
        assert!(claude.amend_needs_history().unwrap().is_some());
        commit(dir, "b.txt", "1\n");
        assert!(claude.amend_needs_history().unwrap().is_some());
        assert_eq!(repo(dir).amend_needs_history().unwrap(), None);
        write(dir, "b.txt", "2\n");
        let paths = ["b.txt".to_owned()];
        claude.commit("mine", &paths, false).unwrap();
        assert_eq!(claude.amend_needs_history().unwrap(), None);
        let other = agent(dir, "Claude Code", Some("s2"));
        assert!(other.amend_needs_history().unwrap().is_some());
        let amend = CommitOptions {
            amend: true,
            ..Default::default()
        };
        claude.commit_opts("better", &[], false, &amend).unwrap();
        assert_eq!(claude.amend_needs_history().unwrap(), None);
        origin(dir);
        git(dir, &["push", "-q", "origin", "main:other"]);
        let why = claude.amend_needs_history().unwrap().unwrap();
        assert!(why.contains("origin/other"), "{why}");
        assert!(repo(dir).amend_needs_history().unwrap().is_some());
    });
}
