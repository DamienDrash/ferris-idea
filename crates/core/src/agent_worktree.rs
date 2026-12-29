//! Agents' own linked Git worktrees (`SPEC-0340` v2 behaviours 27–33, ADR-0014 rule 3, ADR-0023
//! rule 6): made in `.ferris-idea/worktrees/<name>` of the workspace on a new branch
//! `agent/<name>`, listed with what they hold, removed only while they hold no uncommitted work.
//! Git runs without a shell, with fixed arguments and with the repository's hooks switched off,
//! so none of this runs project code.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::verbatim::{for_program, shown};

pub mod integrate;
mod own_git;
pub mod queue;
pub use own_git::{OwnGit, Taken, prepare as prepare_own_git, take_commits};

/// The folder of the agent worktrees, workspace-relative.
pub const WORKTREES_DIR: &str = ".ferris-idea/worktrees";
/// The prefix of an agent worktree's branch.
pub const BRANCH_PREFIX: &str = "agent/";
/// At most this many agent worktrees exist at once (behaviour 28).
pub const MAX_WORKTREES: usize = 32;
/// The longest name of an agent worktree.
const MAX_NAME: usize = 40;

/// The hooks folder Git is pointed at: one that holds no hooks (behaviour 30). Not `/dev/null` on
/// Windows: that is the folder `C:\dev\null`, which any user can make.
pub const NO_HOOKS: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// One worktree of the repository (behaviour 31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Worktree {
    /// The worktree's folder.
    pub path: String,
    /// Its name when it is an agent worktree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The checked-out branch, without `refs/heads/`; none when detached.
    pub branch: Option<String>,
    /// The commit checked out.
    pub head: Option<String>,
    /// Whether it is the repository's main working tree.
    pub main: bool,
    /// Whether Git keeps it locked.
    pub locked: bool,
    /// Whether Git would prune it (its folder is gone).
    pub prunable: bool,
    /// Whether it is an agent worktree made by Ferris IDEA.
    pub ours: bool,
    /// The agent's workspace folder inside it (agent worktrees only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    /// Files modified, staged or untracked (agent worktrees only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<usize>,
    /// Commits its branch has that the workspace's `HEAD` has not (agent worktrees only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ahead: Option<usize>,
}

/// What making an agent worktree writes (behaviours 27 and 28).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The worktree's name.
    pub name: String,
    /// The worktree's folder.
    pub path: String,
    /// The new branch, `agent/<name>`.
    pub branch: String,
    /// The base, resolved to a commit.
    pub base: String,
    /// The agent's workspace folder inside the worktree.
    pub workspace: String,
}

/// Refuses a name that is not lowercase letters, digits and `-`, starting with a letter or digit,
/// at most 40 characters (behaviour 27).
pub fn check_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "`{name}` is not a worktree name: lowercase letters, digits and `-`, not starting with `-`, at most {MAX_NAME} characters"
        ))
    }
}

/// Runs `git` in `dir` with fixed arguments, no shell, no terminal prompt and no hooks; its
/// standard output on success, else its error output.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-c")
        .arg(format!("core.hooksPath={NO_HOOKS}"))
        .arg("-C")
        .arg(for_program(dir))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not be started: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("git {}: {}", args[0], err.trim()))
    }
}

/// A path as text for Git's arguments and files; non-UTF-8 paths are refused. On Windows as Git
/// writes it, `C:/…`: with the prefix `\\?\` Git cannot make a folder.
fn text(path: &Path) -> Result<String, String> {
    let text = for_program(path)
        .into_os_string()
        .into_string()
        .map_err(|_| format!("{} is not valid UTF-8", path.display()))?;
    if cfg!(windows) && !text.starts_with("\\\\?\\") {
        return Ok(text.replace('\\', "/"));
    }
    Ok(text)
}

/// The workspace with links resolved, and the top of its working tree; refused in safe mode,
/// where Git could start programs the repository names (`SPEC-0278` v6 behaviour 5b).
fn locate(workspace: &Path) -> Result<(PathBuf, PathBuf), String> {
    require_trusted(workspace)?;
    find_top(workspace)
}

fn require_trusted(dir: &Path) -> Result<(), String> {
    if crate::trust::allows_project_code(dir) {
        Ok(())
    } else {
        Err(crate::trust::git_refusal(dir))
    }
}

/// [`locate`] whatever the trust: finding the top starts nothing the repository names.
fn find_top(workspace: &Path) -> Result<(PathBuf, PathBuf), String> {
    let ws = workspace
        .canonicalize()
        .map_err(|e| format!("{}: {e}", workspace.display()))?;
    let top = git(&ws, &["rev-parse", "--show-toplevel"])
        .map_err(|_| "the workspace is not in a Git repository".to_owned())?;
    let top = PathBuf::from(top.trim_end_matches(['\n', '\r']));
    let top = top.canonicalize().unwrap_or(top);
    Ok((ws, top))
}

/// The agent worktrees' folder, made and checked to lie inside the workspace (behaviour 29).
fn worktrees_dir(ws: &Path, make: bool) -> Result<PathBuf, String> {
    let dir = ws.join(WORKTREES_DIR);
    if make {
        crate::local_state::refresh_local_state_ignore(ws);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    match dir.canonicalize() {
        Ok(real) if real.starts_with(ws) => Ok(real),
        Ok(real) => Err(format!(
            "{WORKTREES_DIR} leads out of the workspace to {}",
            real.display()
        )),
        // Not made yet: nothing can lie in it.
        Err(_) if !make => Ok(dir),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

/// The agent's workspace inside the worktree `path`: the workspace's place in its working tree.
fn agent_workspace(ws: &Path, top: &Path, path: &Path) -> String {
    match ws.strip_prefix(top) {
        Ok(rel) if !rel.as_os_str().is_empty() => shown(&path.join(rel)),
        _ => shown(path),
    }
}

/// Parses `git worktree list --porcelain`.
fn parse_list(out: &str) -> Vec<Worktree> {
    let mut list: Vec<Worktree> = Vec::new();
    for line in out.lines() {
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if key == "worktree" {
            list.push(Worktree {
                path: value.to_owned(),
                name: None,
                branch: None,
                head: None,
                main: list.is_empty(),
                locked: false,
                prunable: false,
                ours: false,
                workspace: None,
                changed: None,
                ahead: None,
            });
            continue;
        }
        let Some(w) = list.last_mut() else { continue };
        match key {
            "HEAD" => w.head = Some(value.to_owned()),
            "branch" => {
                w.branch = Some(
                    value
                        .strip_prefix("refs/heads/")
                        .unwrap_or(value)
                        .to_owned(),
                );
            }
            "locked" => w.locked = true,
            "prunable" => w.prunable = true,
            _ => {}
        }
    }
    list
}

/// The number of lines of `out` that are not empty.
fn count_lines(out: &str) -> usize {
    out.lines().filter(|l| !l.is_empty()).count()
}

/// How many commits `branch` has that `HEAD` of the workspace has not.
fn ahead_of_head(ws: &Path, branch: &str) -> Option<usize> {
    let range = format!("HEAD..refs/heads/{branch}");
    git(ws, &["rev-list", "--count", &range, "--"])
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The most files and untracked paths [`changes_since`] lists of each.
pub const MAX_CHANGED: usize = 200;

/// The commit `HEAD` of `workspace` names (`SPEC-0375` v2 behaviour 10).
pub fn head(workspace: &Path) -> Result<String, String> {
    git(
        workspace,
        &["rev-parse", "--verify", "--end-of-options", "HEAD^{commit}"],
    )
    .map(|s| s.trim().to_owned())
}

/// The commit agent worktree `name` was made from: the first entry of its branch's log. `None`
/// when Git no longer keeps that entry, or in a project that is not trusted.
pub fn made_from(workspace: &Path, name: &str) -> Option<String> {
    check_name(name).ok()?;
    let (ws, _) = locate(workspace).ok()?;
    let branch = format!("refs/heads/{BRANCH_PREFIX}{name}");
    let log = git(&ws, &["reflog", "show", "--format=%H %gs", &branch, "--"]).ok()?;
    let (commit, what) = log.lines().last()?.split_once(' ')?;
    what.starts_with("branch: Created from")
        .then(|| commit.to_owned())
}

/// One file a worktree changed against a base: lines added and removed, `None` for a binary file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileChange {
    /// The path below the worktree's top, as Git names it.
    pub path: String,
    /// Lines added.
    pub added: Option<u64>,
    /// Lines removed.
    pub removed: Option<u64>,
}

/// What the worktree at `dir` changed against commit `base` (`SPEC-0375` v2 behaviour 13):
/// tracked files, committed or not, with their lines; untracked files by name; its commits since
/// `base`. Never a file's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// Tracked files changed, at most [`MAX_CHANGED`].
    pub files: Vec<FileChange>,
    /// Untracked files, at most [`MAX_CHANGED`].
    pub untracked: Vec<String>,
    /// Commits of its `HEAD` since `base`.
    pub commits: usize,
    /// Files and untracked paths past the limits, counted.
    pub truncated: usize,
}

/// The changes of the worktree at `dir` against `base`, a full commit id.
pub fn changes_since(dir: &Path, base: &str) -> Result<Changes, String> {
    if !(base.len() == 40 || base.len() == 64) || !base.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{base:?} is no full commit id"));
    }
    require_trusted(dir)?;
    let numstat = git(dir, &["diff", "--numstat", "--no-renames", base, "--"])?;
    let mut files: Vec<FileChange> = numstat
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            let (a, r, path) = (parts.next()?, parts.next()?, parts.next()?);
            Some(FileChange {
                path: path.to_owned(),
                added: a.parse().ok(),
                removed: r.parse().ok(),
            })
        })
        .collect();
    let others = git(dir, &["ls-files", "--others", "--exclude-standard"])?;
    let mut untracked: Vec<String> = others
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let truncated =
        files.len().saturating_sub(MAX_CHANGED) + untracked.len().saturating_sub(MAX_CHANGED);
    files.truncate(MAX_CHANGED);
    untracked.truncate(MAX_CHANGED);
    let range = format!("{base}..HEAD");
    let commits = count_lines(&git(dir, &["rev-list", &range, "--"])?);
    Ok(Changes {
        files,
        untracked,
        commits,
        truncated,
    })
}

/// The repository's common Git folder (`git rev-parse --git-common-dir`), resolved.
pub fn common_dir(workspace: &Path) -> Result<PathBuf, String> {
    let (ws, _) = locate(workspace)?;
    let out = git(
        &ws,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    let dir = PathBuf::from(out.trim_end_matches(['\n', '\r']));
    dir.canonicalize()
        .map_err(|e| format!("{}: {e}", dir.display()))
}

/// The Git folder of the linked worktree `wt` in the common folder, checked to point back at
/// `wt`. The worktree's own `.git` file is never trusted: an agent can rewrite it (`SPEC-0348`
/// v6 behaviour 47).
fn admin_dir(ws: &Path, wt: &Path) -> Result<(PathBuf, PathBuf), String> {
    let common = common_dir(ws)?;
    let name = wt
        .file_name()
        .ok_or_else(|| format!("{} has no name", wt.display()))?;
    let admin = common.join("worktrees").join(name);
    let back = std::fs::read_to_string(admin.join("gitdir"))
        .map_err(|e| format!("{}: {e}", admin.display()))?;
    let back = PathBuf::from(back.trim_end_matches(['\n', '\r']));
    let back = back.canonicalize().unwrap_or(back);
    if back != wt.join(".git") {
        return Err(format!(
            "the Git folder of {} does not belong to it",
            wt.display()
        ));
    }
    Ok((admin, common))
}

/// The files modified, staged or untracked in the agent worktree `wt` (behaviour 31). Git is
/// pointed at the worktree's Git folder in the main repository instead of finding it through the
/// worktree's `.git` file, and runs no file system monitor and no submodule, so nothing an agent
/// wrote in its worktree makes this run a program (`SPEC-0348` v6 behaviour 47).
fn changed_files(ws: &Path, wt: &Path) -> Result<usize, String> {
    let (admin, common) = admin_dir(ws, wt)?;
    let out = Command::new("git")
        .args([
            "-c",
            &format!("core.hooksPath={NO_HOOKS}"),
            "-c",
            "core.fsmonitor=false",
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ])
        .current_dir(for_program(wt))
        .env("GIT_DIR", for_program(&admin))
        .env("GIT_COMMON_DIR", for_program(&common))
        .env("GIT_WORK_TREE", for_program(wt))
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not be started: {e}"))?;
    if out.status.success() {
        Ok(count_lines(&String::from_utf8_lossy(&out.stdout)))
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Whether the workspace lies in a Git repository.
pub fn in_repository(workspace: &Path) -> bool {
    find_top(workspace).is_ok()
}

/// Whether the name `name` is taken: its folder or its branch exists (behaviour 28).
pub fn taken(workspace: &Path, name: &str) -> Result<bool, String> {
    check_name(name)?;
    let (ws, _) = locate(workspace)?;
    let dir = worktrees_dir(&ws, false)?;
    if dir.join(name).symlink_metadata().is_ok() {
        return Ok(true);
    }
    let refname = format!("refs/heads/{BRANCH_PREFIX}{name}");
    Ok(git(&ws, &["rev-parse", "--verify", "--quiet", &refname]).is_ok())
}

/// The agent worktree `name`, when it exists with its folder.
pub fn find(workspace: &Path, name: &str) -> Result<Worktree, String> {
    check_name(name)?;
    list(workspace)?
        .into_iter()
        .find(|w| w.ours && w.name.as_deref() == Some(name) && Path::new(&w.path).is_dir())
        .ok_or_else(|| format!("the agent worktree `{name}` is gone"))
}

/// Removes the agent worktree `name` made a moment ago for a start that failed, and its branch;
/// only while nothing was changed or committed in it.
pub fn discard_fresh(workspace: &Path, plan: &Plan) -> Result<(), String> {
    let w = remove(workspace, &plan.name)?;
    if w.head.as_deref() == Some(plan.base.as_str()) {
        let ws = workspace
            .canonicalize()
            .map_err(|e| format!("{}: {e}", workspace.display()))?;
        git(&ws, &["branch", "-D", "--", &plan.branch])?;
    }
    Ok(())
}

/// Every worktree of the workspace's repository, agent worktrees with what they hold
/// (behaviour 31).
pub fn list(workspace: &Path) -> Result<Vec<Worktree>, String> {
    let (ws, top) = locate(workspace)?;
    let dir = worktrees_dir(&ws, false)?;
    let mut list = parse_list(&git(&ws, &["worktree", "list", "--porcelain"])?);
    for w in &mut list {
        let path = PathBuf::from(&w.path);
        let real = path.canonicalize().unwrap_or_else(|_| path.clone());
        let name = real
            .parent()
            .filter(|p| *p == dir)
            .and_then(|_| real.file_name())
            .and_then(|n| n.to_str())
            .filter(|n| check_name(n).is_ok())
            .map(str::to_owned);
        let Some(name) = name else { continue };
        w.ours = !w.main;
        if !w.ours {
            continue;
        }
        w.workspace = Some(agent_workspace(&ws, &top, &real));
        if real.is_dir() {
            w.changed = changed_files(&ws, &real).ok();
        }
        w.ahead = w.branch.as_deref().and_then(|b| ahead_of_head(&ws, b));
        w.name = Some(name);
    }
    Ok(list)
}

/// Checks that an agent worktree `name` can be made from `base` and says what would be written
/// (behaviours 27–29); writes nothing.
pub fn plan_create(workspace: &Path, name: &str, base: Option<&str>) -> Result<Plan, String> {
    check_name(name)?;
    let (ws, top) = locate(workspace)?;
    let dir = worktrees_dir(&ws, false)?;
    let base = base.unwrap_or("HEAD");
    if base.is_empty() || base.starts_with('-') {
        return Err(format!("`{base}` is not a base commit"));
    }
    let spec = format!("{base}^{{commit}}");
    let commit = git(
        &ws,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ],
    )
    .map_err(|_| format!("`{base}` is not a commit of the repository"))?
    .trim()
    .to_owned();
    let path = dir.join(name);
    if path.symlink_metadata().is_ok() {
        return Err(format!("{} exists already", path.display()));
    }
    let branch = format!("{BRANCH_PREFIX}{name}");
    let refname = format!("refs/heads/{branch}");
    if git(&ws, &["rev-parse", "--verify", "--quiet", &refname]).is_ok() {
        return Err(format!("the branch {branch} exists already"));
    }
    let ours = list(&ws)?.iter().filter(|w| w.ours).count();
    if ours >= MAX_WORKTREES {
        return Err(format!(
            "{ours} agent worktrees exist; remove one first (at most {MAX_WORKTREES})"
        ));
    }
    Ok(Plan {
        name: name.to_owned(),
        workspace: agent_workspace(&ws, &top, &path),
        path: shown(&path),
        branch,
        base: commit,
    })
}

/// Makes the agent worktree `name` from `base` (behaviours 27–30), checked as by [`plan_create`]
/// again right before Git runs.
pub fn create(workspace: &Path, name: &str, base: Option<&str>) -> Result<Plan, String> {
    let ws = workspace
        .canonicalize()
        .map_err(|e| format!("{}: {e}", workspace.display()))?;
    // Make the folder (and the ignore entry) first, so the check sees where it really leads.
    worktrees_dir(&ws, true)?;
    let plan = plan_create(&ws, name, base)?;
    let path = PathBuf::from(&plan.path);
    git(
        &ws,
        &[
            "worktree",
            "add",
            "-b",
            &plan.branch,
            "--",
            &text(&path)?,
            &plan.base,
        ],
    )?;
    Ok(plan)
}

/// Checks that the agent worktree `name` can be removed and returns it (behaviour 32); writes
/// nothing.
pub fn plan_remove(workspace: &Path, name: &str) -> Result<Worktree, String> {
    check_name(name)?;
    let w = list(workspace)?
        .into_iter()
        .find(|w| w.ours && w.name.as_deref() == Some(name))
        .ok_or_else(|| format!("`{name}` is not an agent worktree of this workspace"))?;
    if w.locked {
        return Err(format!("the worktree {name} is locked"));
    }
    match w.changed {
        Some(0) => Ok(w),
        Some(n) => Err(format!(
            "the worktree {name} has {n} changed files; commit or discard them first"
        )),
        None => Err(format!("the state of the worktree {name} cannot be read")),
    }
}

/// Removes the agent worktree `name` (behaviour 32); its branch stays. The commits a hosted
/// agent made in its own Git folder are taken first, and Git's `.git` file is put back
/// (`SPEC-0348` v7 behaviour 48).
pub fn remove(workspace: &Path, name: &str) -> Result<Worktree, String> {
    check_name(name)?;
    let (ws, _) = locate(workspace)?;
    let own = own_git::has_own_git(&worktrees_dir(&ws, false)?.join(name));
    if own {
        take_commits(&ws, name)
            .map_err(|e| format!("the commits in the worktree {name} cannot be taken: {e}"))?;
    }
    let w = plan_remove(&ws, name)?;
    if own {
        let wt = PathBuf::from(&w.path);
        let wt = wt.canonicalize().unwrap_or(wt);
        let (admin, _) = admin_dir(&ws, &wt)?;
        own_git::restore_git_file(&wt, &admin)?;
    }
    // `--force` skips Git's own check, which runs `git status` through the worktree's `.git`
    // file an agent can rewrite; the check above did it safely (`SPEC-0348` v6 behaviour 47).
    git(&ws, &["worktree", "remove", "--force", "--", &w.path])?;
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "ferris-idea-agent-worktree-{tag}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir.canonicalize().unwrap())
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Runs `git` for the test's set-up without the user's or the system's settings.
    fn setup_git(dir: &Path, args: &[&str]) -> bool {
        Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// A repository with one commit; `None` when Git is not available.
    fn repo(tag: &str) -> Option<TempDir> {
        let dir = TempDir::new(tag);
        if !setup_git(&dir.0, &["init", "-q"]) {
            eprintln!("skipped: no git");
            return None;
        }
        std::fs::create_dir_all(dir.0.join("app")).unwrap();
        std::fs::write(dir.0.join("app/main.py"), "print(1)\n").unwrap();
        assert!(setup_git(&dir.0, &["add", "."]));
        assert!(setup_git(&dir.0, &["commit", "-q", "-m", "one"]));
        Some(dir)
    }

    // SPEC-0340/AK-7 (v2): names are checked before anything else.
    #[test]
    fn names_are_plain() {
        assert!(check_name("fix-login-2").is_ok());
        for bad in [
            "",
            "-x",
            "Fix",
            "a/b",
            "../x",
            "a.b",
            "a b",
            &"x".repeat(41),
        ] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    // SPEC-0340/AK-7 (v2): made on its own branch without running hooks, listed with what it
    // holds, removed only when clean, its branch kept.
    #[test]
    fn made_listed_and_removed() {
        let Some(dir) = repo("cycle") else { return };
        let root = &dir.0;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let hook = root.join(".git/hooks/post-checkout");
            std::fs::write(
                &hook,
                "#!/bin/sh\ntouch \"$GIT_DIR/../hook-ran\"\ntouch hook-ran\n",
            )
            .unwrap();
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // The dry run writes nothing.
        let plan = plan_create(root, "fix-1", None).unwrap();
        assert_eq!(plan.branch, "agent/fix-1");
        assert!(!root.join(WORKTREES_DIR).exists());
        assert!(plan_create(root, "fix-1", Some("--orphan")).is_err());
        assert!(plan_create(root, "fix-1", Some("no-such-commit")).is_err());

        let made = create(root, "fix-1", None).unwrap();
        let path = PathBuf::from(&made.path);
        assert!(path.join("app/main.py").is_file());
        assert!(!path.join("hook-ran").exists(), "the hook ran");
        assert!(!root.join("hook-ran").exists(), "the hook ran");
        let ignore = std::fs::read_to_string(root.join(".ferris-idea/.gitignore")).unwrap();
        assert!(ignore.lines().any(|l| l == "worktrees/"), "{ignore}");
        // The name is taken now.
        assert!(plan_create(root, "fix-1", None).is_err());

        std::fs::write(path.join("app/new.py"), "x = 1\n").unwrap();
        assert!(setup_git(&path, &["add", "."]));
        assert!(setup_git(&path, &["commit", "-q", "-m", "agent"]));
        std::fs::write(path.join("app/main.py"), "print(2)\n").unwrap();
        let listed = list(root).unwrap();
        assert!(listed[0].main && !listed[0].ours);
        let w = listed.iter().find(|w| w.ours).unwrap();
        assert_eq!(w.name.as_deref(), Some("fix-1"));
        assert_eq!(w.branch.as_deref(), Some("agent/fix-1"));
        assert_eq!(w.workspace.as_deref(), Some(made.path.as_str()));
        assert_eq!(w.changed, Some(1));
        assert_eq!(w.ahead, Some(1));

        // A changed file, the main working tree and unknown names are refused.
        assert!(
            plan_remove(root, "fix-1")
                .unwrap_err()
                .contains("1 changed")
        );
        assert!(plan_remove(root, "other").is_err());
        assert!(plan_remove(root, "../x").is_err());
        std::fs::write(path.join("app/main.py"), "print(1)\n").unwrap();
        let removed = remove(root, "fix-1").unwrap();
        assert_eq!(removed.ahead, Some(1));
        assert!(!path.exists());
        assert!(setup_git(
            root,
            &["rev-parse", "--verify", "--quiet", "refs/heads/agent/fix-1"]
        ));
        assert!(list(root).unwrap().iter().all(|w| !w.ours));
    }

    // SPEC-0348/AK-20 (v6): a `.git` file the agent rewrote in its worktree, pointing at a Git
    // folder of its own with a file system monitor, makes neither listing nor removing run it.
    #[cfg(unix)]
    #[test]
    fn a_rewritten_git_file_in_the_worktree_runs_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let Some(dir) = repo("evil") else { return };
        let root = &dir.0;
        let made = create(root, "evil", None).unwrap();
        let wt = PathBuf::from(&made.path);
        let marker = root.join("monitor-ran");
        let fake = wt.join("fake-git");
        assert!(setup_git(&wt, &["init", "-q", "--bare", "fake-git"]));
        let monitor = wt.join("monitor.sh");
        std::fs::write(
            &monitor,
            format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(&monitor, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = fake.join("config");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text = text.replace("bare = true", "bare = false");
        text.push_str(&format!("[core]\n\tfsmonitor = {}\n", monitor.display()));
        std::fs::write(&config, text).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", fake.display())).unwrap();

        let listed = list(root).unwrap();
        let w = listed.iter().find(|w| w.ours).unwrap();
        // The agent's files, counted through the worktree's real Git folder.
        assert!(w.changed.is_some_and(|n| n >= 3), "{w:?}");
        assert!(!marker.exists(), "the agent's file system monitor ran");
        assert!(plan_remove(root, "evil").is_err());
        assert!(!marker.exists(), "the agent's file system monitor ran");
        // Git finding its folder through the `.git` file would have run it.
        setup_git(&wt, &["status", "--porcelain"]);
        assert!(marker.exists(), "the test's monitor is not one Git runs");
    }

    // SPEC-0340/AK-7 (v2): a workspace inside the repository gets the same folder inside the
    // worktree.
    #[test]
    fn a_workspace_inside_the_repository_keeps_its_place() {
        let Some(dir) = repo("sub") else { return };
        let ws = dir.0.join("app");
        let made = create(&ws, "sub", None).unwrap();
        assert!(
            made.path
                .starts_with(&*ws.join(WORKTREES_DIR).to_string_lossy())
        );
        assert_eq!(
            made.workspace,
            Path::new(&made.path).join("app").to_string_lossy()
        );
        assert!(Path::new(&made.workspace).join("main.py").is_file());
    }

    // SPEC-0340/AK-7 (v2): a worktrees folder that leads out of the workspace is refused.
    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_workspace_is_refused() {
        let Some(dir) = repo("link") else { return };
        let outside = TempDir::new("link-outside");
        std::fs::create_dir_all(dir.0.join(".ferris-idea")).unwrap();
        std::os::unix::fs::symlink(&outside.0, dir.0.join(WORKTREES_DIR)).unwrap();
        let err = create(&dir.0, "out", None).unwrap_err();
        assert!(err.contains("leads out of the workspace"), "{err}");
        assert_eq!(std::fs::read_dir(&outside.0).unwrap().count(), 0);
    }

    #[test]
    fn outside_a_repository_nothing_is_made() {
        let dir = TempDir::new("norepo");
        let err = plan_create(&dir.0, "x", None).unwrap_err();
        assert!(
            err.contains("not in a Git repository") || err.contains("could not"),
            "{err}"
        );
    }
}
