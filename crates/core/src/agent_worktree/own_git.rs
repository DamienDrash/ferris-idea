//! A hosted agent's own Git folder in its worktree and taking its commits (`SPEC-0348` v7
//! behaviour 48, the owner's answer "c" of 2026-12-09): the agent's Git writes objects, the
//! index and a detached `HEAD` only into `<worktree>/.git/`; after each turn Ferris IDEA, outside
//! the sandbox, adds the new objects to the repository through `git unpack-objects --strict`,
//! which computes every object's name from its content, and only then moves `agent/<name>`.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{BRANCH_PREFIX, NO_HOOKS, admin_dir, check_name, locate, worktrees_dir};

/// At most this many new objects are taken after one turn.
pub const MAX_OBJECTS: usize = 20_000;
/// At most this many bytes of new objects are taken after one turn.
pub const MAX_BYTES: u64 = 512 * 1024 * 1024;
/// At most this many files of the agent's object folder are looked at.
const MAX_LISTED: usize = 200_000;

/// The agent's own Git folder in its worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnGit {
    /// `<worktree>/.git`.
    pub dir: PathBuf,
    /// Its object folder, where the agent's Git writes.
    pub objects: PathBuf,
    /// The repository's objects, read only.
    pub alternate: PathBuf,
}

impl OwnGit {
    /// The environment of the agent's process: Git writes into its own object folder, reads the
    /// repository's, runs no hook or file system monitor, and packs nothing.
    pub fn env(&self) -> Vec<(String, OsString)> {
        let mut env = vec![
            (
                "GIT_OBJECT_DIRECTORY".to_owned(),
                self.objects.clone().into(),
            ),
            (
                "GIT_ALTERNATE_OBJECT_DIRECTORIES".into(),
                self.alternate.clone().into(),
            ),
        ];
        let config = [
            ("core.hooksPath", NO_HOOKS),
            ("core.fsmonitor", "false"),
            ("gc.auto", "0"),
            ("maintenance.auto", "false"),
        ];
        env.push((
            "GIT_CONFIG_COUNT".to_owned(),
            config.len().to_string().into(),
        ));
        for (i, (k, v)) in config.iter().enumerate() {
            env.push((format!("GIT_CONFIG_KEY_{i}"), (*k).into()));
            env.push((format!("GIT_CONFIG_VALUE_{i}"), (*v).into()));
        }
        env
    }

    /// Whether `name` is a variable [`OwnGit::env`] sets or one that would point Git elsewhere,
    /// dropped from what the agent's definition passes.
    pub fn replaces(name: &str) -> bool {
        matches!(
            name,
            "GIT_OBJECT_DIRECTORY"
                | "GIT_ALTERNATE_OBJECT_DIRECTORIES"
                | "GIT_DIR"
                | "GIT_WORK_TREE"
                | "GIT_COMMON_DIR"
                | "GIT_INDEX_FILE"
                | "GIT_CONFIG_COUNT"
                | "GIT_CONFIG_PARAMETERS"
        ) || name.starts_with("GIT_CONFIG_KEY_")
            || name.starts_with("GIT_CONFIG_VALUE_")
    }
}

/// The commits taken from the agent's Git folder into its branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// `agent/<name>`.
    pub branch: String,
    /// The commit the branch was at.
    pub from: String,
    /// The agent's commit it is at now.
    pub to: String,
    /// The new objects checked and added to the repository.
    pub objects: usize,
}

impl Taken {
    /// The output entry (behaviour 48).
    pub fn words(&self) -> String {
        format!(
            "{} moved to {} ({} new objects checked and taken)",
            self.branch,
            &self.to[..self.to.len().min(12)],
            self.objects
        )
    }
}

/// The agent worktree `name`: the workspace, its folder, its folder in the repository's Git
/// folder and the common Git folder.
fn worktree(workspace: &Path, name: &str) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    check_name(name)?;
    let (ws, _) = locate(workspace)?;
    let wt = worktrees_dir(&ws, false)?.join(name);
    let wt = wt
        .canonicalize()
        .map_err(|e| format!("the agent worktree `{name}`: {e}"))?;
    let (admin, common) = admin_dir(&ws, &wt)?;
    Ok((wt, admin, common))
}

/// Runs Git on the repository's Git folder with no work tree, no hooks and no file system
/// monitor; `extra` adds variables, `input` goes to its standard input. Its standard output.
fn git_on(
    git_dir: &Path,
    args: &[&str],
    extra: &[(&str, &Path)],
    input: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-c")
        .arg(format!("core.hooksPath={NO_HOOKS}"))
        .args(["-c", "core.fsmonitor=false", "--git-dir"])
        .arg(git_dir)
        .args(args)
        .current_dir(git_dir)
        .env("GIT_TERMINAL_PROMPT", "0");
    for k in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
    ] {
        cmd.env_remove(k);
    }
    for (k, v) in extra {
        cmd.env(k, v);
    }
    cmd.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("git could not be started: {e}"))?;
    let feeder = match (input, child.stdin.take()) {
        (Some(data), Some(mut stdin)) => Some(std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        })),
        _ => None,
    };
    let out = child
        .wait_with_output()
        .map_err(|e| format!("git {}: {e}", args[0]))?;
    if let Some(f) = feeder {
        let _ = f.join();
    }
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        Err(format!("git {}: {}", args[0], first.trim()))
    }
}

fn is_hex(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The bytes of the regular file `path`, not followed through a link, at most `max` of them;
/// the file opened is checked to be the one looked at.
fn read_regular(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let named = || path.display().to_string();
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", named()))?;
    if !meta.file_type().is_file() {
        return Err(format!("{} is not a regular file", named()));
    }
    if meta.len() > max {
        return Err(format!("{} is larger than {max} bytes", named()));
    }
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", named()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let opened = file.metadata().map_err(|e| format!("{}: {e}", named()))?;
        if (opened.dev(), opened.ino()) != (meta.dev(), meta.ino()) {
            return Err(format!("{} changed while it was read", named()));
        }
    }
    let mut data = Vec::new();
    Read::by_ref(&mut file)
        .take(max + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("{}: {e}", named()))?;
    if data.len() as u64 > max {
        return Err(format!("{} is larger than {max} bytes", named()));
    }
    Ok(data)
}

/// Writes a new file; an existing one is an error.
fn write_new(path: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(data))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn path_line(path: &Path) -> Result<Vec<u8>, String> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", path.display()))?;
    Ok(format!("{text}\n").into_bytes())
}

/// Puts the agent's own Git folder in place of the worktree's `.git` file before its process
/// starts (behaviour 48); a folder there already is kept as it is.
pub fn prepare(workspace: &Path, name: &str) -> Result<OwnGit, String> {
    let (wt, admin, common) = worktree(workspace, name)?;
    let dir = wt.join(".git");
    let own = OwnGit {
        objects: dir.join("objects"),
        dir: dir.clone(),
        alternate: common.join("objects"),
    };
    let meta = std::fs::symlink_metadata(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if meta.file_type().is_dir() {
        return Ok(own);
    }
    if !meta.file_type().is_file() {
        return Err(format!(
            "{} is neither Git's file nor the agent's Git folder",
            dir.display()
        ));
    }
    let branch = format!("refs/heads/{BRANCH_PREFIX}{name}");
    let head = git_on(&common, &["rev-parse", "--verify", &branch], &[], None)?;
    let index = match std::fs::symlink_metadata(admin.join("index")) {
        Ok(m) if m.file_type().is_file() => Some(read_regular(&admin.join("index"), MAX_BYTES)?),
        _ => None,
    };
    std::fs::remove_file(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let made = (|| {
        std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        write_new(&dir.join("commondir"), &path_line(&common)?)?;
        write_new(&dir.join("HEAD"), &head)?;
        if let Some(index) = &index {
            write_new(&dir.join("index"), index)?;
        }
        for sub in ["refs", "objects", "objects/info"] {
            std::fs::create_dir(dir.join(sub)).map_err(|e| format!("{sub}: {e}"))?;
        }
        write_new(
            &dir.join("objects/info/alternates"),
            &path_line(&own.alternate)?,
        )
    })();
    if let Err(e) = made {
        let _ = restore_git_file(&wt, &admin);
        return Err(format!("the agent's own Git folder: {e}"));
    }
    Ok(own)
}

/// Puts Git's `.git` file, pointing at `admin`, back in place of the agent's Git folder in the
/// worktree `wt`, removed without following links.
pub(super) fn restore_git_file(wt: &Path, admin: &Path) -> Result<(), String> {
    let dir = wt.join(".git");
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_dir() => std::fs::remove_dir_all(&dir),
        Ok(_) => std::fs::remove_file(&dir),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
    .map_err(|e| format!("{}: {e}", dir.display()))?;
    let admin = admin
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", admin.display()))?;
    write_new(&dir, format!("gitdir: {admin}\n").as_bytes())
}

/// Whether the worktree `wt` holds an agent's own Git folder.
pub(super) fn has_own_git(wt: &Path) -> bool {
    std::fs::symlink_metadata(wt.join(".git")).is_ok_and(|m| m.file_type().is_dir())
}

/// The names of the loose objects in `objects`: regular files with object names in folders of
/// two hex characters; links, packs and anything else are skipped.
fn loose_objects(objects: &Path) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    let Ok(top) = std::fs::read_dir(objects) else {
        return Ok(ids);
    };
    for entry in top.flatten() {
        let fan = entry.file_name();
        let Some(fan) = fan.to_str().filter(|f| f.len() == 2 && is_hex(f)) else {
            continue;
        };
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let Ok(inner) = std::fs::read_dir(entry.path()) else {
            continue;
        };
        for obj in inner.flatten() {
            let rest = obj.file_name();
            let Some(rest) = rest
                .to_str()
                .filter(|r| (r.len() == 38 || r.len() == 62) && is_hex(r))
            else {
                continue;
            };
            if obj.file_type().is_ok_and(|t| t.is_file()) {
                ids.push(format!("{fan}{rest}"));
                if ids.len() > MAX_LISTED {
                    return Err(format!(
                        "the agent's object folder holds more than {MAX_LISTED} objects"
                    ));
                }
            }
        }
    }
    ids.sort();
    Ok(ids)
}

/// A folder of Ferris IDEA's own for the objects being checked, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, String> {
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-agent-objects-{}-{n}-{nanos}",
            std::process::id()
        ));
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Takes the commits the agent made in its own Git folder into `agent/<name>` (behaviour 48):
/// the new objects are added through `git unpack-objects --strict`, the commit is checked to be
/// complete, and the branch moves from the value it had. `None` when there is nothing to take.
pub fn take_commits(workspace: &Path, name: &str) -> Result<Option<Taken>, String> {
    let (wt, admin, common) = worktree(workspace, name)?;
    let own = wt.join(".git");
    if !has_own_git(&wt) {
        return Ok(None);
    }
    let head = read_regular(&own.join("HEAD"), 256)?;
    let head = String::from_utf8_lossy(&head).trim().to_owned();
    if head.starts_with("ref:") {
        return Ok(None);
    }
    if !(head.len() == 40 || head.len() == 64) || !is_hex(&head) {
        return Err("the HEAD of the agent's Git folder is not a commit name".into());
    }
    let branch = format!("{BRANCH_PREFIX}{name}");
    let refname = format!("refs/heads/{branch}");
    let from = git_on(&common, &["rev-parse", "--verify", &refname], &[], None)?;
    let from = String::from_utf8_lossy(&from).trim().to_owned();
    if from == head {
        return Ok(None);
    }
    let ids = loose_objects(&own.join("objects"))?;
    let missing = if ids.is_empty() {
        Vec::new()
    } else {
        let answer = git_on(
            &common,
            &["cat-file", "--batch-check=%(objectname) %(objecttype)"],
            &[],
            Some(ids.join("\n").into_bytes()),
        )?;
        String::from_utf8_lossy(&answer)
            .lines()
            .filter_map(|l| l.strip_suffix(" missing"))
            .filter(|id| ids.binary_search(&id.to_string()).is_ok())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    if missing.len() > MAX_OBJECTS {
        return Err(format!(
            "{} new objects, more than the {MAX_OBJECTS} taken after one turn",
            missing.len()
        ));
    }
    if !missing.is_empty() {
        let scratch = Scratch::new()?;
        let objects = scratch.0.join("objects");
        let mut bytes = 0u64;
        for id in &missing {
            let (fan, rest) = id.split_at(2);
            let data = read_regular(&own.join("objects").join(fan).join(rest), MAX_BYTES)?;
            bytes += data.len() as u64;
            if bytes > MAX_BYTES {
                return Err(format!(
                    "the new objects are larger than the {MAX_BYTES} bytes taken after one turn"
                ));
            }
            std::fs::create_dir_all(objects.join(fan)).map_err(|e| format!("{fan}: {e}"))?;
            write_new(&objects.join(fan).join(rest), &data)?;
        }
        // Only the copies: the pack holds no name, so `unpack-objects` computes each one from
        // the content, checks its form and that everything it names exists.
        let pack = git_on(
            &common,
            &["pack-objects", "--stdout", "-q"],
            &[("GIT_OBJECT_DIRECTORY", &objects)],
            Some(missing.join("\n").into_bytes()),
        )
        .map_err(|e| format!("the agent's objects cannot be read: {e}"))?;
        git_on(
            &common,
            &["unpack-objects", "--strict", "-q"],
            &[],
            Some(pack),
        )
        .map_err(|e| format!("the agent's objects fail the check: {e}"))?;
    }
    let kind = git_on(&common, &["cat-file", "-t", &head], &[], None).map_err(|_| {
        format!("the agent's commit {head} is not in the repository after the check")
    })?;
    if String::from_utf8_lossy(&kind).trim() != "commit" {
        return Err(format!("the agent's HEAD {head} is not a commit"));
    }
    git_on(
        &common,
        &[
            "rev-list",
            "--objects",
            "--missing=error",
            &head,
            "--not",
            &from,
            "--",
        ],
        &[],
        None,
    )
    .map_err(|e| format!("the agent's commit is incomplete: {e}"))?;
    let message = format!("agent {name}: commits taken after a turn");
    git_on(
        &common,
        &["update-ref", "-m", &message, &refname, &head, &from],
        &[],
        None,
    )?;
    // The worktree's index in the repository's Git folder follows the branch, so listing counts
    // no committed file as changed (SPEC-0340 behaviour 31).
    git_on(
        &admin,
        &["read-tree", &head],
        &[("GIT_COMMON_DIR", &common)],
        None,
    )?;
    Ok(Some(Taken {
        branch,
        from,
        to: head,
        objects: missing.len(),
    }))
}

#[cfg(test)]
mod tests;
