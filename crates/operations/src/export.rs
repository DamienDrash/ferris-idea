//! Full export of an organisation, its verification and its import (SPEC-0386 behaviours 30–36):
//! one tar archive with a manifest first, readable by any `tar`, never blocked by budget or policy.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::beneath::{self, Found};

/// The manifest's name, the archive's first entry (behaviour 31).
pub const MANIFEST: &str = "ferris-idea-export.json";
/// The manifest's format.
pub const FORMAT: u32 = 1;
/// The largest manifest read back.
const MAX_MANIFEST: u64 = 64 * 1024 * 1024;
/// Top-level folders of the data folder that are never exported (behaviour 32); `identity-keys`
/// holds the key file of SPEC-0385 behaviour 40 where `identity.allow_key_file` allows one.
const SECRET_FOLDERS: [&str; 3] = ["secrets", "keys", "identity-keys"];

/// What the archive holds (behaviour 31).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// [`FORMAT`].
    pub format: u32,
    /// The organisation's id.
    pub organisation: String,
    /// RFC 3339, UTC.
    pub created: String,
    /// The product version that wrote it.
    pub product_version: String,
    /// Every entry after the manifest, in path order.
    pub entries: Vec<Entry>,
    /// What was left out, and why.
    pub excluded: Vec<Excluded>,
}

/// One entry of the archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Relative path with `/`.
    pub path: String,
    /// `file`, `dir` or `link`.
    pub kind: Kind,
    /// Bytes of a file, 0 otherwise.
    pub size: u64,
    /// SHA-256 of a file, hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Target of a link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// The kind of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A regular file.
    File,
    /// A folder.
    Dir,
    /// A symbolic link, stored as a link.
    Link,
}

/// A path that was left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Excluded {
    /// Relative path.
    pub path: String,
    /// `secret` or `special file`.
    pub reason: String,
}

/// Why an export, verification or import failed.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// Reading or writing failed.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// The archive does not match its manifest or is unsafe (behaviour 35).
    #[error("the archive is refused: {0}")]
    Refused(String),
}

fn refused<T>(why: impl Into<String>) -> Result<T, ExportError> {
    Err(ExportError::Refused(why.into()))
}

/// Reads rooms that are encrypted at rest (SPEC-0385 behaviours 46a to 46g), so that the archive holds
/// them readable (behaviour 32a). The server implements it; this crate has no key.
pub trait Rooms {
    /// The files of the room folder `dir` in the clear, in path order; none when no room is in it.
    fn files(&self, dir: &Path) -> io::Result<Vec<String>>;
    /// The content of one of them.
    fn read(&self, dir: &Path, file: &str) -> io::Result<Vec<u8>>;
}

/// The room folder a path of the data folder lies in, and the rest of the path.
fn room_of(path: &str) -> Option<(&str, &str)> {
    let at = ["rooms/", "audit/rooms/"]
        .iter()
        .find(|p| path.starts_with(**p))?
        .len();
    let end = path[at..].find('/').map_or(path.len(), |n| at + n);
    let hex = path[at..end].bytes().all(|b| b.is_ascii_hexdigit());
    (end - at == 32 && hex).then(|| (&path[..end], path[end..].trim_start_matches('/')))
}

/// Exports the data folder of `organisation` to the new owner-only file `out` (behaviours 30–34).
/// Takes no budget, policy or account state: nothing can block it.
pub fn export(
    data_dir: &Path,
    organisation: &str,
    product_version: &str,
    now: u64,
    out: &Path,
    rooms: &dyn Rooms,
) -> Result<Manifest, ExportError> {
    let mut entries = Vec::new();
    let mut excluded = Vec::new();
    walk(data_dir, "", rooms, &mut entries, &mut excluded)?;
    let manifest = Manifest {
        format: FORMAT,
        organisation: organisation.to_owned(),
        created: crate::month::rfc3339(now),
        product_version: product_version.to_owned(),
        entries,
        excluded,
    };
    let file = create_owner_only(out)?;
    let written = write_archive(data_dir, &manifest, file, rooms);
    if written.is_err() {
        let _ = fs::remove_file(out);
    }
    written.map(|()| manifest)
}

#[cfg(unix)]
fn create_owner_only(path: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn create_owner_only(_: &Path) -> io::Result<fs::File> {
    Err(io::Error::other(
        "the export needs a Unix host until owner-only files exist here",
    ))
}

fn walk(
    root: &Path,
    rel: &str,
    rooms: &dyn Rooms,
    entries: &mut Vec<Entry>,
    excluded: &mut Vec<Excluded>,
) -> io::Result<()> {
    let mut names = beneath::list(root, Path::new(rel))?;
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, found) in names {
        let Some(name) = name.to_str().map(str::to_owned) else {
            excluded.push(Excluded {
                path: format!("{rel}{}", name.to_string_lossy()),
                reason: "name is not UTF-8".into(),
            });
            continue;
        };
        let path = format!("{rel}{name}");
        if rel.is_empty() && SECRET_FOLDERS.contains(&name.as_str()) {
            excluded.push(Excluded {
                path,
                reason: "secret".into(),
            });
        } else if rel.is_empty() && name == "runtime" {
            // The server's build for its workspaces and its own id on the engine (behaviours 71, 72).
            excluded.push(Excluded {
                path,
                reason: "this server's own".into(),
            });
        } else if let Found::Link(target) = &found {
            let target = target.to_string_lossy().into_owned();
            if safe_target(&path, &target) {
                entries.push(Entry {
                    path,
                    kind: Kind::Link,
                    size: 0,
                    sha256: None,
                    target: Some(target),
                });
            } else {
                excluded.push(Excluded {
                    path,
                    reason: "outside link".into(),
                });
            }
        } else if matches!(found, Found::Dir) {
            entries.push(Entry {
                path: path.clone(),
                kind: Kind::Dir,
                size: 0,
                sha256: None,
                target: None,
            });
            if room_of(&path).is_some() {
                if let Err(e) = room(root, &path, rooms, entries) {
                    // The rest of the data is not held back by one damaged room (behaviour 30).
                    entries.retain(|e| !e.path.starts_with(&format!("{path}/")));
                    excluded.push(Excluded {
                        path,
                        reason: format!("the room cannot be opened: {e}"),
                    });
                }
                continue;
            }
            walk(root, &format!("{path}/"), rooms, entries, excluded)?;
        } else if matches!(found, Found::File) {
            let mut hasher = Sha256::new();
            let mut file = beneath::file(root, Path::new(&path))?;
            let size = io::copy(&mut file, &mut HashWriter(&mut hasher))?;
            entries.push(Entry {
                path,
                kind: Kind::File,
                size,
                sha256: Some(hex(&hasher.finalize())),
                target: None,
            });
        } else {
            excluded.push(Excluded {
                path,
                reason: "special file".into(),
            });
        }
    }
    Ok(())
}

/// The entries of the room folder `path`, as a plain room has them.
fn room(root: &Path, path: &str, rooms: &dyn Rooms, entries: &mut Vec<Entry>) -> io::Result<()> {
    let dir = root.join(path);
    for file in rooms.files(&dir)? {
        let bytes = rooms.read(&dir, &file)?;
        if let Some((parent, _)) = file.rsplit_once('/') {
            let parent = format!("{path}/{parent}");
            if entries.last().is_some_and(|e| e.path == path) {
                entries.push(Entry {
                    path: parent,
                    kind: Kind::Dir,
                    size: 0,
                    sha256: None,
                    target: None,
                });
            }
        }
        entries.push(Entry {
            path: format!("{path}/{file}"),
            kind: Kind::File,
            size: bytes.len() as u64,
            sha256: Some(hex(&Sha256::digest(&bytes))),
            target: None,
        });
    }
    Ok(())
}

struct HashWriter<'a>(&'a mut Sha256);

impl Write for HashWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn header(kind: tar::EntryType, size: u64, mode: u32) -> tar::Header {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(kind);
    h.set_size(size);
    h.set_mode(mode);
    h.set_mtime(0);
    h
}

fn write_archive(
    root: &Path,
    manifest: &Manifest,
    file: fs::File,
    rooms: &dyn Rooms,
) -> Result<(), ExportError> {
    let mut b = tar::Builder::new(io::BufWriter::new(file));
    let json = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
    b.append_data(
        &mut header(tar::EntryType::Regular, json.len() as u64, 0o600),
        MANIFEST,
        json.as_slice(),
    )?;
    for e in &manifest.entries {
        match e.kind {
            Kind::Dir => b.append_data(
                &mut header(tar::EntryType::Directory, 0, 0o700),
                &e.path,
                io::empty(),
            )?,
            Kind::Link => {
                let target = e.target.as_deref().unwrap_or_default();
                b.append_link(
                    &mut header(tar::EntryType::Symlink, 0, 0o600),
                    &e.path,
                    target,
                )?;
            }
            Kind::File => {
                // The file is read again: hash and size must still match what the manifest says.
                let mut hasher = Sha256::new();
                let src: Box<dyn Read> = match room_of(&e.path) {
                    Some((dir, file)) => {
                        Box::new(io::Cursor::new(rooms.read(&root.join(dir), file)?))
                    }
                    None => Box::new(beneath::file(root, Path::new(&e.path))?),
                };
                let src = src.take(e.size);
                let mut reader = HashReader {
                    inner: src,
                    hasher: &mut hasher,
                };
                b.append_data(
                    &mut header(tar::EntryType::Regular, e.size, 0o600),
                    &e.path,
                    &mut reader,
                )?;
                if Some(hex(&hasher.finalize())) != e.sha256 {
                    return refused(format!(
                        "{} changed during the export; export again",
                        e.path
                    ));
                }
            }
        }
    }
    b.into_inner()?.flush()?;
    Ok(())
}

struct HashReader<'a, R> {
    inner: R,
    hasher: &'a mut Sha256,
}

impl<R: Read> Read for HashReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }
}

/// A relative path of plain names only (behaviour 35).
fn safe_path(p: &str) -> bool {
    !p.is_empty()
        && Path::new(p)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        && !p.contains('\\')
}

/// A link target that stays inside the archive's root from the link's folder (behaviour 35).
fn safe_target(link: &str, target: &str) -> bool {
    if target.is_empty() || Path::new(target).is_absolute() {
        return false;
    }
    let mut depth = link.matches('/').count() as i64;
    for c in Path::new(target).components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => depth -= 1,
            _ => return false,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

/// Reads the archive and checks it entry by entry against its manifest (behaviour 35); when
/// `into` is given, writes the entries below it afterwards (behaviour 36).
fn read_archive(archive: &Path, into: Option<&Path>) -> Result<Manifest, ExportError> {
    let mut tar = tar::Archive::new(io::BufReader::new(fs::File::open(archive)?));
    let mut entries = tar.entries()?;
    let Some(first) = entries.next() else {
        return refused("it is empty");
    };
    let mut first = first?;
    if first.path_bytes().as_ref() != MANIFEST.as_bytes()
        || first.header().entry_type() != tar::EntryType::Regular
    {
        return refused("the manifest is not the first entry");
    }
    if first.size() > MAX_MANIFEST {
        return refused("the manifest is too large");
    }
    let mut json = Vec::new();
    first.read_to_end(&mut json)?;
    let manifest: Manifest = serde_json::from_slice(&json)
        .map_err(|_| ExportError::Refused("the manifest is not valid".into()))?;
    if manifest.format != FORMAT {
        return refused(format!("format {} is not known", manifest.format));
    }
    let mut expected: BTreeMap<&str, &Entry> = BTreeMap::new();
    let links: BTreeSet<&str> = manifest
        .entries
        .iter()
        .filter(|e| e.kind == Kind::Link)
        .map(|e| e.path.as_str())
        .collect();
    for e in &manifest.entries {
        if !safe_path(&e.path) || expected.insert(&e.path, e).is_some() {
            return refused(format!("unsafe or repeated path {}", e.path));
        }
        if e.kind == Kind::Link && !e.target.as_deref().is_some_and(|t| safe_target(&e.path, t)) {
            return refused(format!("the link {} leaves the archive", e.path));
        }
        let mut parent = Path::new(&e.path).parent();
        while let Some(p) = parent.filter(|p| !p.as_os_str().is_empty()) {
            if p.to_str().is_some_and(|p| links.contains(p)) {
                return refused(format!("{} lies below a link", e.path));
            }
            parent = p.parent();
        }
    }
    let mut seen = BTreeSet::new();
    for entry in entries {
        let mut entry = entry?;
        let path = String::from_utf8(entry.path_bytes().into_owned())
            .map_err(|_| ExportError::Refused("a path is not UTF-8".into()))?;
        let path = path.strip_suffix('/').map(str::to_owned).unwrap_or(path);
        let Some(want) = expected.get(path.as_str()) else {
            return refused(format!("{path} is not in the manifest"));
        };
        if !seen.insert(path.clone()) {
            return refused(format!("{path} appears twice"));
        }
        let kind = match entry.header().entry_type() {
            tar::EntryType::Regular => Kind::File,
            tar::EntryType::Directory => Kind::Dir,
            tar::EntryType::Symlink => Kind::Link,
            _ => return refused(format!("{path} has a kind the export never writes")),
        };
        if kind != want.kind {
            return refused(format!("{path} is not a {:?}", want.kind));
        }
        match kind {
            Kind::File => {
                if entry.size() != want.size {
                    return refused(format!("{path} has another size"));
                }
                let mut hasher = Sha256::new();
                let mut sink: Box<dyn Write> = match into {
                    Some(root) => Box::new(create_owner_only(&root.join(&path))?),
                    None => Box::new(io::sink()),
                };
                let mut reader = HashReader {
                    inner: &mut entry,
                    hasher: &mut hasher,
                };
                io::copy(&mut reader, &mut sink)?;
                if Some(hex(&hasher.finalize())) != want.sha256 {
                    return refused(format!("{path} does not match its SHA-256"));
                }
            }
            Kind::Link => {
                let target = entry.link_name()?.map(|t| t.to_string_lossy().into_owned());
                if target != want.target {
                    return refused(format!("{path} points elsewhere than the manifest says"));
                }
                if let (Some(root), Some(t)) = (into, &target) {
                    make_link(t, &root.join(&path))?;
                }
            }
            Kind::Dir => {
                if let Some(root) = into {
                    make_dir(&root.join(&path))?;
                }
            }
        }
    }
    if let Some(missing) = expected.keys().find(|p| !seen.contains(**p)) {
        return refused(format!("{missing} is missing"));
    }
    Ok(manifest)
}

/// Checks an archive against its manifest before anything is written (behaviour 35).
pub fn verify(archive: &Path) -> Result<Manifest, ExportError> {
    read_archive(archive, None)
}

/// Verifies an archive, then imports it into an empty data folder (behaviour 36).
pub fn import(archive: &Path, data_dir: &Path) -> Result<Manifest, ExportError> {
    verify(archive)?;
    if fs::read_dir(data_dir)?.next().is_some() {
        return refused("the data folder is not empty");
    }
    let manifest = read_archive(archive, Some(data_dir))?;
    // Only the old server's key store opens its people and audit log. Kept beside, so that the new
    // server starts with its own instead of refusing files whose key it lacks (behaviour 36).
    let identity = data_dir.join("identity");
    if identity.exists() {
        fs::rename(&identity, data_dir.join("identity-imported"))?;
    }
    Ok(manifest)
}

#[cfg(unix)]
fn make_dir(path: &PathBuf) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(unix))]
fn make_dir(_: &PathBuf) -> io::Result<()> {
    Err(io::Error::other(
        "the import needs a Unix host until owner-only folders exist here",
    ))
}

#[cfg(unix)]
fn make_link(target: &str, path: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, path)
}

#[cfg(not(unix))]
fn make_link(_: &str, _: &Path) -> io::Result<()> {
    Err(io::Error::other("links are imported on Unix hosts only"))
}

#[cfg(all(test, unix))]
mod tests;
