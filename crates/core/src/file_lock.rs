//! One change at a time of a file that several processes read, change and write whole
//! (`SPEC-0348` v10 behaviour 68, `SPEC-0321` v13 behaviour 19): an advisory lock beside it, with
//! a limit to the wait.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The longest wait for a lock.
pub const LOCK_WAIT: Duration = Duration::from_secs(2);

/// A lock file, its lock let go when this is dropped. Closing the file alone does not do that at
/// once: the lock belongs to the open file, and a program another thread is starting at that moment
/// has a copy of it until it runs (`SPEC-0348` v10.5 behaviour 68a).
#[derive(Debug)]
pub struct Held(File);

impl Drop for Held {
    fn drop(&mut self) {
        // A failure leaves what closing it does; a lock never taken has nothing to let go.
        let _ = self.0.unlock();
    }
}

/// Opens the lock file `at`, owner-only when it makes it.
fn open_lock(at: &Path) -> Result<Held, String> {
    crate::private_fs::open(at, OpenOptions::new().read(true).write(true).create(true))
        .map(Held)
        .map_err(|e| format!("the lock {} cannot be opened: {e}", at.display()))
}

/// Whether `f`, the lock file `at`, could be locked without waiting.
fn try_locked(f: &Held, at: &Path) -> Result<bool, String> {
    match f.0.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) => {
            Err(format!("the lock {} cannot be taken: {e}", at.display()))
        }
    }
}

/// Takes the advisory lock `at`, waiting at most [`LOCK_WAIT`]; it is free again
/// when what this returns is dropped or its process ends. The wait blocks in the system rather than polling
/// (`SPEC-0348` v10.2 behaviour 68a): a helper thread waits, and hands the locked file back, or
/// drops it, and the lock with it, when the wait is over. The lock belongs to the open file, not
/// to the process, so threads of one process take turns by it too and no other lock comes before
/// it: the whole wait is this one (v10.3 behaviour 68).
///
/// The system wakes who waits but does not hand the lock over: a process changing the file back
/// to back took it again before the woken one ran. So whoever wants it first takes the lock
/// `next_at` and keeps it until the file is its own; the process that just changed it stands
/// behind it (v10.4).
///
/// So the lock `next_at` is only ever held by who stands in line (v10.5).
pub fn take(at: &Path, next_at: &Path) -> Result<Held, String> {
    take_opened((open_lock(at)?, at), (open_lock(next_at)?, next_at))
}

/// [`take`] with the files already open.
fn take_opened((f, at): (Held, &Path), (next, next_at): (Held, &Path)) -> Result<Held, String> {
    let is_next = try_locked(&next, next_at)?;
    if is_next && try_locked(&f, at)? {
        return Ok(f);
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("file-lock".into())
        .spawn(move || {
            let turn = if is_next { Ok(()) } else { next.0.lock() };
            let taken = turn.and_then(|()| f.0.lock()).map(|()| f);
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
pub fn beside(file: &Path) -> Result<Held, String> {
    let with = |end: &str| -> PathBuf {
        let mut name = file.file_name().unwrap_or_default().to_os_string();
        name.push(end);
        file.with_file_name(name)
    };
    take(&with(".lock"), &with(".next"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the lock `at` could be had right now.
    fn free(at: &Path) -> bool {
        try_locked(&open_lock(at).unwrap(), at).unwrap()
    }

    /// `SPEC-0348` AK-34 (v10.5 behaviour 68a): a copy of the open files, as a program just being
    /// started by another thread has one, keeps neither lock: not the place in line once the
    /// lock is taken, with or without a wait, and not the lock itself once it is let go.
    #[test]
    fn a_copy_of_the_files_keeps_no_lock() {
        let dir = crate::agent_host::test_folder("ferris-idea-file-lock");
        let (at, next_at) = (dir.join("a.lock"), dir.join("a.next"));
        let opened = || {
            let (f, next) = (open_lock(&at).unwrap(), open_lock(&next_at).unwrap());
            let copies = [f.0.try_clone().unwrap(), next.0.try_clone().unwrap()];
            (f, next, copies)
        };

        let (f, next, _copies) = opened();
        let first = take_opened((f, &at), (next, &next_at)).unwrap();
        assert!(free(&next_at) && !free(&at));

        let (f, next, _more) = opened();
        let second = std::thread::scope(|s| {
            let waiter = s.spawn(|| take_opened((f, &at), (next, &next_at)));
            while free(&next_at) {
                assert!(!waiter.is_finished(), "nobody waits for a held lock");
                std::thread::sleep(Duration::from_millis(1));
            }
            drop(first);
            waiter.join().unwrap().unwrap()
        });
        assert!(free(&next_at) && !free(&at));
        drop(second);
        assert!(free(&at));
        let _ = std::fs::remove_dir_all(dir);
    }
}
