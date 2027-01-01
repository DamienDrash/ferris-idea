//! Where a person's own languages are kept (`SPEC-0369` behaviours 25 and 30, ADR-0042 amendment):
//! `languages/<name>.ftl` in the settings folder, readable by the owner only, each with the
//! SHA-256 of what the person confirmed in `languages/index.json`.
//!
//! This module knows files, not texts: what a file says is checked by `ferris_idea_i18n::own` at
//! every reading. Here it is decided whether the file may be read at all, and whether it is still
//! the one the person looked at. A file another program changed is given out only by
//! [`Store::unconfirmed`], for the view that shows it; saving it from there confirms it.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{own_sources::open_regular, private_fs};

/// The folder below the settings folder.
pub const FOLDER: &str = "languages";
/// The most own languages.
pub const MAX_LANGUAGES: usize = 20;
/// The largest file of one.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// What the setting `appearance.language` begins with when it names an own language.
pub const SETTING: &str = "own:";

const INDEX: &str = "index.json";
const MAX_INDEX: u64 = 64 * 1024;
const MAX_NAME: usize = 40;

/// Why an own language is not read or not stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A link stands in place of the folder or the file, or it is no regular file.
    Link,
    /// It belongs to somebody else, or others may read or write it.
    Rights,
    /// The file is larger than [`MAX_BYTES`].
    TooLarge,
    /// Another program changed the file since the person confirmed it, or put it there.
    Changed,
    /// There are [`MAX_LANGUAGES`] already.
    TooMany,
    /// No own language has this name.
    Missing,
    /// The system's own message.
    Io(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Link => write!(f, "a link stands in its place"),
            Problem::Rights => write!(f, "others may read or change it"),
            Problem::TooLarge => write!(f, "the file is larger than 2 MiB"),
            Problem::Changed => write!(f, "changed outside Ferris IDEA"),
            Problem::TooMany => write!(f, "there are {MAX_LANGUAGES} own languages already"),
            Problem::Missing => write!(f, "there is no such own language"),
            Problem::Io(e) => write!(f, "{e}"),
        }
    }
}

impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound => Problem::Missing,
            _ => Problem::Io(e.to_string()),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    format: u32,
    /// Name → SHA-256 in hex.
    files: BTreeMap<String, String>,
}

/// One own language of the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    /// Its file name without `.ftl`.
    pub name: String,
    /// What the person confirmed, or why it is not used.
    pub content: Result<Vec<u8>, Problem>,
}

/// The folder of the own languages.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The store in the settings folder `settings`.
    pub fn in_settings(settings: &Path) -> Store {
        Store {
            dir: settings.join(FOLDER),
        }
    }

    /// The folder itself, to name it to the person.
    pub fn folder(&self) -> &Path {
        &self.dir
    }

    /// Every own language, by name; nothing when the folder does not exist. Of more than
    /// [`MAX_LANGUAGES`] files the confirmed ones come first and the rest is left out.
    pub fn list(&self) -> Result<Vec<Stored>, Problem> {
        match self.check_folder() {
            Err(Problem::Missing) => return Ok(Vec::new()),
            other => other?,
        }
        let index = self.index();
        let mut names: Vec<String> = self.names()?.into_iter().collect();
        names.sort_by_key(|n| (!index.files.contains_key(n), n.clone()));
        names.truncate(MAX_LANGUAGES);
        names.sort();
        Ok(names
            .into_iter()
            .map(|name| Stored {
                content: self.confirmed(&index, &name),
                name,
            })
            .collect())
    }

    /// The own language `name` as the person confirmed it.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, Problem> {
        self.check_folder()?;
        self.confirmed(&self.index(), name)
    }

    /// The file of `name` as it is now, for the view that shows it before the person uses it.
    pub fn unconfirmed(&self, name: &str) -> Result<Vec<u8>, Problem> {
        self.check_folder()?;
        self.bytes(name)
    }

    fn confirmed(&self, index: &Index, name: &str) -> Result<Vec<u8>, Problem> {
        let bytes = self.bytes(name)?;
        if index.files.get(name) == Some(&digest(&bytes)) {
            Ok(bytes)
        } else {
            Err(Problem::Changed)
        }
    }

    /// A name for a new own language, made from its tag and the name the person gave it.
    pub fn new_name(&self, tag: &str, name: &str) -> Result<String, Problem> {
        let taken = match self.check_folder() {
            Ok(()) => self.names()?,
            Err(Problem::Missing) => BTreeSet::new(),
            // Too wide rights are put right when something is stored.
            Err(Problem::Rights) => self.names()?,
            Err(other) => return Err(other),
        };
        let plain = |text: &str| {
            let mut out = String::new();
            for c in text.chars() {
                match c.to_ascii_lowercase() {
                    c if c.is_ascii_alphanumeric() => out.push(c),
                    _ if !out.is_empty() && !out.ends_with('-') => out.push('-'),
                    _ => {}
                }
            }
            out.trim_matches('-').to_owned()
        };
        // Never the tag alone: `con.ftl` is no file name on Windows.
        let name = Some(plain(name)).filter(|n| !n.is_empty());
        let name = format!("{}-{}", plain(tag), name.as_deref().unwrap_or("own"));
        let room = name.trim_start_matches('-');
        // Room for `-20` at the end.
        let base = room.get(..room.len().min(MAX_NAME - 3)).unwrap_or("own");
        let base = base.trim_end_matches('-');
        std::iter::once(base.to_owned())
            .chain((2..=MAX_LANGUAGES + 1).map(|n| format!("{base}-{n}")))
            .find(|n| !taken.contains(n))
            .ok_or(Problem::TooMany)
    }

    /// Stores `bytes`, which the person confirmed, as `name`; with `keep_old` the version before
    /// stays as `<name>.ftl.bak`. The file is written whole or not at all, and its digest after it:
    /// when the program ends between the two, the file counts as changed and is not used.
    pub fn save(&self, name: &str, bytes: &[u8], keep_old: bool) -> Result<(), Problem> {
        if !is_name(name) {
            return Err(Problem::Missing);
        }
        if bytes.len() as u64 > MAX_BYTES {
            return Err(Problem::TooLarge);
        }
        match self.check_folder() {
            Ok(()) => {}
            Err(Problem::Missing | Problem::Rights) => {
                if !is_ours(&self.dir)? {
                    return Err(Problem::Rights);
                }
                private_fs::create_dir_all(&self.dir)?;
                self.check_folder()?;
            }
            Err(other) => return Err(other),
        }
        let names = self.names()?;
        if !names.contains(name) && names.len() >= MAX_LANGUAGES {
            return Err(Problem::TooMany);
        }
        if keep_old && names.contains(name) {
            // Copied from the checked file, never renamed: a link in its place is refused here.
            self.write(&format!("{name}.ftl.bak"), &self.bytes(name)?)?;
        }
        self.write(&format!("{name}.ftl"), bytes)?;
        let mut index = self.index();
        index.files.retain(|n, _| names.contains(n));
        index.files.insert(name.to_owned(), digest(bytes));
        self.write_index(index)
    }

    /// Removes the own language `name` with its older version.
    pub fn remove(&self, name: &str) -> Result<(), Problem> {
        if !is_name(name) {
            return Err(Problem::Missing);
        }
        match self.check_folder() {
            Ok(()) | Err(Problem::Rights) => {}
            Err(other) => return Err(other),
        }
        std::fs::remove_file(self.dir.join(format!("{name}.ftl")))?;
        match std::fs::remove_file(self.dir.join(format!("{name}.ftl.bak"))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        let mut index = self.index();
        index.files.remove(name);
        self.write_index(index)
    }

    fn check_folder(&self) -> Result<(), Problem> {
        let meta = std::fs::symlink_metadata(&self.dir)?;
        if !meta.is_dir() {
            return Err(Problem::Link);
        }
        if is_ours(&self.dir)? && private_fs::is_owner_only(&self.dir)? {
            Ok(())
        } else {
            Err(Problem::Rights)
        }
    }

    /// The names of the files that can be own languages.
    fn names(&self) -> Result<BTreeSet<String>, Problem> {
        let mut out = BTreeSet::new();
        for entry in std::fs::read_dir(&self.dir)? {
            let file = entry?.file_name();
            if let Some(name) = file.to_str().and_then(|f| f.strip_suffix(".ftl"))
                && is_name(name)
            {
                out.insert(name.to_owned());
            }
        }
        Ok(out)
    }

    fn bytes(&self, name: &str) -> Result<Vec<u8>, Problem> {
        if !is_name(name) {
            return Err(Problem::Missing);
        }
        read_private(&self.dir.join(format!("{name}.ftl")), MAX_BYTES)
    }

    /// The digests; an index that is missing, damaged or not private confirms nothing.
    fn index(&self) -> Index {
        read_private(&self.dir.join(INDEX), MAX_INDEX)
            .ok()
            .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
            .filter(|i| i.format == 1)
            .unwrap_or_default()
    }

    fn write_index(&self, mut index: Index) -> Result<(), Problem> {
        index.format = 1;
        let text = serde_json::to_vec_pretty(&index).map_err(|e| Problem::Io(e.to_string()))?;
        self.write(INDEX, &text)
    }

    fn write(&self, file: &str, bytes: &[u8]) -> Result<(), Problem> {
        let tmp = self.dir.join(format!("{file}.tmp-{}", std::process::id()));
        // What a process of the same number left behind.
        let _ = std::fs::remove_file(&tmp);
        let written = private_fs::create_new(&tmp)
            .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
            .and_then(|()| std::fs::rename(&tmp, self.dir.join(file)));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(written?)
    }
}

/// The own language the setting `value` names, when it is one.
pub fn of_setting(value: &str) -> Option<&str> {
    value.trim().strip_prefix(SETTING).filter(|n| is_name(n))
}

/// Whether `name` can be one this program made: nothing else becomes part of a path.
fn is_name(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether the folder at `path` belongs to this user; true when nothing is there. On Windows the
/// owner is part of [`private_fs::is_owner_only`] and of making it private.
fn is_ours(path: &Path) -> io::Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match std::fs::symlink_metadata(path) {
            Ok(meta) => Ok(meta.uid() == nix::unistd::geteuid().as_raw()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
            Err(e) => Err(e),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(true)
    }
}

/// Reads the regular file `path` when it belongs to this user alone. Owner, rights and size are
/// those of the opened file, so a file put in its place meanwhile changes nothing.
fn read_private(path: &Path, most: u64) -> Result<Vec<u8>, Problem> {
    let (file, meta) = match open_regular(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Problem::Missing),
        // A link is refused by the system with a reason of its own on each system.
        Err(e) => {
            let link = std::fs::symlink_metadata(path).is_ok_and(|m| !m.is_file());
            return Err(if link { Problem::Link } else { e.into() });
        }
        Ok(opened) => opened,
    };
    #[cfg(unix)]
    let private = {
        use std::os::unix::fs::MetadataExt;
        meta.uid() == nix::unistd::geteuid().as_raw() && meta.mode() & 0o077 == 0
    };
    #[cfg(not(unix))]
    let private = private_fs::is_owner_only(path)?;
    if !private {
        return Err(Problem::Rights);
    }
    if meta.len() > most {
        return Err(Problem::TooLarge);
    }
    let mut out = Vec::new();
    file.take(most + 1).read_to_end(&mut out)?;
    if out.len() as u64 > most {
        return Err(Problem::TooLarge);
    }
    Ok(out)
}

fn digest(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests;
