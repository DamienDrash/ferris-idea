//! `SPEC-0348` v7 behaviour 48, AK-21: an agent's commits in its own Git folder, taken checked.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::*;
use crate::agent_worktree::{WORKTREES_DIR, create, list, remove};

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        set_writable(&self.0.join(".git"), true);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Git for the test, without the user's or the system's settings, with `env` added.
fn run(dir: &Path, args: &[&str], env: &[(String, OsString)]) -> Option<String> {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// A repository with one commit and the agent worktree `name` with the agent's own Git folder;
/// `None` when Git is not available.
fn setup(tag: &str, name: &str) -> Option<(TempDir, PathBuf, OwnGit)> {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-own-git-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = TempDir(dir.canonicalize().unwrap());
    run(&dir.0, &["init", "-q", "-b", "main"], &[]).or_else(|| {
        eprintln!("skipped: no git");
        None
    })?;
    std::fs::write(dir.0.join("README"), "one\n").unwrap();
    run(&dir.0, &["add", "."], &[]).unwrap();
    run(&dir.0, &["commit", "-q", "-m", "one"], &[]).unwrap();
    create(&dir.0, name, None).unwrap();
    let own = prepare(&dir.0, name).unwrap();
    let wt = dir.0.join(WORKTREES_DIR).join(name);
    Some((dir, wt, own))
}

/// Makes a folder tree read only (or writable again), as the sandbox makes the Git folder.
fn set_writable(path: &Path, writable: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return;
        };
        if meta.file_type().is_symlink() {
            return;
        }
        if meta.is_dir() && writable {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
        }
        if meta.is_dir() {
            for e in std::fs::read_dir(path).into_iter().flatten().flatten() {
                set_writable(&e.path(), writable);
            }
        }
        let mode = match (meta.is_dir(), writable) {
            (true, true) => 0o755,
            (true, false) => 0o555,
            (false, true) => 0o644,
            (false, false) => 0o444,
        };
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, writable);
}

/// The agent commits `file` in its worktree with the environment the host gives it.
fn agent_commits(wt: &Path, own: &OwnGit, file: &str) -> String {
    std::fs::write(wt.join(file), format!("{file}\n")).unwrap();
    run(wt, &["add", file], &own.env()).unwrap();
    run(wt, &["commit", "-q", "-m", file], &own.env()).unwrap();
    run(wt, &["rev-parse", "HEAD"], &own.env()).unwrap()
}

fn branch(root: &Path, name: &str) -> String {
    run(
        root,
        &["rev-parse", &format!("refs/heads/agent/{name}")],
        &[],
    )
    .unwrap()
}

fn has_object(root: &Path, id: &str) -> bool {
    run(root, &["cat-file", "-e", id], &[]).is_some()
}

// SPEC-0348/AK-21 (v7): the agent commits with the repository's Git folder read only, no hook of
// the repository runs, and after taking its commit is on its branch.
#[test]
fn a_commit_in_the_agents_own_git_folder_is_taken_after_checking() {
    let Some((dir, wt, own)) = setup("take", "a-1") else {
        return;
    };
    let root = &dir.0;
    let base = branch(root, "a-1");
    assert!(own.dir.join("objects/info/alternates").is_file());
    assert_eq!(own.alternate, root.join(".git/objects"));
    let marker = root.join("hook-ran");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = root.join(".git/hooks/pre-commit");
        std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // As in the sandbox, nothing of the repository's Git folder is writable (unless the tests
    // run as a user the permissions do not hold for).
    set_writable(&root.join(".git"), false);
    let locked = std::fs::File::create(root.join(".git/probe")).is_err();
    let commit = agent_commits(&wt, &own, "agent.txt");
    set_writable(&root.join(".git"), true);
    assert!(!marker.exists(), "a hook of the repository ran");
    if locked {
        assert!(
            !has_object(root, &commit),
            "the commit went to the repository"
        );
    }
    assert_eq!(branch(root, "a-1"), base);

    let taken = take_commits(root, "a-1")
        .unwrap()
        .expect("a commit to take");
    assert_eq!(
        (taken.from.as_str(), taken.to.as_str()),
        (base.as_str(), commit.as_str())
    );
    assert_eq!(taken.objects, 3, "{taken:?}");
    assert!(taken.words().starts_with("agent/a-1 moved to "));
    assert_eq!(branch(root, "a-1"), commit);
    assert!(has_object(root, &commit));
    let w = list(root)
        .unwrap()
        .into_iter()
        .find(|w| w.name.as_deref() == Some("a-1"))
        .unwrap();
    assert_eq!((w.changed, w.ahead), (Some(0), Some(1)), "{w:?}");
    // Taken once.
    assert_eq!(take_commits(root, "a-1").unwrap(), None);
    // A second start keeps the agent's Git folder.
    assert_eq!(prepare(root, "a-1").unwrap(), own);
    assert_eq!(run(&wt, &["rev-parse", "HEAD"], &[]).unwrap(), commit);
}

/// The loose object file of `id` in the agent's object folder.
fn object_file(own: &OwnGit, id: &str) -> PathBuf {
    own.objects.join(&id[..2]).join(&id[2..])
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(data).unwrap();
    z.finish().unwrap()
}

// SPEC-0348/AK-21 (v7): an object whose content does not match its name, and one that is no
// object at all, refuse the move; the branch stays. A symbolic HEAD takes nothing.
#[test]
fn a_corrupt_object_is_refused_and_the_branch_stays() {
    let Some((dir, wt, own)) = setup("corrupt", "b-1") else {
        return;
    };
    let root = &dir.0;
    let base = branch(root, "b-1");
    agent_commits(&wt, &own, "agent.txt");
    let blob = run(&wt, &["rev-parse", "HEAD:agent.txt"], &own.env()).unwrap();
    let file = object_file(&own, &blob);
    set_writable(&file, true);
    // A valid object of another content under the blob's name.
    std::fs::write(&file, deflate(b"blob 5\0evil\n")).unwrap();
    let err = take_commits(root, "b-1").unwrap_err();
    assert!(
        err.contains("fail the check") || err.contains("incomplete"),
        "{err}"
    );
    assert_eq!(branch(root, "b-1"), base);
    assert!(!has_object(root, &blob));
    // Not an object at all.
    std::fs::write(&file, b"garbage").unwrap();
    let err = take_commits(root, "b-1").unwrap_err();
    assert!(err.contains("cannot be read"), "{err}");
    assert_eq!(branch(root, "b-1"), base);
    // A HEAD the agent pointed at a branch takes nothing.
    std::fs::write(own.dir.join("HEAD"), "ref: refs/heads/agent/b-1\n").unwrap();
    assert_eq!(take_commits(root, "b-1").unwrap(), None);
    std::fs::write(own.dir.join("HEAD"), "../../etc\n").unwrap();
    assert!(take_commits(root, "b-1").is_err());
    assert_eq!(branch(root, "b-1"), base);
}

// SPEC-0348/AK-21 (v7): removing takes the commits first and puts Git's `.git` file back.
#[test]
fn removing_takes_the_commits_and_restores_the_git_file() {
    let Some((dir, wt, own)) = setup("remove", "c-1") else {
        return;
    };
    let root = &dir.0;
    let commit = agent_commits(&wt, &own, "agent.txt");
    let removed = remove(root, "c-1").unwrap();
    assert_eq!(removed.ahead, Some(1));
    assert!(!wt.exists());
    assert_eq!(branch(root, "c-1"), commit);
    assert!(list(root).unwrap().iter().all(|w| !w.ours));
}
