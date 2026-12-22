//! `SPEC-0381` AK-1–AK-3: the queue's record, the test of the merged state and the reviews.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A repository whose `main` added `main.txt` after the branch `agent/w` left it, and whose
/// branch changed `a.txt`; the workspace's gates file passes only on the merged state.
fn repo(tag: &str) -> TempDir {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-merge-queue-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = TempDir(dir.canonicalize().unwrap());
    let root = dir.0.as_path();
    git_in(root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git_in(root, &["add", "."]);
    git_in(root, &["commit", "-q", "-m", "base"]);
    git_in(root, &["switch", "-q", "-c", "agent/w"]);
    std::fs::write(root.join("a.txt"), "one\nagent\n").unwrap();
    git_in(root, &["commit", "-q", "-am", "agent"]);
    git_in(root, &["switch", "-q", "main"]);
    std::fs::write(root.join("main.txt"), "main\n").unwrap();
    git_in(root, &["add", "."]);
    git_in(root, &["commit", "-q", "-m", "main"]);
    dir
}

/// The workspace's gates: one that passes only where `main.txt` exists and `a.txt` holds the
/// agent's line, i.e. on the merged state.
fn gates(ok: bool) -> Gates {
    let check = if ok {
        "test -f main.txt && grep -q agent a.txt"
    } else {
        "exit 3"
    };
    let text = format!(
        "defaults = false\n\n[[gate]]\nname = \"merged\"\nkind = \"build\"\ncommand = [\"sh\", \"-c\", \"{check}\"]\n"
    );
    let g = check_gates::parse_gates(&text, Vec::new(), &["a.txt".to_owned()]);
    assert!(g.problems.is_empty(), "{:?}", g.problems);
    g
}

/// One gate running `check` with `sh -c`.
fn gate_of(check: &str) -> Gates {
    let text = format!(
        "defaults = false\n\n[[gate]]\nname = \"g\"\nkind = \"build\"\ncommand = [\"sh\", \"-c\", \"{check}\"]\n"
    );
    let g = check_gates::parse_gates(&text, Vec::new(), &["a.txt".to_owned()]);
    assert!(g.problems.is_empty(), "{:?}", g.problems);
    g
}

fn status(root: &Path) -> String {
    format!(
        "{}|{}|{}|{}",
        git_in(root, &["status", "--porcelain"]),
        git_in(root, &["rev-parse", "HEAD"]),
        git_in(root, &["for-each-ref"]),
        git_in(root, &["worktree", "list", "--porcelain"])
    )
}

// SPEC-0381/AK-1: adding, refusing a branch open twice, the bound and room from closed entries.
#[test]
fn entries_are_added_once_and_bounded() {
    let mut q = Queue::default();
    let e = q.add("w", Some("T-1"), "person", 10).unwrap();
    assert_eq!((e.id.as_str(), e.state), ("mq-1", State::Queued));
    assert_eq!(e.branch, "agent/w");
    assert!(
        q.add("w", None, "person", 11)
            .unwrap_err()
            .contains("already")
    );
    assert!(q.add("../x", None, "person", 11).is_err());
    for n in 1..MAX_ENTRIES {
        q.add(&format!("a{n}"), None, "person", 12).unwrap();
    }
    assert!(
        q.add("one-more", None, "p", 13)
            .unwrap_err()
            .contains("are open")
    );
    q.get_mut("mq-1").unwrap().state = State::Withdrawn;
    let e = q.add("one-more", None, "p", 13).unwrap();
    assert_eq!(e.id, format!("mq-{}", MAX_ENTRIES + 1));
    assert_eq!(q.entries.len(), MAX_ENTRIES);
    assert!(q.get("mq-1").is_err());
    // The record is written whole and read back.
    let dir = repo("record");
    save(&dir.0, &q).unwrap();
    assert_eq!(load(&dir.0).unwrap(), q);
    assert!(
        std::fs::read_to_string(dir.0.join(".ferris-idea/.gitignore"))
            .unwrap()
            .contains("merge-queue.json")
    );
}

// SPEC-0381/AK-2: the merged state is tested in a throwaway folder with the workspace's gates;
// nothing of the repository changes; a failing gate fails; a missing branch is refused.
#[test]
fn the_merged_state_is_tested_without_touching_the_repository() {
    let dir = repo("test");
    let root = dir.0.as_path();
    // A temporary folder of this test's own: tests running beside it make theirs elsewhere.
    let temp = TempDir(root.with_extension("temp"));
    std::fs::create_dir_all(&temp.0).unwrap();
    let test = |name: &str, gates: &Gates, now: u64| {
        test_in(&temp.0, root, name, gates, false, false, now)
    };
    let before = status(root);
    let t = test("w", &gates(true), 20).unwrap();
    assert!(t.passed, "{t:?}");
    assert_eq!(t.head, git_in(root, &["rev-parse", "HEAD"]));
    assert_eq!(t.tip, git_in(root, &["rev-parse", "agent/w"]));
    assert_eq!(t.gates[0].status, "passed");
    assert_eq!(status(root), before);
    // The workspace still holds HEAD's text; the agent's line was only in the merged state.
    assert_eq!(
        std::fs::read_to_string(root.join("a.txt")).unwrap(),
        "one\n"
    );
    let failed = test("w", &gates(false), 21).unwrap();
    assert!(!failed.passed);
    assert_eq!(failed.gates[0].status, "failed");
    assert!(test("nope", &gates(true), 22).is_err());
    // Nothing of a test is left behind.
    let left: Vec<_> = std::fs::read_dir(&temp.0)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

// SPEC-0381/AK-3: approvals by another identity only; a request for changes blocks; a new commit
// makes reviews stale and asks for a new test.
#[test]
fn reviews_come_from_another_identity_and_go_stale() {
    let mut q = Queue::default();
    q.add("w", None, "conductor", 1).unwrap();
    assert!(
        q.review("mq-1", "p", Verdict::Approve, None, 2)
            .unwrap_err()
            .contains("not tested")
    );
    let tested = |tip: &str| TestRecord {
        head: "h1".into(),
        tip: tip.into(),
        tree: "t".into(),
        passed: true,
        at: 3,
        gates: Vec::new(),
        sandboxed: true,
    };
    {
        let e = q.get_mut("mq-1").unwrap();
        e.test = Some(tested("c1"));
        e.state = State::Tested;
    }
    let blocked = q.get("mq-1").unwrap().blocked_by(Some("h1"), Some("c1"));
    assert_eq!(
        blocked,
        ["no approval by another identity of the tested commit"]
    );
    for who in ["conductor", "agent/w", "w", "claude/w", "mcp:w"] {
        let e = q
            .review("mq-1", who, Verdict::Approve, None, 4)
            .unwrap_err();
        assert!(e.contains("cannot approve"), "{who}: {e}");
    }
    assert!(
        q.review(
            "mq-1",
            "person",
            Verdict::Approve,
            Some(&"x".repeat(NOTE_CHARS + 1)),
            4
        )
        .is_err()
    );
    q.review("mq-1", "person", Verdict::Approve, Some("looks right"), 5)
        .unwrap();
    assert!(
        q.get("mq-1")
            .unwrap()
            .blocked_by(Some("h1"), Some("c1"))
            .is_empty()
    );
    q.review("mq-1", "reviewer", Verdict::RequestChanges, None, 6)
        .unwrap();
    assert_eq!(
        q.get("mq-1").unwrap().blocked_by(Some("h1"), Some("c1")),
        ["a reviewer requested changes"]
    );
    // The same reviewer approving later replaces their request.
    q.review("mq-1", "reviewer", Verdict::Approve, None, 7)
        .unwrap();
    assert!(
        q.get("mq-1")
            .unwrap()
            .blocked_by(Some("h1"), Some("c1"))
            .is_empty()
    );
    // HEAD or the branch moved: test again; a new test of another commit makes reviews stale.
    let moved = q.get("mq-1").unwrap().blocked_by(Some("h2"), Some("c2"));
    assert_eq!(moved.len(), 2, "{moved:?}");
    q.get_mut("mq-1").unwrap().test = Some(tested("c2"));
    assert_eq!(
        q.get("mq-1").unwrap().blocked_by(Some("h1"), Some("c2")),
        ["no approval by another identity of the tested commit"]
    );
    let e = q.get_mut("mq-1").unwrap();
    e.state = State::Landed;
    assert_eq!(
        q.get("mq-1").unwrap().blocked_by(None, None),
        ["it is landed"]
    );
}

// SPEC-0381/AK-5 (v2): in the sandbox a gate writes inside its throwaway folder only; a write
// outside fails and leaves no file; where the sandbox cannot be applied nothing runs.
#[test]
fn sandboxed_gates_cannot_write_outside_their_folder() {
    let dir = repo("sandbox");
    let root = dir.0.as_path();
    let outside = TempDir(root.with_extension("outside"));
    std::fs::create_dir_all(&outside.0).unwrap();
    let escape = outside.0.canonicalize().unwrap().join("escape.txt");
    let writes_outside = gate_of(&format!("echo x > {}", escape.display()));
    let inside = gate_of("echo ok > inside.txt && grep -q agent a.txt && echo t > $TMPDIR/t");
    if let Err(why) = confine::sandbox(&outside.0, &inside) {
        // No sandbox here (a Linux without the launcher): the test is refused, nothing runs.
        assert_ne!(
            ferris_idea_sandbox::Mechanism::current(),
            ferris_idea_sandbox::Mechanism::MacosSeatbelt,
            "macOS always has a sandbox: {why}"
        );
        let refused = test(root, "w", &writes_outside, false, true, 30).unwrap_err();
        assert!(refused.starts_with("not tested:"), "{refused} ({why})");
        assert!(!escape.exists());
        return;
    }
    let t = test(root, "w", &inside, false, true, 31).unwrap();
    assert!(t.passed && t.sandboxed, "{t:?}");
    let t = test(root, "w", &writes_outside, false, true, 32).unwrap();
    assert!(!t.passed, "{t:?}");
    assert!(
        !escape.exists(),
        "the sandbox let a gate write {}",
        escape.display()
    );
    // The same gate unconfined writes the file: the refusal above was the sandbox's.
    let t = test(root, "w", &writes_outside, false, false, 33).unwrap();
    assert!(t.passed && !t.sandboxed && escape.exists(), "{t:?}");
}

// SPEC-0381/AK-5 (v2): only a workspace the person lists, or one below a listed folder, opts out.
#[test]
fn only_the_persons_own_list_opts_a_workspace_out_of_the_sandbox() {
    let dir = repo("opt-in");
    let root = dir.0.as_path();
    let file = root.with_extension("merge-queue.toml");
    assert!(!confine::unsandboxed(&file, root));
    std::fs::write(&file, "unsandboxed = [\"relative/path\", \"/elsewhere\"]\n").unwrap();
    assert!(!confine::unsandboxed(&file, root));
    let parent = root.parent().unwrap().display().to_string();
    std::fs::write(&file, format!("unsandboxed = [\"{parent}\"]\n")).unwrap();
    assert!(confine::unsandboxed(&file, root));
    std::fs::write(&file, "unsandboxed = true\n").unwrap();
    assert!(!confine::unsandboxed(&file, root));
    std::fs::remove_file(&file).unwrap();
}
