//! SPEC-0389 AK-1, AK-2, AK-4: single lines in the Git index, checked against `git` itself.

use std::path::Path;

use ferris_idea_vcs::{FileLines, GitError, LineRef, LineSide, Repo, StagedState};

use crate::scratch::{commit_all, git, git_bytes, isolated, write};

fn old(line: usize) -> LineRef {
    let side = LineSide::Old;
    LineRef { side, line }
}

fn new(line: usize) -> LineRef {
    let side = LineSide::New;
    LineRef { side, line }
}

fn state(dir: &Path, path: &str) -> FileLines {
    Repo::discover(dir).unwrap().line_state(path).unwrap()
}

fn stage(dir: &Path, path: &str, lines: &[LineRef]) -> Result<FileLines, GitError> {
    let repo = Repo::discover(dir).unwrap();
    let version = repo.line_state(path).unwrap().version;
    repo.stage_lines(path, lines, &version, false)
}

fn unstage(dir: &Path, path: &str, lines: &[LineRef]) -> Result<FileLines, GitError> {
    let repo = Repo::discover(dir).unwrap();
    let version = repo.line_state(path).unwrap().version;
    repo.unstage_lines(path, lines, &version, false)
}

/// The changed lines `git diff --cached` shows.
fn cached(dir: &Path) -> Vec<String> {
    git(dir, &["diff", "--cached", "-U0", "--no-ext-diff"])
        .lines()
        .skip_while(|l| !l.starts_with("@@"))
        .filter(|l| l.starts_with(['+', '-', '\\']))
        .map(str::to_owned)
        .collect()
}

fn staged_text(dir: &Path, path: &str) -> Vec<u8> {
    git_bytes(dir, &["cat-file", "blob", &format!(":{path}")])
}

fn refusal(r: Result<FileLines, GitError>) -> String {
    match r {
        Err(GitError::Rejected(m)) => m,
        other => panic!("not refused: {other:?}"),
    }
}

/// Everything `git` keeps in the index for all paths.
fn index(dir: &Path) -> String {
    git(dir, &["ls-files", "-s", "-z"])
}

#[test]
fn two_lines_of_a_block_are_staged_and_taken_back() {
    isolated(
        module_path!(),
        "two_lines_of_a_block_are_staged_and_taken_back",
        |dir| {
            write(dir, "a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
            write(dir, "other.txt", "x\n");
            commit_all(dir, "first");
            let text = "1\nB\nC\n4\n5\n6\n7\nnew\n8\nI\n";
            write(dir, "a.txt", text);
            let before = index(dir);
            let seen = state(dir, "a.txt");
            assert_eq!(seen.state, StagedState::None);
            assert_eq!(seen.unstaged.len(), 7);
            assert_eq!(seen.unstaged.last().unwrap().block, 2);

            // A dry run checks and writes nothing.
            let repo = Repo::discover(dir).unwrap();
            repo.stage_lines("a.txt", &[old(2)], &seen.version, true)
                .unwrap();
            assert_eq!(index(dir), before);

            let after = stage(dir, "a.txt", &[old(2), new(2)]).unwrap();
            assert_eq!(cached(dir), ["-2", "+B"]);
            assert_eq!(staged_text(dir, "a.txt"), b"1\nB\n3\n4\n5\n6\n7\n8\n9\n");
            assert_eq!((after.staged.len(), after.unstaged.len()), (2, 5));
            assert_eq!(after.state, StagedState::Partly);
            assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), text);
            let status = Repo::discover(dir).unwrap().status().unwrap();
            assert_eq!(status[0].staged_state(), StagedState::Partly);
            git(dir, &["fsck", "--strict"]);

            // A commit in a terminal takes exactly these lines (AK-2).
            git(dir, &["commit", "-q", "-m", "two lines"]);
            assert_eq!(state(dir, "a.txt").state, StagedState::None);
            assert_eq!(state(dir, "a.txt").unstaged.len(), 5);

            let clean = index(dir);
            stage(dir, "a.txt", &[new(8)]).unwrap();
            assert_eq!(cached(dir), ["+new"]);
            unstage(dir, "a.txt", &[new(8)]).unwrap();
            assert_eq!(index(dir), clean);
            // `git restore --staged` in a terminal is seen at the next reading.
            stage(dir, "a.txt", &[new(8)]).unwrap();
            git(dir, &["restore", "--staged", "a.txt"]);
            assert_eq!(state(dir, "a.txt").state, StagedState::None);

            // Only a line that is changed can be chosen.
            assert!(refusal(stage(dir, "a.txt", &[new(8), new(1)])).contains("line 1 is not"));
            assert!(refusal(stage(dir, "a.txt", &[])).contains("no lines"));
            assert_eq!(index(dir), clean);
        },
    );
}

/// Every choice of up to 6 changed lines, staged and taken back, against what `git` reads.
#[test]
fn every_choice_of_lines_is_what_git_shows() {
    isolated(
        module_path!(),
        "every_choice_of_lines_is_what_git_shows",
        |dir| {
            let cases = [
                ("a\nb\nc\nd\n", "a\nX\nY\nd\nZ\n"),
                ("a\nb", "a\nb\nc\n"),
                ("a\nb\n", "a\nb"),
                ("a\r\nb\r\n", "a\r\nB\r\nc\r\n"),
                ("", "one\ntwo"),
                ("one\ntwo\n", ""),
                ("a\nb\na\nb\n", "b\na\nb\na\n"),
            ];
            for (n, (from, to)) in cases.iter().enumerate() {
                let path = format!("case {n}.txt");
                write(dir, &path, from);
                commit_all(dir, "case");
                write(dir, &path, to);
                let start = index(dir);
                let all: Vec<LineRef> = state(dir, &path).unstaged.iter().map(|l| l.at).collect();
                assert!(all.len() <= 6, "case {n}: {}", all.len());
                for bits in 1..1_u32 << all.len() {
                    let chosen: Vec<LineRef> = (0..all.len())
                        .filter(|i| bits & (1 << i) != 0)
                        .map(|i| all[i])
                        .collect();
                    let done = stage(dir, &path, &chosen).unwrap();
                    // A line added behind a last line without a line break completes that one too, so
                    // fewer lines than all can already make the whole file.
                    let whole = staged_text(dir, &path) == to.as_bytes();
                    assert_eq!(
                        done.state == StagedState::Whole,
                        whole,
                        "case {n} {chosen:?}"
                    );
                    assert!(whole || chosen.len() < all.len(), "case {n} {chosen:?}");
                    if whole {
                        assert_eq!(git(dir, &["diff", "--name-only"]), "");
                    } else if from.ends_with('\n') || from.is_empty() {
                        // Git counts the same lines (a completed last line counts on both sides).
                        let removed = chosen.iter().filter(|l| l.side == LineSide::Old).count();
                        let stat = git(dir, &["diff", "--cached", "--numstat"]);
                        let sum: i64 = {
                            let mut f = stat.split('\t').map(|x| x.parse::<i64>().unwrap_or(0));
                            f.next().unwrap() - f.next().unwrap_or(0)
                        };
                        let added = chosen.len() - removed;
                        assert_eq!(sum, added as i64 - removed as i64, "case {n} {chosen:?}");
                    }
                    // The working file is never touched, and the opposite brings the entry back.
                    assert_eq!(std::fs::read(dir.join(&path)).unwrap(), to.as_bytes());
                    let staged: Vec<LineRef> = done.staged.iter().map(|l| l.at).collect();
                    unstage(dir, &path, &staged).unwrap();
                    assert_eq!(index(dir), start, "case {n} {chosen:?}");
                }
                git(dir, &["checkout", "--", &path]);
            }
        },
    );
}

#[test]
fn line_ends_are_compared_as_git_stores_them() {
    isolated(
        module_path!(),
        "line_ends_are_compared_as_git_stores_them",
        |dir| {
            write(dir, ".gitattributes", "*.txt text eol=crlf\n");
            write(dir, "a.txt", "1\r\n2\r\n3\r\n");
            commit_all(dir, "first");
            write(dir, "a.txt", "1\r\nzwei\r\n3\r\nvier\r\n");
            assert_eq!(state(dir, "a.txt").unstaged.len(), 3);
            stage(dir, "a.txt", &[old(2), new(2)]).unwrap();
            assert_eq!(staged_text(dir, "a.txt"), b"1\nzwei\n3\n");
            let last = stage(dir, "a.txt", &[new(4)]).unwrap();
            assert_eq!(last.state, StagedState::Whole);
            assert_eq!(git(dir, &["diff"]), "");
            // Latin-1 bytes are kept as they are.
            write(dir, "l.dat", b"\xe4\n\xf6\n");
            commit_all(dir, "latin");
            write(dir, "l.dat", b"\xc4\n\xd6\n");
            stage(dir, "l.dat", &[old(2), new(2)]).unwrap();
            assert_eq!(staged_text(dir, "l.dat"), b"\xe4\n\xd6\n");
        },
    );
}

#[test]
fn added_deleted_renamed_and_mode_changed_files() {
    isolated(
        module_path!(),
        "added_deleted_renamed_and_mode_changed_files",
        |dir| {
            for name in ["gone.txt", "from.txt", "run.sh"] {
                write(dir, name, format!("{name}\n1\n2\n3\n4\n5\n"));
            }
            commit_all(dir, "first");
            let clean = index(dir);
            let repo = Repo::discover(dir).unwrap();

            // Deleted: some lines leave the file in the index, all lines are the deletion.
            std::fs::remove_file(dir.join("gone.txt")).unwrap();
            stage(dir, "gone.txt", &[old(1)]).unwrap();
            assert_eq!(cached(dir), ["-gone.txt"]);
            let rest: Vec<LineRef> = (1..=5).map(old).collect();
            let done = stage(dir, "gone.txt", &rest).unwrap();
            assert_eq!(done.state, StagedState::Whole);
            assert_eq!(
                git(dir, &["diff", "--cached", "--name-status"]),
                "D\tgone.txt\n"
            );
            unstage(dir, "gone.txt", &[old(2)]).unwrap();
            assert_eq!(staged_text(dir, "gone.txt"), b"1\n");
            repo.unstage_file("gone.txt", false).unwrap();
            assert_eq!(index(dir), clean);

            // Added: whole first, then line by line until it leaves the index.
            write(dir, "new.txt", "x\ny\n");
            assert!(refusal(stage(dir, "new.txt", &[new(1)])).contains("not in Git yet"));
            assert_eq!(
                repo.stage_file("new.txt", false).unwrap().state,
                StagedState::Whole
            );
            unstage(dir, "new.txt", &[new(1)]).unwrap();
            assert_eq!(staged_text(dir, "new.txt"), b"y\n");
            unstage(dir, "new.txt", &[new(1)]).unwrap();
            assert_eq!(index(dir), clean);

            // Renamed: compared with the old path; unstaged whole, both paths come back.
            git(dir, &["mv", "from.txt", "to.txt"]);
            write(dir, "to.txt", "from.txt\n1\nzwei\n3\n4\n5\nsechs\n");
            stage(dir, "to.txt", &[new(7)]).unwrap();
            assert_eq!(cached(dir), ["+sechs"]);
            let seen = state(dir, "to.txt");
            assert_eq!(seen.renamed_from.as_deref(), Some("from.txt"));
            assert_eq!((seen.staged.len(), seen.state), (1, StagedState::Partly));
            unstage(dir, "to.txt", &[new(7)]).unwrap();
            assert!(git(dir, &["diff", "--cached", "--name-status"]).starts_with("R100"));
            repo.unstage_file("to.txt", false).unwrap();
            assert_eq!(index(dir), clean);

            // A staged line does not take the executable bit along; the whole file does.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                write(dir, "run.sh", "run.sh\n1\n2\n3\n4\n5\n6\n");
                let mode = std::fs::Permissions::from_mode(0o755);
                std::fs::set_permissions(dir.join("run.sh"), mode).unwrap();
                let done = stage(dir, "run.sh", &[new(7)]).unwrap();
                assert!(done.mode_changed && done.unstaged.is_empty());
                assert_eq!(done.state, StagedState::Partly);
                assert!(git(dir, &["ls-files", "-s", "run.sh"]).starts_with("100644"));
                let done = repo.stage_file("run.sh", false).unwrap();
                assert_eq!(done.state, StagedState::Whole);
                assert!(git(dir, &["ls-files", "-s", "run.sh"]).starts_with("100755"));
            }
        },
    );
}

#[test]
fn what_has_no_lines_is_refused_with_its_reason() {
    isolated(
        module_path!(),
        "what_has_no_lines_is_refused_with_its_reason",
        |dir| {
            write(dir, ".gitattributes", "*.lfs filter=lfs\n*.lock -diff\n");
            for name in ["both.txt", "big.txt", "wide.txt", "p.lfs", "a.lock"] {
                write(dir, name, "base\n");
            }
            write(dir, "bin.dat", b"\0\x01");
            commit_all(dir, "first");
            git(dir, &["checkout", "-q", "-b", "side"]);
            write(dir, "both.txt", "side\n");
            commit_all(dir, "side");
            git(dir, &["checkout", "-q", "main"]);
            write(dir, "both.txt", "main\n");
            commit_all(dir, "main");
            let repo = Repo::discover(dir).unwrap();
            assert!(!repo.merge_stopping("side").unwrap().ok);
            write(dir, "bin.dat", b"\0\x02");
            write(dir, "big.txt", "line\n".repeat(20_001));
            write(dir, "wide.txt", "x".repeat(5 * 1024 * 1024 + 1));
            write(dir, "p.lfs", "changed\n");
            write(dir, "a.lock", "changed\n");
            #[cfg(unix)]
            std::os::unix::fs::symlink("big.txt", dir.join("link")).unwrap();
            let before = index(dir);
            let conflict = repo.line_state("both.txt").unwrap_err().to_string();
            assert!(conflict.contains("merge conflict"), "{conflict}");
            assert!(refusal(repo.stage_file("both.txt", false)).contains("merge conflict"));
            for (path, reason) in [
                ("bin.dat", "not a text file"),
                ("a.lock", "not a text file"),
                ("big.txt", "20,000"),
                ("wide.txt", "5 MiB"),
                ("p.lfs", "the filter lfs"),
                #[cfg(unix)]
                ("link", "not in Git yet"),
            ] {
                let why = refusal(stage(dir, path, &[new(1)]));
                assert!(why.contains(reason), "{path}: {why}");
                assert!(state(dir, path).unstaged.is_empty());
            }
            for path in ["../x", "/etc/hosts", ""] {
                assert!(repo.line_state(path).is_err(), "{path}");
            }
            assert_eq!(index(dir), before);
            // Whole, the binary file is staged and taken back.
            repo.stage_file("bin.dat", false).unwrap();
            assert_eq!(staged_text(dir, "bin.dat"), b"\0\x02");
            repo.unstage_file("bin.dat", false).unwrap();
            assert_eq!(index(dir), before);
        },
    );
}

#[test]
fn changes_in_between_and_a_held_lock_are_refused() {
    isolated(
        module_path!(),
        "changes_in_between_and_a_held_lock_are_refused",
        |dir| {
            write(dir, "a.txt", "1\n2\n3\n");
            write(dir, "b.txt", "b\n");
            commit_all(dir, "first");
            write(dir, "a.txt", "1\nzwei\n3\n");
            let repo = Repo::discover(dir).unwrap();
            let seen = repo.line_state("a.txt").unwrap().version;
            let before = index(dir);
            // The file on disk moved on: the same numbers would mean other lines.
            write(dir, "a.txt", "0\n1\nzwei\n3\n");
            let why = refusal(repo.stage_lines("a.txt", &[new(2)], &seen, false));
            assert!(why.contains("changed since"), "{why}");
            assert_eq!(index(dir), before);

            // Another Git process holds the index.
            let seen = repo.line_state("a.txt").unwrap().version;
            std::fs::write(dir.join(".git/index.lock"), "").unwrap();
            let why = refusal(repo.stage_lines("a.txt", &[new(1)], &seen, false));
            assert!(why.contains("index.lock"), "{why}");
            assert!(dir.join(".git/index.lock").exists(), "their lock stays");
            std::fs::remove_file(dir.join(".git/index.lock")).unwrap();
            assert_eq!(index(dir), before);

            // It staged the same file in between.
            git(dir, &["add", "a.txt"]);
            let after = index(dir);
            assert!(
                refusal(repo.stage_lines("a.txt", &[new(1)], &seen, false)).contains("changed")
            );
            assert_eq!(index(dir), after);

            // Many `git add` of other files beside it: neither side loses an entry.
            git(dir, &["reset", "-q"]);
            let there = dir.to_owned();
            let other = std::thread::spawn(move || {
                for n in 0..30 {
                    write(&there, &format!("n{n}"), "n\n");
                    // A lock of ours that Git meets is Git's own refusal; it tries again.
                    while !std::process::Command::new("git")
                        .args(["add", &format!("n{n}")])
                        .current_dir(&there)
                        .stderr(std::process::Stdio::null())
                        .status()
                        .unwrap()
                        .success()
                    {}
                }
            });
            for _ in 0..10 {
                stage(dir, "a.txt", &[new(1)]).unwrap();
                unstage(dir, "a.txt", &[new(1)]).unwrap();
            }
            stage(dir, "a.txt", &[new(1)]).unwrap();
            other.join().unwrap();
            assert_eq!(
                git(dir, &["diff", "--cached", "--name-only"])
                    .lines()
                    .count(),
                31
            );
            assert_eq!(staged_text(dir, "a.txt"), b"0\n1\n2\n3\n");
            let left = std::fs::read_dir(dir.join(".git/ferris-idea")).unwrap();
            assert_eq!(left.count(), 0, "no temporary file stays");
        },
    );
}

#[test]
fn odd_names_and_linked_worktrees() {
    isolated(module_path!(), "odd_names_and_linked_worktrees", |dir| {
        let mut names = vec!["-n", "with space", ":(top)x", "ä/*.txt", "[a]"];
        if cfg!(unix) {
            names.extend(["line\nbreak", "tab\there", "quote\"s"]);
        }
        write(dir, "a", "not this one\n");
        for name in &names {
            write(dir, name, "1\n");
        }
        commit_all(dir, "first");
        let repo = Repo::discover(dir).unwrap();
        write(dir, "a", "nor now\n");
        for name in &names {
            write(dir, name, "1\n2\n3\n");
            stage(dir, name, &[new(2)]).unwrap();
            assert_eq!(cached(dir), ["+2"], "{name:?}");
            repo.stage_file(name, false).unwrap();
            assert_eq!(cached(dir), ["+2", "+3"], "{name:?}");
            repo.unstage_file(name, false).unwrap();
            assert_eq!(cached(dir), Vec::<String>::new(), "{name:?}");
        }

        // A linked worktree has its own index; the main one's stays as it is.
        let linked = dir.with_file_name("linked");
        let at = linked.to_str().unwrap();
        git(dir, &["worktree", "add", "-q", "-b", "side", at]);
        let main = index(dir);
        write(&linked, "with space", "1\n2\n3\n");
        stage(&linked, "with space", &[new(3)]).unwrap();
        assert_eq!(cached(&linked), ["+3"]);
        assert_eq!(index(dir), main);
    });
}
