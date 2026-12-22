//! SPEC-0389 AK-5 (discard), behaviour 17: chosen lines go from the working file and come back.

use std::path::Path;

use ferris_idea_vcs::{EntryState, GitError, JournalAction, LineRef, LineSide, Repo};

use crate::scratch::{again, commit_all, git, git_bytes, isolated, write};

fn repo(dir: &Path) -> Repo {
    Repo::discover(dir).unwrap()
}

/// Added lines as positive, removed ones as negative numbers.
fn refs(chosen: &[i64]) -> Vec<LineRef> {
    let side = |n: &i64| if *n > 0 { LineSide::New } else { LineSide::Old };
    let line = |n: &i64| n.unsigned_abs() as usize;
    let at = |n: &i64| LineRef {
        side: side(n),
        line: line(n),
    };
    chosen.iter().map(at).collect()
}

fn discard(dir: &Path, path: &str, chosen: &[i64]) -> Result<u64, GitError> {
    let version = repo(dir).line_state(path).unwrap().version;
    repo(dir).discard_lines(path, &refs(chosen), &version)
}

fn read(dir: &Path, path: &str) -> Vec<u8> {
    std::fs::read(dir.join(path)).unwrap()
}

fn index(dir: &Path) -> Vec<u8> {
    git_bytes(dir, &["ls-files", "-s", "-z"])
}

/// Discards, compares the file, and takes it back and makes it again, byte for byte.
fn check(dir: &Path, path: &str, chosen: &[i64], expected: &[u8]) {
    let (before, staged) = (read(dir, path), index(dir));
    let id = discard(dir, path, chosen).unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    assert_eq!(text(&read(dir, path)), text(expected), "{chosen:?}");
    let report = repo(dir).undo(id, false).unwrap();
    assert_eq!(report.files, [path]);
    assert_eq!(read(dir, path), before);
    repo(dir).redo(id, false).unwrap();
    assert_eq!(read(dir, path), expected);
    repo(dir).undo(id, false).unwrap();
    assert_eq!((read(dir, path), index(dir)), (before, staged));
}

#[test]
fn chosen_lines_go_and_come_back() {
    isolated(module_path!(), "chosen_lines_go_and_come_back", |dir| {
        let path = "-a dir/ä \"b\".txt";
        write(dir, path, "1\n2\n3\n4\n5\n");
        commit_all(dir, "first");
        // Line 2 is staged as it is; the rest is not.
        write(dir, path, "1\nB\n3\n4\n5\n");
        git(dir, &["add", "-A"]);
        write(dir, path, "1\nB\nC\nnew\n4\nE");
        check(dir, path, &[4], b"1\nB\nC\n4\nE");
        check(dir, path, &[3, -3], b"1\nB\n3\nnew\n4\nE");
        check(dir, path, &[6, -5], b"1\nB\nC\nnew\n4\n5\n");
        check(dir, path, &[-5], b"1\nB\nC\nnew\n4\n5\nE");
        check(dir, path, &[3, 4, 6, -3, -5], b"1\nB\n3\n4\n5\n");
        let entry = repo(dir).journal().unwrap().remove(0);
        assert_eq!(entry.action, JournalAction::Discard);
        assert!(entry.refs.is_empty() && entry.before == entry.after);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |m| std::fs::Permissions::from_mode(m);
            std::fs::set_permissions(dir.join(path), mode(0o750)).unwrap();
            check(dir, path, &[4], b"1\nB\nC\n4\nE");
            let now = std::fs::metadata(dir.join(path)).unwrap().permissions();
            assert_eq!(now.mode() & 0o777, 0o750);
        }
    });
}

#[test]
fn line_ends_of_the_file_stay() {
    isolated(module_path!(), "line_ends_of_the_file_stay", |dir| {
        git(dir, &["config", "core.autocrlf", "false"]);
        write(dir, "a.txt", "1\r\n2\n3\r\n");
        commit_all(dir, "first");
        // Git stores these bytes as they are.
        write(dir, "a.txt", "1\nX\n3\r\nY\r\n");
        check(dir, "a.txt", &[1, -1], b"1\r\nX\n3\r\nY\r\n");
        check(dir, "a.txt", &[2, -2, 4], b"1\n2\n3\r\n");
        // And these it converts: a line that comes back gets the line end of the file.
        git(dir, &["config", "core.autocrlf", "true"]);
        write(dir, "b.txt", "1\r\n2\r\n3\r\n");
        commit_all(dir, "second");
        assert_eq!(git(dir, &["show", ":b.txt"]), "1\n2\n3\n");
        write(dir, "b.txt", "1\r\nX\r\nnew\r\n");
        check(dir, "b.txt", &[2, -2], b"1\r\n2\r\nnew\r\n");
        check(dir, "b.txt", &[2, 3, -2, -3], b"1\r\n2\r\n3\r\n");
        assert_eq!(repo(dir).line_state("b.txt").unwrap().refused, None);
    });
}

#[test]
fn a_discard_is_refused_when_it_would_not_be_exact() {
    isolated(
        module_path!(),
        "a_discard_is_refused_when_it_would_not_be_exact",
        |dir| {
            write(dir, "a.txt", "1\n2\n");
            write(dir, "gone.txt", "1\n");
            write(dir, "binary", [0, 1]);
            commit_all(dir, "first");
            write(dir, "a.txt", "1\nX\n");
            write(dir, "binary", [0, 2]);
            write(dir, "new.txt", "mine\n");
            std::fs::remove_file(dir.join("gone.txt")).unwrap();
            let refused = |r: Result<u64, GitError>, reason: &str| match r {
                Err(GitError::Rejected(m)) => assert!(m.contains(reason), "{m}"),
                other => panic!("{other:?}"),
            };
            refused(discard(dir, "gone.txt", &[-1]), "is deleted");
            refused(discard(dir, "new.txt", &[1]), "not in Git yet");
            refused(discard(dir, "binary", &[1]), "binary");
            refused(discard(dir, "a.txt", &[1]), "line 1 is not a");
            // The file changed since its lines were read.
            let version = repo(dir).line_state("a.txt").unwrap().version;
            write(dir, "a.txt", "1\ntyped\n");
            let r = repo(dir).discard_lines("a.txt", &refs(&[2]), &version);
            refused(r, "changed since");
            assert_eq!(read(dir, "a.txt"), b"1\ntyped\n");
            assert!(repo(dir).journal().unwrap().is_empty());

            // Later changes of the file keep the undo from writing over them.
            let id = discard(dir, "a.txt", &[2, -2]).unwrap();
            write(dir, "a.txt", "1\n2\nlater\n");
            assert!(repo(dir).undo(id, false).is_err());
            assert_eq!(read(dir, "a.txt"), b"1\n2\nlater\n");
        },
    );
}

const REPO: &str = "FERRIS_IDEA_DISCARD_REPO";

/// Not a test of its own: the process the next test kills between the note and the file.
#[test]
fn killed_child() {
    let Some(dir) = std::env::var_os(REPO) else {
        return;
    };
    let dir = Path::new(&dir);
    let version = repo(dir).line_state("a.txt").unwrap().version;
    let discard = repo(dir)
        .begin_discard("a.txt", &refs(&[2, -2]), &version)
        .unwrap();
    if std::env::var_os("WRITTEN").is_some() {
        std::fs::write(dir.join("a.txt"), &discard.text).unwrap();
    }
    std::process::abort();
}

#[test]
fn a_killed_discard_loses_nothing() {
    isolated(module_path!(), "a_killed_discard_loses_nothing", |dir| {
        write(dir, "a.txt", "1\n2\n");
        commit_all(dir, "first");
        write(dir, "a.txt", "1\nmine\n");
        for (id, written) in [(1, false), (3, true)] {
            let (mut cmd, home) = again(module_path!(), "killed_child");
            cmd.env(REPO, dir);
            if written {
                cmd.env("WRITTEN", "1");
            }
            assert!(!cmd.output().unwrap().status.success());
            std::fs::remove_dir_all(home).unwrap();
            let entry = repo(dir).journal().unwrap().pop().unwrap();
            assert_eq!((entry.id, entry.state), (id, EntryState::Started));
            // Nothing else is discarded or undone before this one is settled.
            let r = discard(dir, "a.txt", &[2]);
            if !written {
                assert!(r.unwrap_err().to_string().contains("interrupted halfway"));
            }
            assert_eq!(repo(dir).next_entry(false).unwrap(), Some(id));
            repo(dir).undo(id, false).unwrap();
            assert_eq!(read(dir, "a.txt"), b"1\nmine\n");
            let all = repo(dir).journal().unwrap();
            assert!(all.iter().all(|e| e.state == EntryState::Done));
        }
    });
}
