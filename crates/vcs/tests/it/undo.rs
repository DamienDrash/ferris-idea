//! SPEC-0389 AK-5, AK-6, AK-7, AK-18: undo and redo are exact, or refused with nothing changed.

use std::collections::BTreeMap;
use std::path::Path;

use ferris_idea_vcs::{Actor, CommitOptions, EntryState, GitError, RefMove, Repo, UndoStep};

use crate::scratch::{again, commit_all, git, git_bytes, isolated, write};

pub(crate) fn repo(dir: &Path) -> Repo {
    Repo::discover(dir).unwrap()
}

pub(crate) fn commit(dir: &Path, path: &str, text: &str) {
    write(dir, path, text);
    repo(dir).commit("change", &[path.into()], false).unwrap();
}

/// The number of the newest entry.
pub(crate) fn last(dir: &Path) -> u64 {
    repo(dir).journal().unwrap().last().unwrap().id
}

/// References, HEAD, index, branch settings and every file with its mode, byte for byte.
#[derive(Debug, PartialEq, Clone)]
pub(crate) struct State {
    refs: String,
    index: String,
    stash: String,
    files: BTreeMap<String, (u32, Vec<u8>)>,
}

pub(crate) fn state(dir: &Path) -> State {
    let mut files = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let meta = path.symlink_metadata().unwrap();
            if path.file_name().unwrap() == ".git" {
                continue;
            }
            let content = if meta.is_dir() {
                folders.push(path.clone());
                Vec::new()
            } else if meta.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                target.to_string_lossy().into_owned().into_bytes()
            } else {
                std::fs::read(&path).unwrap()
            };
            #[cfg(unix)]
            let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions());
            #[cfg(not(unix))]
            let mode = 0;
            let name = path.strip_prefix(dir).unwrap().to_string_lossy();
            files.insert(name.into_owned(), (mode, content));
        }
    }
    let refs = git(dir, &["for-each-ref", "--exclude=refs/ferris-idea"]);
    let head = git(dir, &["log", "-g", "-1", "--format=%H", "HEAD", "--"]);
    let on = std::fs::read_to_string(dir.join(".git/HEAD")).unwrap_or_default();
    let config = git(dir, &["config", "--local", "--list", "-z"]);
    let mut config: Vec<&str> = config.split('\0').collect();
    config.sort_unstable();
    State {
        refs: refs + &head + &on + &config.join("\n"),
        stash: std::fs::read_to_string(dir.join(".git/logs/refs/stash")).unwrap_or_default(),
        index: git(dir, &["ls-files", "-s", "-z"]),
        files,
    }
}

pub(crate) fn refused(r: Result<ferris_idea_vcs::UndoReport, GitError>) -> String {
    match r {
        Err(GitError::Rejected(m)) => m,
        other => panic!("not refused: {other:?}"),
    }
}

/// Undo of the newest entry is refused with `reason`, as a dry run and for real; nothing changes.
pub(crate) fn stays(dir: &Path, id: u64, reason: &str) {
    let before = state(dir);
    let entries = repo(dir).journal().unwrap();
    for dry_run in [true, false] {
        let m = refused(repo(dir).undo(id, dry_run));
        assert!(m.contains(reason), "{m:?} does not say {reason:?}");
    }
    assert_eq!(state(dir), before, "{reason}");
    assert_eq!(repo(dir).journal().unwrap(), entries);
}

/// Undoes and redoes the newest entry and compares both sides.
pub(crate) fn there_and_back(dir: &Path, before: &State, after: &State) {
    let id = last(dir);
    let dry = repo(dir).undo(id, true).unwrap();
    assert!(!dry.done);
    assert_eq!(&state(dir), after);
    for _ in 0..2 {
        assert!(repo(dir).undo(id, false).unwrap().done);
        assert_eq!(&state(dir), before);
        assert!(refused(repo(dir).undo(id, false)).contains("already undone"));
        assert!(repo(dir).redo(id, false).unwrap().done);
        assert_eq!(&state(dir), after);
        assert!(refused(repo(dir).redo(id, false)).contains("not undone"));
    }
    git(dir, &["fsck", "--no-dangling"]);
}

/// Two branches that differ in every kind of file; `topic` is not checked out.
fn two_branches(dir: &Path) {
    git(dir, &["config", "core.autocrlf", "false"]);
    write(dir, ".gitignore", "*.log\n");
    write(dir, "crlf.txt", "1\r\n2\n3\r\n");
    write(dir, "end.txt", "no line break at the end");
    write(dir, "-odd \"name\"\n.txt", "x\n");
    write(dir, "ümlaut dir/a b.txt", "x\n");
    write(dir, "binary", [0, 159, 146, 150, 0, 255]);
    write(dir, "gone.txt", "gone\n");
    write(dir, "deep/er/gone.txt", "gone\n");
    write(dir, "file or folder", "a file\n");
    write(dir, "run.sh", "#!/bin/sh\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("end.txt", dir.join("link")).unwrap();
    commit_all(dir, "first");
    git(dir, &["checkout", "-q", "-b", "topic"]);
    write(dir, "crlf.txt", "1\n2\r\n3");
    write(dir, "end.txt", "a line break\n");
    write(dir, "-odd \"name\"\n.txt", "y\n");
    write(dir, "ümlaut dir/a b.txt", "y\n");
    write(dir, "binary", [1, 0, 1]);
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    std::fs::remove_dir_all(dir.join("deep")).unwrap();
    std::fs::remove_file(dir.join("file or folder")).unwrap();
    write(dir, "file or folder/inner/x", "in a folder\n");
    write(dir, "new/new.txt", "new\n");
    write(dir, "out.log", "logged\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(dir.join("run.sh"), mode).unwrap();
        std::fs::remove_file(dir.join("link")).unwrap();
        std::os::unix::fs::symlink("nowhere", dir.join("link")).unwrap();
    }
    git(dir, &["add", "-f", "out.log"]);
    commit_all(dir, "second");
    git(dir, &["checkout", "-q", "main"]);
}

#[test]
fn a_switch_comes_back_byte_for_byte() {
    isolated(module_path!(), "a_switch_comes_back_byte_for_byte", |dir| {
        two_branches(dir);
        // An ignored file the switch writes over, and changes it leaves alone.
        write(dir, "out.log", "my own log\n");
        commit(dir, "same.txt", "1\n");
        git(dir, &["branch", "-qf", "side"]);
        write(dir, "untracked.txt", "mine\n");
        let before = state(dir);
        repo(dir).switch_branch("topic", false).unwrap();
        let after = state(dir);
        assert_eq!(after.files["out.log"].1, b"logged\n");
        there_and_back(dir, &before, &after);
        // From and to a detached HEAD as well.
        git(dir, &["checkout", "-q", "--detach"]);
        let before = state(dir);
        repo(dir).switch_branch("main", false).unwrap();
        there_and_back(dir, &before, &state(dir));
    });
}

#[test]
fn line_ends_git_converts_come_back_as_they_were() {
    isolated(
        module_path!(),
        "line_ends_git_converts_come_back_as_they_were",
        |dir| {
            write(dir, "a.txt", "1\n2\n");
            commit_all(dir, "first");
            git(dir, &["checkout", "-q", "-b", "topic"]);
            write(dir, "a.txt", "3\n");
            commit_all(dir, "second");
            git(dir, &["checkout", "-q", "main"]);
            git(dir, &["config", "core.autocrlf", "true"]);
            // For Git this is no change: it stores both as LF.
            write(dir, "a.txt", "1\r\n2\n");
            git(dir, &["add", "a.txt"]);
            assert_eq!(git(dir, &["status", "--porcelain"]), "");
            let before = state(dir);
            repo(dir).switch_branch("topic", false).unwrap();
            there_and_back(dir, &before, &state(dir));
        },
    );
}

#[test]
fn commits_and_branches_come_back() {
    isolated(module_path!(), "commits_and_branches_come_back", |dir| {
        // The first commit: undo leaves a branch without commits. Staged stays staged.
        write(dir, "a.txt", "1\n");
        git(dir, &["add", "a.txt"]);
        repo(dir)
            .commit("first\n\nbody\n", &["a.txt".into()], false)
            .unwrap();
        let after = state(dir);
        let report = repo(dir).undo(1, false).unwrap();
        assert_eq!(report.message.as_deref(), Some("first\n\nbody\n"));
        assert_eq!(git(dir, &["status", "--porcelain"]), "A  a.txt\n");
        repo(dir).redo(1, false).unwrap();
        assert_eq!(state(dir), after);

        // A commit: only the branch moves; what was staged or typed since stays as it is.
        commit(dir, "a.txt", "2\n");
        let second = git(dir, &["rev-parse", "HEAD"]);
        write(dir, "a.txt", "3\n");
        write(dir, "b.txt", "new\n");
        git(dir, &["add", "b.txt"]);
        let files = state(dir);
        let id = last(dir);
        repo(dir).undo(id, false).unwrap();
        let now = state(dir);
        assert_eq!((&now.files, &now.index), (&files.files, &files.index));
        assert_eq!(git(dir, &["show", ":a.txt"]), "2\n");
        repo(dir).redo(id, false).unwrap();
        assert_eq!(state(dir), files);
        assert_eq!(git(dir, &["rev-parse", "HEAD"]), second);

        let before = state(dir);
        let amend = CommitOptions {
            amend: true,
            ..Default::default()
        };
        repo(dir).commit_opts("better", &[], false, &amend).unwrap();
        there_and_back(dir, &before, &state(dir));

        let before = state(dir);
        repo(dir).create_branch("topic", None).unwrap();
        there_and_back(dir, &before, &state(dir));

        for (key, value) in [("description", "a\nb"), ("merge", "refs/heads/x")] {
            git(dir, &["config", &format!("branch.topic.{key}"), value]);
        }
        // Not the same branch, though its settings begin alike.
        git(dir, &["config", "branch.topic.x.rebase", "true"]);
        let before = state(dir);
        repo(dir).delete_branch("topic").unwrap();
        there_and_back(dir, &before, &state(dir));

        // One after the other, back to the second commit.
        git(dir, &["checkout", "-q", "--detach"]);
        commit(dir, "a.txt", "4\n");
        there_and_back_index(dir);
    });
}

/// A commit on a detached HEAD: its undo moves HEAD itself.
fn there_and_back_index(dir: &Path) {
    let after = state(dir);
    let id = last(dir);
    repo(dir).undo(id, false).unwrap();
    let staged = git(dir, &["diff", "--cached", "--name-only"]);
    assert_eq!(staged, "a.txt\nb.txt\n");
    repo(dir).redo(id, false).unwrap();
    assert_eq!(state(dir), after);
}

#[test]
fn whatever_changed_since_refuses_an_undo() {
    isolated(
        module_path!(),
        "whatever_changed_since_refuses_an_undo",
        |dir| {
            two_branches(dir);
            repo(dir).switch_branch("topic", false).unwrap();
            let id = last(dir);
            // Each change alone refuses it, and it works again once the change is gone.
            let after = state(dir);
            let ways: [(&str, &str, &str); 6] = [
                ("end.txt", "typed since\n", "end.txt changed since"),
                ("gone.txt", "mine\n", "gone.txt is in the way"),
                ("deep", "a file\n", "deep is in the way"),
                (
                    "file or folder/mine",
                    "x\n",
                    "file or folder/mine is in the way",
                ),
                ("new/new.txt", "typed\n", "new/new.txt changed since"),
                ("run.sh", "", "run.sh changed since"),
            ];
            for (path, text, reason) in ways {
                let kept = std::fs::read(dir.join(path)).ok();
                write(dir, path, text);
                stays(dir, id, reason);
                match kept {
                    Some(bytes) => write(dir, path, bytes),
                    None => std::fs::remove_file(dir.join(path)).unwrap(),
                }
                assert_eq!(state(dir), after);
            }
            git(dir, &["rm", "-q", "--cached", "end.txt"]);
            stays(dir, id, "staged or unstaged since");
            git(dir, &["add", "end.txt"]);
            // Someone moves the branch to go back to, or this one.
            let main = git(dir, &["rev-parse", "main"]);
            git(dir, &["branch", "-qf", "main", "topic"]);
            stays(dir, id, "main moved since");
            git(dir, &["branch", "-qD", "main"]);
            stays(dir, id, "main moved since: it is at nothing");
            git(dir, &["branch", "-q", "main", main.trim()]);
            git(dir, &["commit", "-q", "--allow-empty", "-m", "terminal"]);
            stays(dir, id, "HEAD is not where the entry left it");
            git(dir, &["reset", "-q", "--hard", "HEAD^"]);
            std::fs::write(dir.join(".git/MERGE_HEAD"), &main).unwrap();
            stays(dir, id, "a merge is in progress");
            std::fs::remove_file(dir.join(".git/MERGE_HEAD")).unwrap();
            // The branch to go back to is checked out somewhere else by now.
            let other = dir.with_file_name("other");
            let other = other.to_string_lossy();
            git(dir, &["worktree", "add", "-q", &other, "main"]);
            stays(dir, id, "checked out in another worktree (other)");
            git(dir, &["worktree", "remove", &other]);
            assert_eq!(state(dir), after);
            stays(dir, 99, "no entry 99");
            repo(dir).undo(id, false).unwrap();
            assert!(refused(repo(dir).undo(last(dir), false)).contains("ask for entry 1"));
        },
    );
}

/// AK-5 (v3): what was staged but not part of the commit stays as it was.
#[test]
fn undoing_a_commit_of_some_paths_leaves_the_rest_of_the_index() {
    isolated(
        module_path!(),
        "undoing_a_commit_of_some_paths_leaves_the_rest_of_the_index",
        |dir| {
            write(dir, "a.txt", "1\n");
            write(dir, "b.txt", "1\n");
            commit_all(dir, "first");
            write(dir, "b.txt", "staged\n");
            git(dir, &["add", "b.txt"]);
            write(dir, "b.txt", "typed since\n");
            commit(dir, "a.txt", "2\n");
            let after = state(dir);
            let id = last(dir);
            repo(dir).undo(id, false).unwrap();
            assert_eq!(git(dir, &["status", "--porcelain"]), "M  a.txt\nMM b.txt\n");
            assert_eq!(git(dir, &["show", ":b.txt"]), "staged\n");
            repo(dir).redo(id, false).unwrap();
            assert_eq!(state(dir), after);
        },
    );
}

#[test]
fn a_commit_someone_built_on_is_not_undone() {
    isolated(
        module_path!(),
        "a_commit_someone_built_on_is_not_undone",
        |dir| {
            commit(dir, "a.txt", "1\n");
            commit(dir, "a.txt", "2\n");
            git(dir, &["commit", "-q", "--allow-empty", "-m", "terminal"]);
            stays(dir, 2, "HEAD is not where the entry left it");
            git(dir, &["reset", "-q", "--soft", "HEAD^"]);
            // The older one first is refused too: the newer stands on it.
            stays(dir, 1, "HEAD is not where the entry left it");
            repo(dir).undo(2, false).unwrap();
            let lost = git(dir, &["rev-parse", "HEAD@{1}"]);
            git(dir, &["reflog", "expire", "--expire=now", "--all"]);
            git(dir, &["gc", "-q", "--prune=now"]);
            // The undone commit outlives Git's cleaning.
            repo(dir).redo(2, false).unwrap();
            assert_eq!(git(dir, &["rev-parse", "HEAD"]), lost);
            repo(dir).undo(2, false).unwrap();
            git(dir, &["update-ref", "-d", "refs/ferris-idea/undo/3"]);
            git(dir, &["update-ref", "-d", "refs/ferris-idea/undo/4"]);
            git(dir, &["update-ref", "-d", "refs/ferris-idea/undo/5"]);
            git(dir, &["reflog", "expire", "--expire=now", "--all"]);
            git(dir, &["gc", "-q", "--prune=now"]);
            let m = refused(repo(dir).redo(2, false));
            assert!(m.contains("already removed commit"), "{m}");
        },
    );
}

#[test]
fn several_references_move_together_or_not_at_all() {
    isolated(
        module_path!(),
        "several_references_move_together_or_not_at_all",
        |dir| {
            commit(dir, "a.txt", "1\n");
            let first = git(dir, &["rev-parse", "HEAD"]).trim().to_owned();
            commit(dir, "a.txt", "2\n");
            let second = git(dir, &["rev-parse", "HEAD"]).trim().to_owned();
            // What a rebase of two branches would record.
            let mut entry = repo(dir).journal().unwrap().pop().unwrap();
            entry.id = 3;
            entry.before = entry.after.clone();
            let moved = |name: &str, old: Option<&String>, new: Option<&String>| RefMove {
                name: name.into(),
                old: old.cloned(),
                new: new.cloned(),
            };
            entry.refs = vec![
                moved("refs/heads/a", Some(&first), Some(&second)),
                moved("refs/heads/b", None, Some(&second)),
                moved("refs/tags/c", Some(&first), None),
            ];
            let file = dir.join(".git/ferris-idea/journal.jsonl");
            let text = std::fs::read_to_string(&file).unwrap();
            let line = serde_json::to_string(&entry).unwrap();
            std::fs::write(&file, text + &line + "\n").unwrap();
            git(dir, &["branch", "a", &second]);
            git(dir, &["branch", "b", &second]);
            let after = state(dir);
            // The last one moves right before the references do: none of them moves.
            let mut watch = |step: UndoStep| {
                if step == UndoStep::References {
                    git(dir, &["tag", "c", &second]);
                }
            };
            let done = repo(dir).undo_watched(3, false, false, &mut watch);
            assert!(done.is_err(), "{done:?}");
            git(dir, &["tag", "-d", "c"]);
            assert_eq!(state(dir), after);
            let states: Vec<_> = repo(dir)
                .journal()
                .unwrap()
                .iter()
                .map(|e| e.state)
                .collect();
            assert_eq!(states[3], EntryState::Cancelled);
            repo(dir).undo(3, false).unwrap();
            let refs = git(dir, &["for-each-ref", "--format=%(objectname) %(refname)"]);
            assert!(refs.contains(&format!("{first} refs/heads/a")), "{refs}");
            assert!(refs.contains(&format!("{first} refs/tags/c")), "{refs}");
            assert!(!refs.contains("refs/heads/b"), "{refs}");
            repo(dir).redo(3, false).unwrap();
            assert_eq!(state(dir), after);

            // A line someone wrote by hand cannot smuggle a command or another reference in.
            for name in ["refs/heads/a\ndelete refs/heads/b", "HEAD", "-d"] {
                entry.refs[0].name = name.into();
                let line = serde_json::to_string(&entry).unwrap();
                std::fs::write(&file, line + "\n").unwrap();
                stays(dir, 3, "is not a reference");
            }
        },
    );
}

#[test]
fn a_failure_in_between_puts_everything_back() {
    isolated(
        module_path!(),
        "a_failure_in_between_puts_everything_back",
        |dir| {
            two_branches(dir);
            repo(dir).switch_branch("topic", false).unwrap();
            let after = state(dir);
            // Someone moves the other branch while the undo runs.
            for at in [UndoStep::Index, UndoStep::Head, UndoStep::References] {
                let mut watch = |step: UndoStep| {
                    if step == at {
                        git(dir, &["update-ref", "refs/heads/main", "topic"]);
                    }
                };
                let m = repo(dir).undo_watched(1, false, false, &mut watch);
                assert!(m.is_err());
                git(dir, &["update-ref", "refs/heads/main", "topic^"]);
                assert_eq!(state(dir), after, "{at:?}");
            }
            // Or saves a file the undo has not come to yet.
            let mut files = 0;
            let mut watch = |step: UndoStep| {
                files += usize::from(step == UndoStep::File);
                if step == UndoStep::File && files == 4 {
                    write(dir, "ümlaut dir/a b.txt", "typed meanwhile\n");
                }
            };
            let m = refused(repo(dir).undo_watched(1, false, false, &mut watch));
            assert!(m.contains("changed meanwhile"), "{m}");
            let text = std::fs::read_to_string(dir.join("ümlaut dir/a b.txt")).unwrap();
            assert_eq!(text, "typed meanwhile\n");
            write(dir, "ümlaut dir/a b.txt", "y\n");
            assert_eq!(state(dir), after);
        },
    );
}

const REPO: &str = "FERRIS_IDEA_UNDO_REPO";

/// Not a test of its own: the process the next test kills.
#[test]
fn killed_child() {
    let Some(dir) = std::env::var_os(REPO) else {
        return;
    };
    let number = |name: &str| std::env::var(name).unwrap().parse::<u64>().unwrap();
    let (id, mut left) = (number("ENTRY"), number("STEPS"));
    let redo = number("REDO") == 1;
    let mut watch = |_| {
        if left == 0 {
            std::process::abort();
        }
        left -= 1;
    };
    repo(Path::new(&dir))
        .undo_watched(id, redo, false, &mut watch)
        .unwrap();
}

/// Kills an undo or redo of `id` before its step `steps`; `false` when it ended first.
fn kill(dir: &Path, id: u64, redo: bool, steps: usize) -> bool {
    let (mut cmd, home) = again(module_path!(), "killed_child");
    cmd.env(REPO, dir)
        .env("ENTRY", id.to_string())
        .env("REDO", u8::from(redo).to_string())
        .env("STEPS", steps.to_string());
    let killed = !cmd.output().unwrap().status.success();
    std::fs::remove_dir_all(home).unwrap();
    killed
}

#[test]
fn a_killed_undo_is_finished_or_taken_back() {
    isolated(
        module_path!(),
        "a_killed_undo_is_finished_or_taken_back",
        |dir| {
            two_branches(dir);
            commit(dir, "more.txt", "1\n");
            let before = state(dir);
            repo(dir).switch_branch("topic", false).unwrap();
            let after = state(dir);
            let mut kills = 0;
            while kill(dir, 2, false, kills) {
                let entry = repo(dir).journal().unwrap().pop().unwrap();
                assert_eq!((entry.state, entry.of), (EntryState::Started, Some(2)));
                assert!(refused(repo(dir).undo(1, false)).contains("entry 2 was interrupted"));
                if kills % 3 == 0 {
                    // What someone typed in between is never written over.
                    write(dir, "crlf.txt", "typed");
                    stays(dir, 2, "crlf.txt changed since");
                    let text = if state(dir).index == before.index {
                        "1\r\n2\n3\r\n"
                    } else {
                        "1\n2\r\n3"
                    };
                    write(dir, "crlf.txt", text);
                }
                // Finished in the same direction, or taken back; also after a second kill.
                if kills % 2 == 0 {
                    assert!(repo(dir).undo(2, false).unwrap().resumed);
                    assert_eq!(state(dir), before, "undo after {kills} steps");
                    kill(dir, 2, true, kills);
                }
                assert!(repo(dir).redo(2, false).unwrap().resumed);
                assert_eq!(state(dir), after, "redo after {kills} steps");
                kills += 1;
            }
            assert_eq!(state(dir), before);
            assert!(kills > 12, "{kills}");

            // The same for a commit.
            repo(dir).redo(2, false).unwrap();
            commit(dir, "more.txt", "2\n");
            let (after, id) = (state(dir), last(dir));
            for steps in 0..2 {
                assert!(kill(dir, id, false, steps));
                repo(dir).redo(id, false).unwrap();
                assert_eq!(state(dir), after);
            }
        },
    );
}

#[test]
fn an_undo_belongs_to_its_worktree() {
    isolated(module_path!(), "an_undo_belongs_to_its_worktree", |dir| {
        two_branches(dir);
        let other = dir.with_file_name("other");
        git(
            dir,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "side",
                &other.to_string_lossy(),
            ],
        );
        let before = state(&other);
        repo(&other).switch_branch("topic", false).unwrap();
        stays(dir, 1, "made in another worktree (worktrees/other)");
        there_and_back(&other, &before, &state(&other));
        // The branch is moved in one worktree while the other has it checked out.
        repo(&other).undo(1, false).unwrap();
        commit(&other, "a.txt", "1\n");
        git(&other, &["checkout", "-q", "--detach"]);
        git(dir, &["checkout", "-q", "side"]);
        git(&other, &["symbolic-ref", "HEAD", "refs/heads/side"]);
        stays(&other, last(dir), "checked out in another worktree");
        assert_eq!(git_bytes(&other, &["show", "side:a.txt"]), b"1\n");
        commit(dir, "b.txt", "1\n");
        assert_eq!(last(dir), last(&other));
        stays(&other, last(dir), "made in the main working tree");
    });
}

fn rev(dir: &Path) -> String {
    git(dir, &["rev-parse", "main"])
}

pub(crate) fn agent(dir: &Path, name: &str, session: Option<&str>) -> Repo {
    let mut repo = repo(dir);
    repo.set_actor(Actor {
        agent: Some(name.into()),
        session: session.map(str::to_owned),
        ..Default::default()
    });
    repo
}

#[test]
fn an_agent_takes_back_only_its_own_newest_unpushed_work() {
    isolated(
        module_path!(),
        "an_agent_takes_back_only_its_own_newest_unpushed_work",
        |dir| {
            let paths = ["a.txt".to_owned()];
            let commit_as = |who: &Repo, text: &str| {
                write(dir, "a.txt", text);
                who.commit("change", &paths, false).unwrap();
            };
            let me = || agent(dir, "Claude Code", Some("s1"));
            commit(dir, "a.txt", "1\n");
            commit_as(&me(), "2\n");
            commit_as(&me(), "3\n");
            let state_before = state(dir);
            assert_eq!(me().next_entry(false).unwrap(), Some(3));

            // Its own newest commit, unpushed: the right to change is enough, both ways.
            let dry = me().undo(3, true).unwrap();
            assert_eq!((dry.needs_history, dry.leaves.len()), (None, 1));
            me().undo_granted(3, false, false).unwrap();
            me().undo_granted(2, false, false).unwrap();
            assert_eq!(me().next_entry(false).unwrap(), None);
            assert_eq!(me().next_entry(true).unwrap(), Some(2));
            me().undo_granted(2, true, false).unwrap();
            me().undo_granted(3, true, false).unwrap();
            assert_eq!(state(dir), state_before);

            // Never what a person, another agent, or another session did; also not when all
            // rights are given.
            for (who, by) in [
                (agent(dir, "Claude Code", Some("s2")), "another session"),
                (agent(dir, "Claude Code", None), "another session"),
                (agent(dir, "Codex", Some("s1")), "another agent"),
            ] {
                assert!(refused(who.undo_granted(3, false, true)).contains(by));
                assert!(who.journal_rows(9).unwrap()[0].refused.is_some());
            }
            assert!(refused(me().undo_granted(1, false, true)).contains("by a person"));
            // Who does not know its own session cannot prove an entry is its own.
            commit_as(&agent(dir, "Codex", None), "4\n");
            let id = last(dir);
            let nameless = agent(dir, "Codex", None);
            assert!(refused(nameless.undo_granted(id, false, true)).contains("another"));
            // A person may, of course.
            repo(dir).undo(id, false).unwrap();

            // A pushed commit that would leave its branch: also when only an older one is.
            git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
            let pushed = rev(dir);
            let report = me().undo(3, true).unwrap();
            assert_eq!(report.pushed_in.as_deref(), Some("origin/main"));
            let m = refused(me().undo_granted(3, false, false));
            assert!(m.contains("origin/main contains a commit"), "{m}");
            assert_eq!(rev(dir), pushed);
            me().undo_granted(3, false, true).unwrap();
            me().undo_granted(3, true, false).unwrap();
            git(dir, &["update-ref", "-d", "refs/remotes/origin/main"]);

            // Its own older entry on a reference a newer one of its own moved as well.
            me().create_branch("side", None).unwrap();
            let created = last(dir);
            git(dir, &["branch", "-qD", "side"]);
            me().create_branch("side", None).unwrap();
            let m = refused(me().undo_granted(created, false, false));
            assert!(m.contains("is newer on the same reference"), "{m}");

            // Deleting a branch once more is a deletion.
            me().delete_branch("side").unwrap();
            let id = last(dir);
            me().undo_granted(id, false, false).unwrap();
            let m = refused(me().undo_granted(id, true, false));
            assert!(m.contains("it deletes a branch"), "{m}");
            me().undo_granted(id, true, true).unwrap();
        },
    );
}
