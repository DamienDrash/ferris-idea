//! Changing entries of the Git index with compare and swap (`SPEC-0389` behaviours 15 and 21).
//!
//! `git update-index` writes a copy, so Git itself keeps the index's extensions and its guard
//! against files changed within the clock's resolution. The copy replaces the index only under
//! `index.lock` and only while the index still has the bytes it was made from.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_core::agent_worktree::NO_HOOKS;

use crate::git::{GitError, Repo, git};

/// Mode bits as Git writes them (`0o100644`, …) and object of a file's index or tree entry.
pub(crate) type Entry = (u32, gix::ObjectId);

/// How long a lock held by another Git process is waited for.
const LOCK_WAIT: Duration = Duration::from_secs(1);

/// A file that goes when the value does.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Repo {
    /// A name for a temporary file inside the Git folder, never in the working tree.
    pub(crate) fn scratch(&self, kind: &str) -> Result<Scratch, GitError> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::path::absolute(self.git_dir())
            .map_err(git)?
            .join("ferris-idea");
        std::fs::create_dir_all(&dir).map_err(git)?;
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Ok(Scratch(
            dir.join(format!("{kind}-{}-{n}.tmp", std::process::id())),
        ))
    }

    /// Runs a local Git command on exactly this repository with `stdin`; returns its output.
    pub(crate) fn plumbing(
        &self,
        args: &[&str],
        env: &[(&str, &OsStr)],
        stdin: &[u8],
    ) -> Result<Vec<u8>, GitError> {
        let mut cmd = crate::remote::git_cmd(self.for_git()?);
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
            cmd.env_remove(name);
        }
        let mut child = cmd
            .args(args)
            .envs(env.iter().copied())
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| GitError::Git(format!("cannot start git: {e}")))?;
        if let Some(mut pipe) = child.stdin.take() {
            // Git that refuses early closes the pipe; its status and message say why.
            let _ = pipe.write_all(stdin);
        }
        let out = child.wait_with_output().map_err(git)?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            let text = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            Err(GitError::Git(text))
        }
    }

    /// The index as it is on disk now, not the copy `gix` keeps; `None` before the first `git add`.
    pub(crate) fn fresh_index(&self) -> Result<Option<gix::index::File>, GitError> {
        if !self.git_dir().join("index").exists() {
            return Ok(None);
        }
        self.repo.open_index().map(Some).map_err(git)
    }

    /// The entry of `path` in `index`; refused while the path has a merge conflict.
    pub(crate) fn entry_in(
        index: Option<&gix::index::File>,
        path: &str,
    ) -> Result<Option<Entry>, GitError> {
        let Some(index) = index else { return Ok(None) };
        let mut found = None;
        for e in index
            .entry_range(path.into())
            .map(|r| &index.entries()[r])
            .unwrap_or_default()
        {
            if e.stage() != gix::index::entry::Stage::Unconflicted {
                return Err(GitError::Rejected(format!(
                    "{path} has a merge conflict: resolve it first"
                )));
            }
            found = Some((e.mode.bits(), e.id));
        }
        Ok(found)
    }

    /// Sets the index entries of `edits` (`None` removes one). `check` sees the index the change
    /// is made from; whatever it refuses, and a lock another process keeps, leaves the index as
    /// it was.
    pub(crate) fn swap_index(
        &self,
        check: &dyn Fn(Option<&gix::index::File>) -> Result<(), GitError>,
        edits: &[(String, Option<Entry>)],
    ) -> Result<(), GitError> {
        let index = std::path::absolute(self.git_dir().join("index")).map_err(git)?;
        let mut input = Vec::new();
        for (path, entry) in edits {
            let (mode, id) =
                entry.unwrap_or_else(|| (0, gix::ObjectId::null(self.repo.object_hash())));
            input.extend_from_slice(format!("{mode:o} {id}\t{path}\0").as_bytes());
        }
        let started = Instant::now();
        loop {
            let before = read_or_none(&index)?;
            let copy = self.scratch("index")?;
            if let Some(bytes) = &before {
                std::fs::write(&copy.0, bytes).map_err(git)?;
                // Git compares file times with the index's own time: a younger copy would hide a
                // change made right after the index was written.
                let time = std::fs::metadata(&index)
                    .and_then(|m| m.modified())
                    .map_err(git)?;
                std::fs::File::options()
                    .write(true)
                    .open(&copy.0)
                    .and_then(|f| f.set_modified(time))
                    .map_err(git)?;
            }
            check(self.fresh_index()?.as_ref())?;
            self.plumbing(
                &[
                    "-c",
                    &format!("core.hooksPath={NO_HOOKS}"),
                    "update-index",
                    "--add",
                    "-z",
                    "--index-info",
                ],
                &[("GIT_INDEX_FILE", copy.0.as_os_str())],
                &input,
            )?;
            let lock = lock_index(&index)?;
            if read_or_none(&index)? == before {
                // Once more where no Git process can come between the answer and the change.
                check(self.fresh_index()?.as_ref())?;
                std::fs::rename(&copy.0, &lock.0).map_err(git)?;
                return std::fs::rename(&lock.0, &index).map_err(git);
            }
            drop(lock);
            if started.elapsed() > LOCK_WAIT * 5 {
                return Err(GitError::Rejected(
                    "another program keeps changing the Git index; nothing was changed".into(),
                ));
            }
        }
    }
}

fn read_or_none(file: &Path) -> Result<Option<Vec<u8>>, GitError> {
    match std::fs::read(file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(git(e)),
    }
}

/// Takes `index.lock` as Git does; the lock goes with the value.
fn lock_index(index: &Path) -> Result<Scratch, GitError> {
    let path = index.with_file_name("index.lock");
    let started = Instant::now();
    loop {
        match std::fs::File::create_new(&path) {
            Ok(_) => return Ok(Scratch(path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if started.elapsed() > LOCK_WAIT {
                    return Err(GitError::Rejected(format!(
                        "another Git process holds the index ({}); nothing was changed",
                        path.display()
                    )));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(git(e)),
        }
    }
}
