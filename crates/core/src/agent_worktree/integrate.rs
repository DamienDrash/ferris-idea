//! Integrating an agent's branch into the workspace (`SPEC-0365` v2 behaviours 11–16): Git merges
//! `agent/<name>` with the workspace's `HEAD` in memory (`git merge-tree --write-tree`), so no
//! working tree, index or reference changes, and the files the merge changes come back with their
//! text at `HEAD` and in the merged tree, for a change set a person reviews and applies. Git runs
//! without a shell, hooks, file system monitor or terminal prompt.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;

use super::{BRANCH_PREFIX, NO_HOOKS, check_name, locate};
use crate::verbatim::for_program;

/// At most this many files are integrated at once (a change set's limit).
pub const MAX_FILES: usize = 500;
/// At most this many bytes of text per file (a change set's limit).
pub const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;

/// One file the merge changes, workspace-relative and `/`-separated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IntegratedFile {
    /// The path, relative to the workspace.
    pub path: String,
    /// Its text at `HEAD`; `None` when the branch adds it.
    #[serde(skip)]
    pub before: Option<String>,
    /// Its text after the merge; `None` when the branch deletes it.
    #[serde(skip)]
    pub after: Option<String>,
}

/// What integrating an agent's branch would change (behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Integration {
    /// `agent/<name>`.
    pub branch: String,
    /// The workspace's `HEAD` commit.
    pub head: String,
    /// The branch's commit.
    pub tip: String,
    /// The merged tree.
    pub tree: String,
    /// The files the merge changes.
    pub files: Vec<IntegratedFile>,
}

/// Runs `git` in `dir` as [`super::git`] does; the exit code and both outputs, raw.
fn run(dir: &Path, args: &[&str]) -> Result<(i32, Vec<u8>, String), String> {
    let out = Command::new("git")
        .args(["-c", &format!("core.hooksPath={NO_HOOKS}")])
        .args(["-c", "core.fsmonitor=false"])
        .arg("-C")
        .arg(for_program(dir))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not be started: {e}"))?;
    let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Ok((out.status.code().unwrap_or(-1), out.stdout, err))
}

/// The standard output of a `git` step that must succeed.
fn ok(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    match run(dir, args)? {
        (0, out, _) => Ok(out),
        (_, _, err) => Err(format!("git {}: {err}", args[0])),
    }
}

/// A commit's name from `rev-parse`.
fn commit(dir: &Path, rev: &str) -> Result<String, String> {
    let spec = format!("{rev}^{{commit}}");
    let out = ok(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ],
    )?;
    Ok(String::from_utf8_lossy(&out).trim().to_owned())
}

/// The text of `path` in `tree`, refused when it is not UTF-8 text of at most 2 MiB.
fn blob(dir: &Path, tree: &str, path: &str) -> Result<String, String> {
    let out = ok(dir, &["cat-file", "blob", &format!("{tree}:{path}")])?;
    if out.len() > MAX_TEXT_BYTES {
        return Err(format!(
            "{path} is larger than 2 MiB; a change set holds less"
        ));
    }
    if out.contains(&0) {
        return Err(format!(
            "{path} is not a text file; a change set holds text only"
        ));
    }
    String::from_utf8(out)
        .map_err(|_| format!("{path} is not UTF-8 text; a change set holds text only"))
}

/// What merging `agent/<name>` into the workspace's `HEAD` changes (behaviours 12–13), without
/// changing the working tree, the index or a reference. Refused when the branch is missing, has
/// nothing `HEAD` lacks, conflicts with `HEAD` (naming the files), or changes a file outside the
/// workspace folder, a file that is not text, a link or more than 500 files.
pub fn plan(workspace: &Path, name: &str) -> Result<Integration, String> {
    check_name(name)?;
    let (ws, top) = locate(workspace)?;
    let branch = format!("{BRANCH_PREFIX}{name}");
    let tip = commit(&ws, &format!("refs/heads/{branch}"))
        .map_err(|_| format!("there is no branch {branch}"))?;
    let head = commit(&ws, "HEAD").map_err(|_| "the workspace has no commit yet".to_owned())?;
    let ahead = ok(
        &ws,
        &["rev-list", "--count", &format!("{head}..{tip}"), "--"],
    )?;
    if String::from_utf8_lossy(&ahead).trim() == "0" {
        return Err(format!(
            "{branch} has no commit that HEAD lacks; nothing to integrate"
        ));
    }
    let (code, out, err) = run(
        &ws,
        &[
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            "-z",
            &head,
            &tip,
        ],
    )?;
    let fields: Vec<String> = out
        .split(|b| *b == 0)
        .filter(|f| !f.is_empty())
        .map(|f| String::from_utf8_lossy(f).into_owned())
        .collect();
    match code {
        0 => {}
        1 => {
            let mut files: Vec<&str> = fields.iter().skip(1).map(String::as_str).collect();
            files.dedup();
            return Err(format!(
                "{branch} conflicts with HEAD in {}; nothing to integrate until the agent merges HEAD",
                files.join(", ")
            ));
        }
        _ => return Err(format!("git merge-tree: {err}")),
    }
    let tree = fields
        .first()
        .cloned()
        .ok_or("git merge-tree gave no tree")?;
    let prefix = match ws.strip_prefix(&top) {
        Ok(rel) if !rel.as_os_str().is_empty() => {
            format!("{}/", rel.to_string_lossy().replace('\\', "/"))
        }
        _ => String::new(),
    };
    let diff = ok(
        &ws,
        &[
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--raw",
            "--no-abbrev",
            &head,
            &tree,
            "--",
        ],
    )?;
    let mut files = Vec::new();
    let mut outside = Vec::new();
    let mut parts = diff.split(|b| *b == 0).filter(|f| !f.is_empty());
    while let (Some(meta), Some(path)) = (parts.next(), parts.next()) {
        let meta = String::from_utf8_lossy(meta);
        let path =
            String::from_utf8(path.to_vec()).map_err(|_| "a path is not UTF-8".to_owned())?;
        // `:<old mode> <new mode> <old id> <new id> <status>`
        let fields: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        let (old_mode, new_mode) = (fields.first().copied(), fields.get(1).copied());
        let text_mode = |m: Option<&str>| matches!(m, Some("000000" | "100644" | "100755"));
        if !text_mode(old_mode) || !text_mode(new_mode) {
            return Err(format!(
                "{path} is a link or a submodule; a change set holds text files only"
            ));
        }
        let Some(rel) = path.strip_prefix(&prefix) else {
            outside.push(path);
            continue;
        };
        let before = (old_mode != Some("000000"))
            .then(|| blob(&ws, &head, &path))
            .transpose()?;
        let after = (new_mode != Some("000000"))
            .then(|| blob(&ws, &tree, &path))
            .transpose()?;
        files.push(IntegratedFile {
            path: rel.to_owned(),
            before,
            after,
        });
        if files.len() > MAX_FILES {
            return Err(format!(
                "{branch} changes more than {MAX_FILES} files; a change set holds fewer"
            ));
        }
    }
    if !outside.is_empty() {
        return Err(format!(
            "{branch} changes files outside the workspace folder ({}); integrate it from the repository's top folder",
            outside.join(", ")
        ));
    }
    if files.is_empty() {
        return Err(format!(
            "merging {branch} changes no file; nothing to integrate"
        ));
    }
    Ok(Integration {
        branch,
        head,
        tip,
        tree,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(std::path::PathBuf);

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Runs `git` for the test's set-up without the user's or the system's settings.
    fn git_in(dir: &Path, args: &[&str]) {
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
    }

    /// A repository with `a.txt` and `b.txt` committed, and the branch `agent/w` with a change of
    /// `a.txt`, a new `c.txt` and `b.txt` deleted.
    fn repo(tag: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-integrate-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = TempDir(dir.canonicalize().unwrap());
        let root = dir.0.as_path();
        git_in(root, &["init", "-q", "-b", "main"]);
        std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(root.join("b.txt"), "gone\n").unwrap();
        git_in(root, &["add", "."]);
        git_in(root, &["commit", "-q", "-m", "base"]);
        git_in(root, &["switch", "-q", "-c", "agent/w"]);
        std::fs::write(root.join("a.txt"), "one\nTWO\n").unwrap();
        std::fs::write(root.join("c.txt"), "new\n").unwrap();
        git_in(root, &["rm", "-q", "b.txt"]);
        git_in(root, &["add", "."]);
        git_in(root, &["commit", "-q", "-m", "agent"]);
        git_in(root, &["switch", "-q", "main"]);
        dir
    }

    // SPEC-0365/AK-5 (v2): the merge is computed without touching the working tree or `HEAD`.
    #[test]
    fn the_merge_changes_nothing_but_names_the_files() {
        let dir = repo("plan");
        let root = dir.0.as_path();
        let plan = plan(root, "w").unwrap();
        let by: Vec<(&str, Option<&str>, Option<&str>)> = plan
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.before.as_deref(), f.after.as_deref()))
            .collect();
        assert_eq!(
            by,
            vec![
                ("a.txt", Some("one\ntwo\n"), Some("one\nTWO\n")),
                ("b.txt", Some("gone\n"), None),
                ("c.txt", None, Some("new\n")),
            ]
        );
        // Nothing of the working tree or of `main` changed.
        assert_eq!(
            std::fs::read_to_string(root.join("a.txt")).unwrap(),
            "one\ntwo\n"
        );
        assert!(root.join("b.txt").exists() && !root.join("c.txt").exists());
        assert_eq!(commit(root, "HEAD").unwrap(), plan.head);
    }

    // SPEC-0365/AK-5 (v2): a conflict, a missing branch and a merged branch are refused.
    #[test]
    fn a_conflict_a_missing_branch_and_nothing_new_are_refused() {
        let dir = repo("refused");
        let root = dir.0.as_path();
        assert!(plan(root, "x").unwrap_err().contains("no branch agent/x"));
        assert!(plan(root, "../w").is_err());
        std::fs::write(root.join("a.txt"), "one\nzwei\n").unwrap();
        git_in(root, &["commit", "-q", "-am", "main changes a"]);
        let e = plan(root, "w").unwrap_err();
        assert!(e.contains("conflicts with HEAD in a.txt"), "{e}");
        git_in(
            root,
            &["merge", "-q", "-s", "ours", "agent/w", "-m", "taken"],
        );
        assert!(
            plan(root, "w")
                .unwrap_err()
                .contains("nothing to integrate")
        );
    }
}
