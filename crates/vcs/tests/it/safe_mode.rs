//! SPEC-0278 AK-12: in safe mode what Git itself carries out, the journal, undo and redo
//! (SPEC-0389) are refused before anything is written and start no program the repository names.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use ferris_idea_vcs::{GitError, Repo, ResetMode};

use crate::scratch::{commit_all, git, isolated, write};
use crate::undo::{commit, last, repo};

const MINUTE: Duration = Duration::from_secs(60);

/// Every file below `dir`, `.git` included, with its bytes.
fn everything(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.insert(path.display().to_string(), std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// Names a program wherever Git takes one; each leaves its name in `ran`.
fn name_programs(dir: &Path, ran: &Path) {
    let scripts = ran.with_extension("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::create_dir_all(ran).unwrap();
    let mark = |what: &str| {
        let file = scripts.join(what);
        let text = format!("#!/bin/sh\n: > '{}'\ncat\n", ran.join(what).display());
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file.display().to_string()
    };
    std::fs::create_dir_all(dir.join(".git/hooks")).unwrap();
    for hook in [
        "post-checkout",
        "post-index-change",
        "reference-transaction",
        "pre-rebase",
    ] {
        std::fs::copy(mark(hook), dir.join(".git/hooks").join(hook)).unwrap();
    }
    std::fs::create_dir_all(dir.join(".git/info")).unwrap();
    let attributes = "* filter=mark diff=mark merge=mark\n";
    std::fs::write(dir.join(".git/info/attributes"), attributes).unwrap();
    for (key, what) in [
        ("filter.mark.clean", "clean"),
        ("filter.mark.smudge", "smudge"),
        ("diff.mark.textconv", "textconv"),
        ("diff.external", "diff-external"),
        ("merge.mark.driver", "merge-driver"),
        ("gpg.program", "gpg"),
        ("core.fsmonitor", "fsmonitor"),
    ] {
        git(dir, &["config", key, &mark(what)]);
    }
}

fn taken(ran: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for e in std::fs::read_dir(ran).unwrap().flatten() {
        names.push(e.file_name().to_string_lossy().into_owned());
        std::fs::remove_file(e.path()).unwrap();
    }
    names.sort();
    names
}

/// One action, its answer reduced to whether it was refused.
type Action = (&'static str, Box<dyn Fn(&Repo) -> Result<(), GitError>>);

fn actions(undone: u64, done: u64) -> Vec<Action> {
    macro_rules! action {
        ($name:literal, $act:expr) => {{
            let act = $act;
            let run = move |r: &Repo| act(r).map(drop);
            ($name, Box::new(run) as Box<dyn Fn(&Repo) -> _>)
        }};
    }
    vec![
        action!("undo", move |r: &Repo| r.undo(done, false)),
        action!("undo, dry run", move |r: &Repo| r.undo(done, true)),
        action!("redo", move |r: &Repo| r.redo(undone, false)),
        action!("reset", |r: &Repo| r.reset_to("HEAD~1", ResetMode::Mixed)),
        action!("undo commit", |r: &Repo| r.undo_commit("HEAD")),
        action!("checkout", |r: &Repo| r.checkout_revision("HEAD~1")),
        action!("revert", |r: &Repo| r.revert_commit("HEAD")),
        action!("cherry-pick", |r: &Repo| r.cherry_pick("topic")),
        action!("merge", |r: &Repo| r.merge("topic", false)),
        action!("merge, stopping", |r: &Repo| r.merge_stopping("topic")),
        action!("smart merge", |r: &Repo| r.smart_merge("topic")),
        action!("smart checkout", |r: &Repo| r
            .smart_checkout("topic", false)),
        action!("rebase", |r: &Repo| r.rebase("topic")),
        action!("rebase, stash", |r: &Repo| r.rebase_autostash("topic")),
        action!("rebase, list", |r: &Repo| r
            .rebase_interactive("topic", &[])),
        action!("continue", |r: &Repo| r.continue_operation()),
        action!("abort", |r: &Repo| r.abort_operation()),
        action!("skip", |r: &Repo| r.skip_operation()),
        action!("stashes", |r: &Repo| r.stashes()),
        action!("stash", |r: &Repo| r.stash_push(None, true)),
        action!("smart stash", |r: &Repo| r.smart_stash("aside")),
        action!("unstash", |r: &Repo| r.stash_apply(0, true)),
        action!("drop stash", |r: &Repo| r.stash_drop(0)),
        action!("put back", |r: &Repo| r.restore_smart_stash()),
        action!("pull", |r: &Repo| r.pull(false, MINUTE)),
        action!("pull, rebase", |r: &Repo| r.pull_rebase(false, MINUTE)),
        action!("pull, reset", |r: &Repo| r.reset_to_upstream(false, MINUTE)),
    ]
}

#[test]
fn undo_and_what_git_carries_out_start_nothing_in_safe_mode() {
    let name = "undo_and_what_git_carries_out_start_nothing_in_safe_mode";
    isolated(module_path!(), name, |dir| {
        write(dir, "a.txt", "one\n");
        write(dir, "b.txt", "one\n");
        commit_all(dir, "base");
        git(dir, &["checkout", "-q", "-b", "topic"]);
        write(dir, "b.txt", "two\n");
        commit_all(dir, "on topic");
        git(dir, &["checkout", "-q", "main"]);
        git(dir, &["branch", "-q", "--set-upstream-to=topic"]);
        // An entry to undo, one to redo, and a stash the smart checkout still holds.
        commit(dir, "a.txt", "two\n");
        let done = last(dir);
        repo(dir).create_branch("gone", None).unwrap();
        let undone = last(dir);
        assert!(repo(dir).undo(undone, false).unwrap().done);
        write(dir, "a.txt", "aside\n");
        assert!(repo(dir).smart_stash("aside").unwrap().is_some());
        write(dir, "a.txt", "six\n");
        let ran = dir.with_file_name("ran");
        name_programs(dir, &ran);
        taken(&ran);

        ferris_idea_core::trust::enforce();
        let before = everything(dir);
        for (what, act) in actions(undone, done) {
            let answer = act(&repo(dir));
            assert!(
                matches!(answer, Err(GitError::SafeMode(_))),
                "{what}: {answer:?}"
            );
            assert_eq!(taken(&ran), [""; 0], "{what} started a program");
            assert!(everything(dir) == before, "{what} wrote something");
        }
        // What the window reads of the journal starts nothing either.
        let _ = repo(dir).journal_rows(20);
        let _ = repo(dir).next_entry(false);
        let _ = repo(dir).next_entry(true);
        assert!(repo(dir).pending_smart_stash().is_some());
        assert_eq!(taken(&ran), [""; 0]);

        // Trusted, Git works and runs what the repository names.
        ferris_idea_core::trust::trust_for_process(dir);
        assert!(repo(dir).stash_push(None, false).unwrap().ok);
        assert!(taken(&ran).contains(&"clean".to_owned()));
    });
}
