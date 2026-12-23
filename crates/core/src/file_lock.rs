//! One change at a time of a file that several processes read, change and write whole
//! (`SPEC-0348` v10 behaviour 68, `SPEC-0321` v13 behaviour 19): an advisory lock beside it, with
//! a limit to the wait.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The longest wait for a lock.
pub const LOCK_WAIT: Duration = Duration::from_secs(2);

/// Opens the lock file `at`, owner-only when it makes it.
fn open_lock(at: &Path) -> Result<File, String> {
    crate::private_fs::open(at, OpenOptions::new().read(true).write(true).create(true))
        .map_err(|e| format!("the lock {} cannot be opened: {e}", at.display()))
}

/// Whether `f`, the lock file `at`, could be locked without waiting.
fn try_locked(f: &File, at: &Path) -> Result<bool, String> {
    match f.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) => {
            Err(format!("the lock {} cannot be taken: {e}", at.display()))
        }
    }
}

/// Takes the advisory lock `at`, waiting at most [`LOCK_WAIT`]; the system frees it when the
/// returned file is closed or its process ends. The wait blocks in the system rather than polling
/// (`SPEC-0348` v10.2 behaviour 68a): a helper thread waits, and hands the locked file back, or
/// drops it, and the lock with it, when the wait is over. The lock belongs to the open file, not
/// to the process, so threads of one process take turns by it too and no other lock comes before
/// it: the whole wait is this one (v10.3 behaviour 68).
///
/// The system wakes who waits but does not hand the lock over: a process changing the file back
/// to back took it again before the woken one ran. So whoever wants it first takes the lock
/// `next_at` and keeps it until the file is its own; the process that just changed it stands
/// behind it (v10.4).
pub fn take(at: &Path, next_at: &Path) -> Result<File, String> {
    let (f, next) = (open_lock(at)?, open_lock(next_at)?);
    let is_next = try_locked(&next, next_at)?;
    if is_next && try_locked(&f, at)? {
        return Ok(f);
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("file-lock".into())
        .spawn(move || {
            let turn = if is_next { Ok(()) } else { next.lock() };
            let taken = turn.and_then(|()| f.lock()).map(|()| f);
            drop(next);
            // Past the wait no one receives it: the file is dropped and the lock freed.
            let _ = tx.send(taken);
        })
        .map_err(|e| format!("the lock {} cannot be waited for: {e}", at.display()))?;
    match rx.recv_timeout(LOCK_WAIT) {
        Ok(Ok(f)) => Ok(f),
        Ok(Err(e)) => Err(format!("the lock {} cannot be taken: {e}", at.display())),
        Err(_) => Err(format!(
            "the lock {} was not free within {} s",
            at.display(),
            LOCK_WAIT.as_secs()
        )),
    }
}

/// [`take`] for the changes of `file`, by the lock files `<file>.lock` and `<file>.next` beside
/// it; its folder must exist.
pub fn beside(file: &Path) -> Result<File, String> {
    let with = |end: &str| -> PathBuf {
        let mut name = file.file_name().unwrap_or_default().to_os_string();
        name.push(end);
        file.with_file_name(name)
    };
    take(&with(".lock"), &with(".next"))
}
