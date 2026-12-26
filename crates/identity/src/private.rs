//! Owner-only files and folders (ADR-0036 D3, `SPEC-0385` behaviour 31): modes 0600 and 0700 on
//! Unix, an owner-only access list on Windows, refused elsewhere; links are never followed. Files
//! are replaced by writing a new file and renaming it into place.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// A change of the disk or the key store is about to happen. In tests the process can "die" here:
/// nothing later has an effect, so whatever is on the disk then is what a kill leaves.
pub(crate) fn step() -> io::Result<()> {
    #[cfg(test)]
    crash::step()?;
    Ok(())
}

/// Writes `bytes`; a death here leaves half of them.
fn write(f: &mut File, bytes: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    if let Err(e) = crash::step() {
        let _ = f.write_all(&bytes[..bytes.len() / 2]);
        return Err(e);
    }
    f.write_all(bytes)
}

/// The end of the name of an unfinished copy (`.<name>.<16 hex digits>.tmp`).
fn unfinished(name: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|n| n.strip_suffix(".tmp"))
        .and_then(|n| n.rsplit_once('.'))
        .is_some_and(|(_, x)| x.len() == 16 && x.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Removes the unfinished copies a crash left in `dir`. Only for the holder of the lock under
/// which the files of `dir` are written.
pub(crate) fn sweep(dir: &Path) -> io::Result<()> {
    for e in list(dir)? {
        if e.file_name().to_str().is_some_and(unfinished) {
            remove(&e.path())?;
        }
    }
    Ok(())
}

/// The entries of `dir`, none when it does not exist; one that cannot be read is an error.
pub(crate) fn list(dir: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::read_dir(dir) {
        Ok(entries) => entries.collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(io::Error::new(e.kind(), format!("{}: {e}", dir.display()))),
    }
}

/// Removes `path`; a missing one is fine.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    step()?;
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Makes renames and removals in `dir` outlive a power loss.
pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(d) = File::open(dir) {
        let _ = sync(&d);
    }
}

/// The file's bytes on the disk itself. Not in this crate's unit tests: they rewrite thousands of
/// files, and what a power loss leaves is not what they look at.
fn sync(f: &File) -> io::Result<()> {
    match cfg!(test) {
        true => Ok(()),
        false => f.sync_all(),
    }
}

fn refuse_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is a symbolic link; it is not followed", path.display()),
        )),
        _ => Ok(()),
    }
}

/// `dir` and its missing parents, owner-only.
pub(crate) fn create_dir_all(dir: &Path) -> io::Result<()> {
    refuse_link(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::create_private_dir_all(dir)
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no owner-only folders here",
        ))
    }
}

fn create_new(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
    }
    #[cfg(windows)]
    {
        ferris_idea_win_acl::create_private_file(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no owner-only files here",
        ))
    }
}

/// Replaces `path` with `bytes`: a new owner-only file beside it, synced, renamed into place.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    refuse_link(path)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    create_dir_all(dir)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let suffix = crate::random::<8>().map_err(|e| io::Error::other(e.to_string()))?;
    let tmp = dir.join(format!(
        ".{name}.{}.tmp",
        data_encoding::HEXLOWER.encode(suffix.as_ref())
    ));
    step()?;
    let mut f = create_new(&tmp)?;
    let written = write(&mut f, bytes).and_then(|_| sync(&f));
    if let Err(e) = written
        .and_then(|_| step())
        .and_then(|_| fs::rename(&tmp, path))
    {
        #[cfg(test)]
        if crash::dead() {
            return Err(e);
        }
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    sync_dir(dir);
    Ok(())
}

/// Opens the existing file `path` for reading and for writing at a place of the caller's.
pub(crate) fn open(path: &Path) -> io::Result<File> {
    refuse_link(path)?;
    OpenOptions::new().read(true).write(true).open(path)
}

/// Writes `bytes` at `end` of `f` and nothing after them. A write that fails is taken back.
pub(crate) fn write_at_end(f: &mut File, end: u64, bytes: &[u8]) -> io::Result<()> {
    use std::io::Seek;
    if f.metadata()?.len() != end {
        step()?;
        f.set_len(end)?;
    }
    f.seek(io::SeekFrom::Start(end))?;
    write(f, bytes).inspect_err(|_| {
        #[cfg(test)]
        if crash::dead() {
            return;
        }
        let _ = f.set_len(end);
    })
}

/// The lock file `path`, made when missing and locked until the answered file is dropped.
pub(crate) fn lock(path: &Path) -> io::Result<File> {
    let f = append(path)?;
    f.lock()?;
    Ok(f)
}

/// Opens `path` for appending, creating it owner-only.
pub(crate) fn append(path: &Path) -> io::Result<File> {
    refuse_link(path)?;
    match create_new(path) {
        Ok(f) => Ok(f),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            // Read too: Windows locks no file that is open for appending alone.
            OpenOptions::new().read(true).append(true).open(path)
        }
        Err(e) => Err(e),
    }
}

/// Called before `f` is read. Windows refuses to read a file that is locked through another handle;
/// in tests Unix does so too, so that every system finds such a read.
pub(crate) fn readable(f: &File) -> io::Result<()> {
    #[cfg(all(test, unix))]
    {
        f.try_lock_shared()?;
        f.unlock()?;
    }
    let _ = f;
    Ok(())
}

/// The bytes of `path`, `None` when it does not exist.
pub(crate) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    refuse_link(path)?;
    #[cfg(test)]
    if let Ok(f) = File::open(path) {
        readable(&f)?;
    }
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    /// SPEC-0385 AK-23: a lock file that is there already is opened for reading too. Windows locks
    /// only a file opened for reading or writing, not one opened for appending alone, so every
    /// record after the first was refused.
    #[test]
    fn an_existing_lock_file_is_opened_for_reading_too() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.lock");
        for _ in 0..2 {
            drop(super::lock(&path).unwrap());
        }
        let mut again = super::append(&path).unwrap();
        assert_eq!(again.read_to_end(&mut Vec::new()).unwrap(), 0);
        std::io::Write::write_all(&mut again, b"added").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"added");
    }
}

/// Deaths of the process for tests, per thread.
#[cfg(test)]
pub(crate) mod crash {
    use std::cell::Cell;
    use std::io;

    thread_local!(static LEFT: Cell<Option<usize>> = const { Cell::new(None) });

    /// Runs `f` and lets it die at its `n`th change (0: before the first); answers what it
    /// returned and whether it died.
    pub(crate) fn at<T>(n: usize, f: impl FnOnce() -> T) -> (T, bool) {
        LEFT.set(Some(n));
        let out = f();
        let died = dead();
        LEFT.set(None);
        (out, died)
    }

    pub(super) fn dead() -> bool {
        LEFT.get() == Some(0)
    }

    pub(super) fn step() -> io::Result<()> {
        match LEFT.get() {
            Some(0) => Err(io::Error::other("the process died here")),
            Some(n) => {
                LEFT.set(Some(n - 1));
                Ok(())
            }
            None => Ok(()),
        }
    }
}
