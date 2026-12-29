//! Reading and writing the Git index; every reader and writer of this crate goes through here.
//!
//! `gix` keeps a copy of the index per open repository and reads it again only when the file's
//! time is later. Two writes within one tick of the clock (up to 4 ms on Linux) leave that copy
//! old, so nothing here uses it: [`Repo::index_now`] reads the file (`SPEC-0035` behaviour 8).
//!
//! A commit and a switch change the index under `index.lock` from before their first write
//! ([`Repo::hold_index`], `SPEC-0034` behaviour 10). While it is held no hook and no `git` program
//! may run on this index: it would wait for the lock or refuse.
//!
//! Single entries change with compare and swap (`SPEC-0389` behaviours 15 and 21):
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

/// The index as it is under `index.lock`, which goes with the value.
pub(crate) struct HeldIndex {
    /// The entries to change; [`Repo::write_index`] writes them.
    pub(crate) file: gix::index::File,
    path: PathBuf,
    lock: Scratch,
    /// The second in which the index was written; a file changed since then may look unchanged.
    written: i64,
}

/// A file that goes when the value does.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        // Empty once the file was moved away.
        if !self.0.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

impl Scratch {
    /// Moves a lock file onto `file`, the file it guards, and gives the lock up: a lock of this
    /// name belongs to another process from then on and is not removed.
    pub(crate) fn replace(mut self, file: &Path) -> Result<(), GitError> {
        std::fs::rename(&self.0, file).map_err(git)?;
        #[cfg(test)]
        tests::somebody_locks(&self.0);
        self.0.clear();
        Ok(())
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

    /// The index as it is on disk now, without entries before the first `git add`.
    pub(crate) fn index_now(&self) -> Result<gix::worktree::Index, GitError> {
        let index = self.fresh_index()?.unwrap_or_else(|| self.no_index());
        Ok(gix::worktree::Index::new(index.into()))
    }

    fn no_index(&self) -> gix::index::File {
        let state = gix::index::State::new(self.repo.object_hash());
        gix::index::File::from_state(state, self.repo.index_path())
    }

    /// Takes `index.lock` and reads the index, to change it without losing what another program
    /// writes. Refused while another Git process keeps the lock.
    pub(crate) fn hold_index(&self) -> Result<HeldIndex, GitError> {
        let path = std::path::absolute(self.git_dir().join("index")).map_err(git)?;
        let lock = lock_index(&path)?;
        let read = self.fresh_index()?;
        Ok(HeldIndex {
            written: read.as_ref().map_or(0, |i| i.timestamp().unix_seconds()),
            file: read.unwrap_or_else(|| self.no_index()),
            path,
            lock,
        })
    }

    /// Replaces the index by the changed entries and frees the lock.
    pub(crate) fn write_index(&self, mut held: HeldIndex) -> Result<(), GitError> {
        held.file.sort_entries();
        // The cached trees no longer match; Git rebuilds them on demand.
        held.file.remove_tree();
        self.distrust_young_entries(&mut held);
        let out = std::fs::File::options().write(true).open(&held.lock.0);
        let mut out = std::io::BufWriter::new(out.map_err(git)?);
        held.file
            .write_to(&mut out, Default::default())
            .map_err(git)?;
        // Closed before it is moved, which Windows needs.
        drop(out.into_inner().map_err(git)?);
        held.lock.replace(&held.path)
    }

    /// Git compares times in whole seconds, so a file changed to other text of the same length
    /// within the second of its entry looks unchanged. While the index is no younger than the file
    /// every reader compares the text; the new index is younger, so an entry that does not match
    /// gets the length 0, as Git does it, and shows as changed from then on.
    fn distrust_young_entries(&self, held: &mut HeldIndex) {
        use gix::index::entry::{Mode, Stage};
        let Some(root) = self.workdir() else { return };
        for (entry, path) in held.file.entries_mut_with_paths() {
            if i64::from(entry.stat.mtime.secs) < held.written
                || entry.stage() != Stage::Unconflicted
                || !matches!(
                    entry.mode,
                    Mode::FILE | Mode::FILE_EXECUTABLE | Mode::SYMLINK
                )
            {
                continue;
            }
            let path = path.to_string();
            let now = gix::index::fs::Metadata::from_path_no_follow(&root.join(&path))
                .ok()
                .and_then(|m| gix::index::entry::Stat::from_fs(&m).ok());
            let looks_unchanged = now.is_some_and(|now| {
                now.mtime.secs == entry.stat.mtime.secs && now.size == entry.stat.size
            });
            if looks_unchanged && !self.has_object(&path, entry.mode, entry.id) {
                entry.stat.size = 0;
            }
        }
    }

    /// Whether the working file `path` is what `id` stores; not when it cannot be told.
    fn has_object(&self, path: &str, mode: gix::index::entry::Mode, id: gix::ObjectId) -> bool {
        let is = |bytes: &[u8]| {
            gix::objs::compute_hash(id.kind(), gix::object::Kind::Blob, bytes)
                .is_ok_and(|now| now == id)
        };
        let Ok(Some((_, bytes))) = self.work_file(path) else {
            return false;
        };
        is(&bytes)
            || mode != gix::index::entry::Mode::SYMLINK
                && self.as_stored(path, &bytes).is_ok_and(|b| is(&b))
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
                return lock.replace(&index);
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::Scratch;
    use crate::Repo;

    thread_local! {
        static WAITS: Cell<bool> = const { Cell::new(false) };
    }

    /// Stands for another Git process that waits for the lock and takes it once it is free.
    pub(super) fn somebody_locks(lock: &Path) {
        if WAITS.replace(false) {
            std::fs::File::create_new(lock).unwrap();
        }
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("ferris-idea-lock-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn repo(dir: &Path) -> Repo {
        let made = Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir)
            .status();
        assert!(made.unwrap().success());
        Repo::discover(dir).unwrap()
    }

    // SPEC-0035 AK-9: the lock another process took right after ours was given up stays.
    #[test]
    fn a_lock_taken_after_the_index_was_written_stays() {
        let dir = Folder::new("index");
        let repo = repo(&dir.0);
        let lock = repo.git_dir().join("index.lock");
        let entry = (0o100_644, repo.repo.write_blob(b"text").unwrap().detach());
        let swap = || repo.swap_index(&|_| Ok(()), &[("a.txt".into(), Some(entry))]);
        let write = || repo.write_index(repo.hold_index()?);
        for change in [&swap as &dyn Fn() -> Result<(), crate::GitError>, &write] {
            WAITS.set(true);
            change().unwrap();
            assert!(lock.exists(), "their lock stays");
            std::fs::remove_file(&lock).unwrap();
            change().unwrap();
            assert!(!lock.exists(), "our own lock goes");
        }
        assert_eq!(repo.index_now().unwrap().entries().len(), 1);
    }

    // SPEC-0035 AK-9: a lock that could not become the file goes.
    #[test]
    fn a_lock_goes_when_the_file_cannot_be_replaced() {
        let dir = Folder::new("failed");
        let lock = Scratch(dir.0.join("file.lock"));
        std::fs::write(&lock.0, "").unwrap();
        std::fs::create_dir_all(dir.0.join("file/inside")).unwrap();
        assert!(lock.replace(&dir.0.join("file")).is_err());
        assert!(!dir.0.join("file.lock").exists());
    }
}
