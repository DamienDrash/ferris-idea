//! Where a room's files are kept (`SPEC-0323` v25 behaviours 26, 27, 103): plain, owner-only files,
//! or a keeper of the server's that seals them (`SPEC-0385` behaviours 46a to 46g). This crate does
//! not depend on the identity crate; the server joins the two, as for the audit log.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::reattach::{append_private, lock_private, private_dir, write_private};

/// How every file sealed by the identity crate begins.
const SEALED: &[u8] = b"FIAR";

/// The files of one room. Every error means: nothing was changed.
pub trait RoomFiles: Send + Sync {
    /// Whether the files are encrypted at rest, for `room.status`.
    fn sealed(&self) -> bool;
    /// Whether nothing of the room is on the disk (`SPEC-0323` behaviour 112).
    fn in_memory(&self) -> bool {
        false
    }
    /// `room.json`; `None` when there is no room. Files that belong to a room without it are an
    /// error, never no room.
    fn meta(&self) -> io::Result<Option<Vec<u8>>>;
    /// Writes `room.json` as a whole.
    fn set_meta(&self, text: &str) -> io::Result<()>;
    /// Hands every line of the journal to `each`.
    fn journal(&self, each: &mut dyn FnMut(&[u8])) -> io::Result<()>;
    /// Writes `lines` at the journal's end.
    fn append(&self, lines: &[String]) -> io::Result<()>;
    /// Writes the journal anew with `lines`.
    fn rewrite(&self, lines: &[String]) -> io::Result<()>;
    /// Keeps the content of a deleted file; `id` is its SHA-256 in hex.
    fn keep(&self, id: &str, bytes: &[u8]) -> io::Result<()>;
    /// The kept content `id`.
    fn kept(&self, id: &str) -> io::Result<Option<Vec<u8>>>;
}

/// Opens the files of rooms.
pub trait RoomKeeper: Send + Sync {
    /// The room folder `dir`, whether or not a room is in it yet; looking makes nothing.
    fn open(&self, dir: &Path) -> io::Result<Arc<dyn RoomFiles>>;
}

/// Keeps rooms in plain, owner-only files. A room another server sealed is refused.
pub struct PlainKeeper;

impl RoomKeeper for PlainKeeper {
    fn open(&self, dir: &Path) -> io::Result<Arc<dyn RoomFiles>> {
        let files = PlainFiles::new(dir);
        if dir.exists() {
            files.locked()?;
        }
        Ok(Arc::new(files))
    }
}

/// The plain files of one room.
pub struct PlainFiles {
    dir: PathBuf,
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether `path` begins as a sealed file.
fn is_sealed(path: &Path) -> io::Result<bool> {
    let mut head = [0; SEALED.len()];
    match std::fs::File::open(path).and_then(|mut f| io::Read::read_exact(&mut f, &mut head)) {
        Ok(()) => Ok(head == SEALED),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

impl PlainFiles {
    /// The files in the room folder `dir`.
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// The room's lock, and that its files still are plain: a server that listens may have sealed
    /// them since, and nothing plain is written beside or over them then.
    fn locked(&self) -> io::Result<std::fs::File> {
        let lock = lock_private(&self.path("room.lock"))?;
        for name in ["room.json", "journal.jsonl"] {
            if is_sealed(&self.path(name))? {
                return Err(io::Error::other(format!(
                    "{} is encrypted with the key of the server that listens here, and this process \
                     has no such key",
                    self.path(name).display()
                )));
            }
        }
        Ok(lock)
    }
}

impl RoomFiles for PlainFiles {
    fn sealed(&self) -> bool {
        false
    }

    fn meta(&self) -> io::Result<Option<Vec<u8>>> {
        let text = read(&self.path("room.json"))?;
        let journal = std::fs::metadata(self.path("journal.jsonl")).map_or(0, |m| m.len());
        if text.is_none() && journal > 0 {
            return Err(io::Error::other(format!(
                "{} has a history but no room.json",
                self.dir.display()
            )));
        }
        Ok(text)
    }

    fn set_meta(&self, text: &str) -> io::Result<()> {
        private_dir(&self.dir).map_err(io::Error::other)?;
        let _lock = self.locked()?;
        write_private(&self.path("room.json"), text.as_bytes())
    }

    fn journal(&self, each: &mut dyn FnMut(&[u8])) -> io::Result<()> {
        let text = read(&self.path("journal.jsonl"))?.unwrap_or_default();
        text.split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .for_each(each);
        Ok(())
    }

    fn append(&self, lines: &[String]) -> io::Result<()> {
        let _lock = self.locked()?;
        append_private(&self.path("journal.jsonl"), &lines.join("\n"))
    }

    fn rewrite(&self, lines: &[String]) -> io::Result<()> {
        let _lock = self.locked()?;
        // Each line with its end: the next one appended must not join the last.
        let text: String = lines.iter().flat_map(|l| [l.as_str(), "\n"]).collect();
        write_private(&self.path("journal.jsonl"), text.as_bytes())
    }

    fn keep(&self, id: &str, bytes: &[u8]) -> io::Result<()> {
        let dir = self.path("blobs");
        private_dir(&dir).map_err(io::Error::other)?;
        let _lock = self.locked()?;
        let file = dir.join(id);
        match file.exists() {
            true => Ok(()),
            false => write_private(&file, bytes),
        }
    }

    fn kept(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
        read(&self.path("blobs").join(id))
    }
}
