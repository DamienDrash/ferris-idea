//! The files of project rooms sealed at rest (`SPEC-0385` behaviours 46a to 46g). `crates/session`
//! keeps the room, this module its files: `room.json`, the journal, the deleted files kept for
//! undo. The server joins the two. Every write takes the room's lock, so several processes and the
//! upkeep of the keys can work on one room.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use data_encoding::HEXLOWER;
use zeroize::Zeroizing;

use crate::log::{self, Log};
use crate::{IdentityError, KeyRing, at_rest, io, private, random};

/// Where rooms lie in a state folder; `selfhost` keeps its own below `audit/`.
const PLACES: [&str; 2] = ["rooms", "audit/rooms"];
const META: &str = "room.json";
const JOURNAL: &str = "journal.jsonl";
const NAMES: &str = "names";
const KEPT: &str = "kept";
const LOCK: &str = "room.lock";
/// The deleted files of a plain room, each named by the hash of its content.
const PLAIN: &str = "blobs";

type NamesKey = Zeroizing<[u8; 32]>;

/// The folders that hold the rooms of the state folder `state`.
pub fn places(state: &Path) -> Vec<PathBuf> {
    PLACES.iter().map(|p| state.join(p)).collect()
}

fn is_hex(name: &str, len: usize) -> bool {
    name.len() == len
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The room folders in `places`.
fn folders(places: &[PathBuf]) -> Result<Vec<PathBuf>, IdentityError> {
    let mut out = Vec::new();
    for place in places {
        for e in private::list(place).map_err(io)? {
            let room = e.file_name().to_str().is_some_and(|n| is_hex(n, 32));
            if room && e.file_type().map_err(io)?.is_dir() {
                out.push(e.path());
            }
        }
    }
    out.sort();
    Ok(out)
}

fn lock(dir: &Path) -> Result<File, IdentityError> {
    private::lock(&dir.join(LOCK)).map_err(io)
}

/// Hands every sealed file of the rooms in `places` to `f`, each room under its lock and after the
/// unfinished copies of a crash are gone.
pub(crate) fn each_sealed(
    places: &[PathBuf],
    f: &mut dyn FnMut(&Path) -> Result<(), IdentityError>,
) -> Result<(), IdentityError> {
    for dir in folders(places)? {
        let _lock = lock(&dir)?;
        let kept = dir.join(KEPT);
        for d in [&dir, &kept] {
            private::sweep(d).map_err(io)?;
        }
        let mut files: Vec<PathBuf> = [META, JOURNAL, NAMES].map(|n| dir.join(n)).into();
        for e in private::list(&kept).map_err(io)? {
            files.push(e.path());
        }
        for file in files.iter().filter(|f| f.exists()) {
            match at_rest::kek_of(file) {
                Ok(Some(_)) => f(file)?,
                // Without its header no key opens it: its room is refused, the others go on.
                Ok(None) | Err(IdentityError::Corrupt(_)) => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(())
}

fn refused(dir: &Path, what: &str) -> IdentityError {
    IdentityError::Refused(format!(
        "the room in {}: {what}; nothing was changed. Restored from an older backup, or removed on \
         purpose? The owner accepts that with `ferris-idea serve --accept-room <project folder>`",
        dir.display()
    ))
}

/// What [`Rooms::accept`] finds in a room folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// Plain files although the room was sealed before.
    Plain,
    /// No room although there was a sealed one.
    Missing,
    /// Nothing the owner has to accept.
    Nothing,
}

/// The rooms of a state folder under the server's keys.
#[derive(Clone)]
pub struct Rooms {
    places: Vec<PathBuf>,
    keys: KeyRing,
}

impl Rooms {
    /// The rooms of the state folder `state`.
    pub fn new(state: &Path, keys: KeyRing) -> Self {
        Self {
            places: places(state),
            keys,
        }
    }

    /// The room folder `dir`, whether or not a room is in it yet; a plain room is taken over first
    /// (behaviour 46c). A room that was sealed and is plain or gone is refused (46d).
    pub fn open(&self, dir: &Path) -> Result<Room, IdentityError> {
        let folder = dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| is_hex(n, 32));
        let reached = self
            .places
            .iter()
            .any(|p| Some(p.as_path()) == dir.parent());
        let Some(folder) = folder.filter(|_| reached) else {
            // A rotation of the keys would not find its files and take their key away.
            return Err(IdentityError::Refused(format!(
                "{} is no room folder of this server",
                dir.display()
            )));
        };
        let room = Room {
            dir: dir.to_path_buf(),
            folder: folder.to_owned(),
            keys: self.keys.clone(),
            log: Mutex::default(),
            names: Mutex::default(),
        };
        room.ready(false)?;
        Ok(room)
    }

    /// Takes over every plain room of the state folder (behaviour 46c). Answers how many there
    /// were and what could not be opened: that room is refused, the others are served.
    pub fn seal_all(&self) -> Result<(usize, Vec<IdentityError>), IdentityError> {
        let (mut taken, mut failed) = (0, Vec::new());
        for dir in folders(&self.places)? {
            let plain = Room::plain_parts(&dir)?;
            match self.open(&dir) {
                Ok(_) => taken += usize::from(plain),
                Err(e) => failed.push(e),
            }
        }
        Ok((taken, failed))
    }

    /// `--accept-room` (behaviour 53): what stands against the room folder `dir`, and with `take`
    /// the files are taken as they are now.
    pub fn accept(&self, dir: &Path, take: bool) -> Result<Found, IdentityError> {
        let room = match self.open(dir) {
            Ok(_) => return Ok(Found::Nothing),
            Err(IdentityError::Refused(_)) => Room {
                dir: dir.to_path_buf(),
                folder: dir.file_name().unwrap_or_default().to_string_lossy().into(),
                keys: self.keys.clone(),
                log: Mutex::default(),
                names: Mutex::default(),
            },
            Err(e) => return Err(e),
        };
        let found = if dir.join(META).exists() {
            Found::Plain
        } else {
            Found::Missing
        };
        if take && found == Found::Plain {
            room.ready(true)?;
        } else if take {
            let rest = [JOURNAL, NAMES, KEPT, PLAIN].map(|n| dir.join(n));
            if let Some(rest) = rest.iter().find(|p| p.exists()) {
                return Err(IdentityError::Refused(format!(
                    "{} is still there without its {META}; move the folder away first",
                    rest.display()
                )));
            }
            self.keys.delete_item(&room.item())?;
        }
        Ok(found)
    }
}

/// The files of one room.
pub struct Room {
    dir: PathBuf,
    folder: String,
    keys: KeyRing,
    log: Mutex<Option<Log>>,
    names: Mutex<Option<NamesKey>>,
}

impl Room {
    fn item(&self) -> String {
        format!("room-{}", self.folder)
    }

    fn kind(&self, what: &str) -> String {
        format!("{what}:{}", self.folder)
    }

    fn journal_kind(&self) -> String {
        format!("{}{}", log::KIND, self.folder)
    }

    fn is_plain(path: &Path) -> Result<bool, IdentityError> {
        match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io(e)),
            Ok(_) => Ok(at_rest::kek_of(path)?.is_none()),
        }
    }

    /// The deleted files of a plain room.
    fn plain_kept(dir: &Path) -> Result<Vec<PathBuf>, IdentityError> {
        Ok(private::list(&dir.join(PLAIN))
            .map_err(io)?
            .into_iter()
            .filter(|e| e.file_name().to_str().is_some_and(|n| is_hex(n, 64)))
            .map(|e| e.path())
            .collect())
    }

    fn plain_parts(dir: &Path) -> Result<bool, IdentityError> {
        Ok(Self::is_plain(&dir.join(META))?
            || Self::is_plain(&dir.join(JOURNAL))?
            || !Self::plain_kept(dir)?.is_empty())
    }

    /// Checks the folder and takes over plain files; with `accept` also those of a room that was
    /// sealed before. The last step makes the room one that never is plain again.
    fn ready(&self, accept: bool) -> Result<(), IdentityError> {
        let known = self.keys.item(&self.item())?.is_some();
        let (meta, journal) = (self.dir.join(META), self.dir.join(JOURNAL));
        if !self.dir.exists() {
            return match known {
                true => Err(refused(&self.dir, "it was sealed here and is gone")),
                false => Ok(()),
            };
        }
        let _lock = lock(&self.dir)?;
        if !meta.exists() {
            if known {
                return Err(refused(&self.dir, &format!("its {META} is gone")));
            }
            // A creation cut short leaves an empty journal; anything more is a room without its
            // people, which is not started anew over its data.
            let mut entries = Self::is_plain(&journal)? || !Self::plain_kept(&self.dir)?.is_empty();
            if !entries && journal.exists() {
                self.journal_locked(&mut |_| entries = true)?;
            }
            return match entries {
                true => Err(IdentityError::Corrupt(format!(
                    "the room in {} has a history but no {META}; nothing was changed",
                    self.dir.display()
                ))),
                false => Ok(()),
            };
        }
        let plain = Self::plain_parts(&self.dir)?;
        if plain && known && !accept {
            return Err(refused(
                &self.dir,
                "it was sealed here and has plain files now",
            ));
        }
        if plain {
            self.take_over()?;
        } else {
            self.meta_locked()?;
            if !journal.exists() {
                return Err(corrupt_room(&journal));
            }
        }
        if !known {
            self.keys.put_item(&self.item(), b"sealed")?;
        }
        Ok(())
    }

    /// Behaviour 46c: the journal, the kept files, `room.json` last; each step leaves every file
    /// whole, plain or sealed, and the next call goes on from there.
    fn take_over(&self) -> Result<(), IdentityError> {
        let (meta, journal) = (self.dir.join(META), self.dir.join(JOURNAL));
        for d in [&self.dir, &self.dir.join(KEPT), &self.dir.join(PLAIN)] {
            private::sweep(d).map_err(io)?;
            for e in private::list(d).map_err(io)? {
                // `<name>.tmp-<process id>` is what a plain room writes before it renames.
                let name = e.file_name();
                let part = name.to_str().and_then(|n| n.rsplit_once(".tmp-"));
                if part.is_some_and(|(_, id)| id.bytes().all(|b| b.is_ascii_digit())) {
                    private::remove(&e.path()).map_err(io)?;
                }
            }
        }
        if !journal.exists() || Self::is_plain(&journal)? {
            let text = Zeroizing::new(private::read(&journal).map_err(io)?.unwrap_or_default());
            let lines = text.split(|b| *b == b'\n').filter(|l| !l.is_empty());
            Log::create(&self.keys, &journal, &self.journal_kind(), lines)?;
        }
        for file in Self::plain_kept(&self.dir)? {
            let id = file.file_name().unwrap_or_default().to_string_lossy();
            let bytes = Zeroizing::new(private::read(&file).map_err(io)?.unwrap_or_default());
            self.keep_locked(&id, &bytes)?;
            private::remove(&file).map_err(io)?;
        }
        let plain = self.dir.join(PLAIN);
        let _ = std::fs::remove_dir(&plain);
        private::sync_dir(&plain);
        if Self::is_plain(&meta)? {
            let text = Zeroizing::new(private::read(&meta).map_err(io)?.unwrap_or_default());
            at_rest::write(&self.keys, &meta, &self.kind("room"), false, &text)?;
        }
        Ok(())
    }

    fn meta_locked(&self) -> Result<Option<Zeroizing<Vec<u8>>>, IdentityError> {
        at_rest::read(&self.keys, &self.dir.join(META), &self.kind("room"), false)
    }

    /// The room's metadata, `None` when there is no room yet.
    pub fn meta(&self) -> Result<Option<Zeroizing<Vec<u8>>>, IdentityError> {
        if !self.dir.exists() {
            return Ok(None);
        }
        let _lock = lock(&self.dir)?;
        self.meta_locked()
    }

    /// Writes the metadata; the first time makes the room.
    pub fn set_meta(&self, text: &[u8]) -> Result<(), IdentityError> {
        private::create_dir_all(&self.dir).map_err(io)?;
        let _lock = lock(&self.dir)?;
        let journal = self.dir.join(JOURNAL);
        let first = !self.dir.join(META).exists();
        if first && !journal.exists() {
            Log::create(&self.keys, &journal, &self.journal_kind(), [b""; 0])?;
        }
        let (path, kind) = (self.dir.join(META), self.kind("room"));
        at_rest::write(&self.keys, &path, &kind, false, text)?;
        if first {
            self.keys.put_item(&self.item(), b"sealed")?;
        }
        Ok(())
    }

    fn journal_locked(&self, each: &mut dyn FnMut(&[u8])) -> Result<u64, IdentityError> {
        let path = self.dir.join(JOURNAL);
        let (log, torn) = Log::open(&self.keys, &path, &self.journal_kind(), each)?;
        *self.log.lock().unwrap_or_else(|e| e.into_inner()) = Some(log);
        Ok(torn)
    }

    /// Hands every line of the journal to `each`. Answers the bytes at its end that a crash cut
    /// off while they were written; the next append drops them.
    pub fn journal(&self, each: &mut dyn FnMut(&[u8])) -> Result<u64, IdentityError> {
        let _lock = lock(&self.dir)?;
        self.journal_locked(each)
    }

    /// Writes `lines` at the end of the journal.
    pub fn append<L: AsRef<[u8]>>(&self, lines: &[L]) -> Result<(), IdentityError> {
        let _lock = lock(&self.dir)?;
        let open = self.log.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        if !open {
            self.journal_locked(&mut |_| {})?;
        }
        match self.log.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            Some(log) => log.append(&self.keys, lines),
            None => Ok(()),
        }
    }

    /// Writes the journal anew with `lines`.
    pub fn rewrite<L: AsRef<[u8]>>(&self, lines: &[L]) -> Result<(), IdentityError> {
        let _lock = lock(&self.dir)?;
        let path = self.dir.join(JOURNAL);
        let log = Log::create(&self.keys, &path, &self.journal_kind(), lines)?;
        *self.log.lock().unwrap_or_else(|e| e.into_inner()) = Some(log);
        Ok(())
    }

    /// The file the content with the hash `id` is kept in (behaviour 46b), and its kind.
    fn kept_file(&self, id: &str) -> Result<(PathBuf, String), IdentityError> {
        let mut names = self.names.lock().unwrap_or_else(|e| e.into_inner());
        let key = match names.as_ref() {
            Some(key) => key.clone(),
            None => {
                let (path, kind) = (self.dir.join(NAMES), self.kind("room-names"));
                let key: NamesKey = match at_rest::read(&self.keys, &path, &kind, false)? {
                    Some(b) => {
                        Zeroizing::new(b[..].try_into().map_err(|_| at_rest::corrupt(NAMES))?)
                    }
                    None => {
                        let key = random::<32>()?;
                        at_rest::write(&self.keys, &path, &kind, false, &key[..])?;
                        key
                    }
                };
                *names = Some(key.clone());
                key
            }
        };
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &key[..]);
        let name = HEXLOWER.encode(ring::hmac::sign(&key, id.as_bytes()).as_ref());
        let kind = format!("room-blob:{}:{name}", self.folder);
        Ok((self.dir.join(KEPT).join(name), kind))
    }

    fn keep_locked(&self, id: &str, bytes: &[u8]) -> Result<(), IdentityError> {
        let (path, kind) = self.kept_file(id)?;
        at_rest::write(&self.keys, &path, &kind, false, bytes)
    }

    /// Keeps the content `bytes`, whose hash is `id`.
    pub fn keep(&self, id: &str, bytes: &[u8]) -> Result<(), IdentityError> {
        let _lock = lock(&self.dir)?;
        if self.kept_file(id)?.0.exists() {
            return Ok(());
        }
        self.keep_locked(id, bytes)
    }

    /// The kept content with the hash `id`.
    pub fn kept(&self, id: &str) -> Result<Option<Zeroizing<Vec<u8>>>, IdentityError> {
        let _lock = lock(&self.dir)?;
        let (path, kind) = self.kept_file(id)?;
        at_rest::read(&self.keys, &path, &kind, false)
    }

    /// The room's files as a plain room has them (`blobs/<hash>`, `journal.jsonl`, `room.json`), for
    /// the full export; none when there is no room.
    pub fn plain_files(&self) -> Result<Vec<String>, IdentityError> {
        if self.meta()?.is_none() {
            return Ok(Vec::new());
        }
        let _lock = lock(&self.dir)?;
        let mut files = Vec::new();
        for e in private::list(&self.dir.join(KEPT)).map_err(io)? {
            let name = e.file_name().to_string_lossy().into_owned();
            let kind = format!("room-blob:{}:{name}", self.folder);
            if let Some(bytes) = at_rest::read(&self.keys, &e.path(), &kind, false)? {
                let hash = ring::digest::digest(&ring::digest::SHA256, &bytes);
                files.push(format!("{PLAIN}/{}", HEXLOWER.encode(hash.as_ref())));
            }
        }
        files.sort();
        files.extend([JOURNAL, META].map(String::from));
        Ok(files)
    }

    /// The content of one of [`Room::plain_files`].
    pub fn plain_file(&self, name: &str) -> Result<Zeroizing<Vec<u8>>, IdentityError> {
        let found = if name == JOURNAL {
            let mut text = Zeroizing::new(Vec::new());
            self.journal(&mut |line| {
                text.extend_from_slice(line);
                text.push(b'\n');
            })?;
            Some(text)
        } else if name == META {
            self.meta()?
        } else {
            let id = name.strip_prefix(PLAIN).and_then(|n| n.strip_prefix('/'));
            id.map_or(Ok(None), |id| self.kept(id))?
        };
        found.ok_or_else(|| corrupt_room(&self.dir.join(name)))
    }
}

fn corrupt_room(path: &Path) -> IdentityError {
    IdentityError::Corrupt(format!(
        "{} is missing; nothing was changed",
        path.display()
    ))
}

#[cfg(test)]
mod tests;
