//! The local mode, Ferris IDEA Lite (`SPEC-0326` v6 behaviours 41 to 46): a project folder on the
//! phone itself, listed, edited, searched and kept in a local history without any connection.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::history::{HistoryEntry, HistoryReason, LocalHistory};
use crate::local_editor::LocalEditor;
use crate::local_git::is_git_folder;
use crate::local_ops::same_char;
use crate::{
    EntryKind, MAX_FILE_BYTES, MobileError, RemoteEntry, RemoteFile, SearchFile, SearchMatch,
    SearchResult, lock,
};

/// Matches a local search returns at most.
pub const LOCAL_SEARCH_MATCHES: u32 = 1000;
/// Files a local search reads at most.
pub const LOCAL_SEARCH_FILES: u32 = 20_000;

/// An IO error, named with the file it concerns.
pub(crate) fn io_error(path: &Path, e: &io::Error) -> MobileError {
    MobileError::Local(format!("{}: {e}", path.display()))
}

/// Writes `bytes` to a new file beside `path` and renames it over `path`, so a crash leaves the old
/// or the new content, never a part (behaviour 42).
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(
        ".{name}.ferris-tmp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fn write_then_rename(tmp: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(tmp, path)
    }
    let result = write_then_rename(&tmp, path, bytes);
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// A project folder on the phone. Calls block on the file system; the app makes them off the main
/// thread.
#[derive(uniffi::Object)]
pub struct LocalProject {
    pub(crate) root: PathBuf,
    history: Mutex<LocalHistory>,
}

/// Opens the folder `root`, which the app keeps in its own storage, with the local history in
/// `state_dir`, a folder of the app outside the project (behaviour 41).
#[uniffi::export]
pub fn open_local_project(
    root: String,
    state_dir: String,
) -> Result<Arc<LocalProject>, MobileError> {
    let root_path = Path::new(&root);
    let root = root_path
        .canonicalize()
        .map_err(|e| io_error(root_path, &e))?;
    if !root.is_dir() {
        return Err(MobileError::Local(format!(
            "{} is not a folder",
            root.display()
        )));
    }
    let state = Path::new(&state_dir);
    fs::create_dir_all(state).map_err(|e| io_error(state, &e))?;
    let state = state.canonicalize().map_err(|e| io_error(state, &e))?;
    if state.starts_with(&root) {
        return Err(MobileError::Local(format!(
            "the local history {} must not lie inside the project {}",
            state.display(),
            root.display()
        )));
    }
    let history = LocalHistory::open(state.join("history"))?;
    Ok(Arc::new(LocalProject {
        root,
        history: Mutex::new(history),
    }))
}

impl LocalProject {
    /// The file for a project path: relative, without `..`, and no part of it a symbolic link
    /// (behaviour 41). An empty path is the project folder.
    pub(crate) fn resolve(&self, path: &str) -> Result<PathBuf, MobileError> {
        let refused = |why: &str| MobileError::Local(format!("{path}: {why}"));
        if path.contains('\0') || path.contains('\\') {
            return Err(refused("not a project path"));
        }
        let mut full = self.root.clone();
        for c in Path::new(path).components() {
            match c {
                Component::Normal(part) => {
                    if part.to_str().is_some_and(is_git_folder) {
                        return Err(refused(
                            "Git's own files are left alone; use the Git functions",
                        ));
                    }
                    full.push(part);
                }
                Component::CurDir => {}
                _ => return Err(refused("only paths inside the project are allowed")),
            }
            if fs::symlink_metadata(&full).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(refused("the local mode does not follow symbolic links"));
            }
        }
        Ok(full)
    }

    /// A project path in the form the core hands out: `/`-separated, without `.` parts.
    pub(crate) fn normal(path: &str) -> String {
        path.split('/')
            .filter(|p| !p.is_empty() && *p != ".")
            .collect::<Vec<_>>()
            .join("/")
    }

    pub(crate) fn history(&self) -> MutexGuard<'_, LocalHistory> {
        lock(&self.history)
    }

    /// Reads a text file within the size limit; the bytes, or why not.
    pub(crate) fn read_text(&self, path: &str) -> Result<(Vec<u8>, String), MobileError> {
        let full = self.resolve(path)?;
        let meta = fs::metadata(&full).map_err(|e| io_error(&full, &e))?;
        if !meta.is_file() {
            return Err(MobileError::NotAFile(path.to_owned()));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge {
                path: path.to_owned(),
                size: meta.len(),
            });
        }
        let bytes = fs::read(&full).map_err(|e| io_error(&full, &e))?;
        let text =
            String::from_utf8(bytes.clone()).map_err(|_| MobileError::NotText(path.to_owned()))?;
        Ok((bytes, text))
    }
}

#[uniffi::export]
impl LocalProject {
    /// The project folder.
    pub fn root(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }

    /// The entries of a folder, folders first, then by name. Links are listed, never followed.
    pub fn list(&self, path: String) -> Result<Vec<RemoteEntry>, MobileError> {
        let dir = self.resolve(&path)?;
        let base = Self::normal(&path);
        let mut entries = Vec::new();
        for item in fs::read_dir(&dir).map_err(|e| io_error(&dir, &e))? {
            let item = item.map_err(|e| io_error(&dir, &e))?;
            let meta = fs::symlink_metadata(item.path()).map_err(|e| io_error(&item.path(), &e))?;
            let kind = if meta.file_type().is_symlink() {
                EntryKind::Link
            } else if meta.is_dir() {
                EntryKind::Directory
            } else {
                EntryKind::File
            };
            let name = item.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case(".git") {
                continue;
            }
            let path = if base.is_empty() {
                name.clone()
            } else {
                format!("{base}/{name}")
            };
            entries.push(RemoteEntry {
                name,
                path,
                kind,
                size: meta.len(),
            });
        }
        entries.sort_by(|a, b| {
            (a.kind != EntryKind::Directory, &a.name)
                .cmp(&(b.kind != EntryKind::Directory, &b.name))
        });
        Ok(entries)
    }

    /// Reads a file; `text` is `None` when it is not UTF-8.
    pub fn read_file(&self, path: String) -> Result<RemoteFile, MobileError> {
        match self.read_text(&path) {
            Ok((bytes, text)) => Ok(RemoteFile {
                path: Self::normal(&path),
                size: bytes.len() as u64,
                text: Some(text),
            }),
            Err(MobileError::NotText(_)) => {
                let full = self.resolve(&path)?;
                let size = fs::metadata(&full).map_err(|e| io_error(&full, &e))?.len();
                Ok(RemoteFile {
                    path: Self::normal(&path),
                    size,
                    text: None,
                })
            }
            Err(e) => Err(e),
        }
    }

    /// Creates an empty file; an existing one is refused.
    pub fn create_file(&self, path: String) -> Result<(), MobileError> {
        let full = self.resolve(&path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&full)
            .map(drop)
            .map_err(|e| io_error(&full, &e))
    }

    /// Creates a folder in an existing one.
    pub fn create_folder(&self, path: String) -> Result<(), MobileError> {
        let full = self.resolve(&path)?;
        fs::create_dir(&full).map_err(|e| io_error(&full, &e))
    }

    /// Renames a file or folder; an existing target is refused. Its history follows it.
    pub fn rename(&self, from: String, to: String) -> Result<(), MobileError> {
        let (src, dst) = (self.resolve(&from)?, self.resolve(&to)?);
        if Self::normal(&from).is_empty() {
            return Err(MobileError::Local(
                "the project folder cannot be renamed".into(),
            ));
        }
        if fs::symlink_metadata(&dst).is_ok() {
            return Err(MobileError::Local(format!("{to} already exists")));
        }
        fs::rename(&src, &dst).map_err(|e| io_error(&src, &e))?;
        self.history()
            .rename(&Self::normal(&from), &Self::normal(&to))
    }

    /// Deletes a file, whose content goes to the local history first, or an empty folder.
    pub fn delete(&self, path: String) -> Result<(), MobileError> {
        let full = self.resolve(&path)?;
        let key = Self::normal(&path);
        if key.is_empty() {
            return Err(MobileError::Local(
                "the project folder cannot be deleted".into(),
            ));
        }
        let meta = fs::symlink_metadata(&full).map_err(|e| io_error(&full, &e))?;
        if meta.is_dir() {
            return fs::remove_dir(&full).map_err(|e| match e.kind() {
                ErrorKind::DirectoryNotEmpty => {
                    MobileError::Local(format!("{key} is not empty; delete its files first"))
                }
                _ => io_error(&full, &e),
            });
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge {
                path: key,
                size: meta.len(),
            });
        }
        let bytes = fs::read(&full).map_err(|e| io_error(&full, &e))?;
        self.history().record(&key, &bytes, HistoryReason::Delete)?;
        fs::remove_file(&full).map_err(|e| io_error(&full, &e))
    }

    /// Opens a text file for editing.
    pub fn open_editor(self: Arc<Self>, path: String) -> Result<Arc<LocalEditor>, MobileError> {
        LocalEditor::open(self, path)
    }

    /// The kept versions of a file, newest first (behaviour 44).
    pub fn local_history(&self, path: String) -> Vec<HistoryEntry> {
        self.history().entries(&Self::normal(&path))
    }

    /// The text of a kept version.
    pub fn history_text(&self, id: u64) -> Result<String, MobileError> {
        self.history().text(id)
    }

    /// Finds `query` in the project's saved text files (behaviour 45).
    pub fn search(&self, query: String, case_sensitive: bool) -> SearchResult {
        let mut result = SearchResult {
            files: Vec::new(),
            total: 0,
            truncated: false,
            not_searched: None,
        };
        if query.is_empty() {
            return result;
        }
        let needle: Vec<char> = query.chars().collect();
        let (mut read, mut skipped) = (0u32, 0u32);
        let mut stack = vec![(self.root.clone(), String::new())];
        while let Some((dir, base)) = stack.pop() {
            let Ok(items) = fs::read_dir(&dir) else {
                skipped += 1;
                continue;
            };
            let mut items: Vec<_> = items.flatten().collect();
            items.sort_by_key(fs::DirEntry::file_name);
            let mut folders = Vec::new();
            for item in items {
                let name = item.file_name().to_string_lossy().into_owned();
                let path = if base.is_empty() {
                    name.clone()
                } else {
                    format!("{base}/{name}")
                };
                let Ok(meta) = fs::symlink_metadata(item.path()) else {
                    continue;
                };
                if meta.file_type().is_symlink() || name == ".git" {
                    continue;
                }
                if meta.is_dir() {
                    folders.push((item.path(), path));
                    continue;
                }
                if read == LOCAL_SEARCH_FILES {
                    result.truncated = true;
                    break;
                }
                read += 1;
                let text = (meta.len() <= MAX_FILE_BYTES)
                    .then(|| fs::read(item.path()).ok())
                    .flatten()
                    .and_then(|b| String::from_utf8(b).ok());
                let Some(text) = text else {
                    skipped += 1;
                    continue;
                };
                let left = LOCAL_SEARCH_MATCHES - result.total;
                let (matches, cut) = find_in(&text, &needle, case_sensitive, left);
                if !matches.is_empty() {
                    result.total += matches.len() as u32;
                    result.files.push(SearchFile { path, matches });
                }
                if cut {
                    result.truncated = true;
                    break;
                }
            }
            if result.truncated {
                break;
            }
            stack.extend(folders.into_iter().rev());
        }
        if skipped > 0 {
            result.not_searched = Some(format!(
                "{skipped} files or folders not searched: unreadable, not UTF-8 text or over \
                 {MAX_FILE_BYTES} bytes"
            ));
        }
        result
    }
}

/// The matches of `needle` in `text`, at most `limit`, and whether the limit cut them.
pub(crate) fn find_in(
    text: &str,
    needle: &[char],
    case_sensitive: bool,
    limit: u32,
) -> (Vec<SearchMatch>, bool) {
    let same = |a: char, b: char| same_char(a, b, case_sensitive);
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i + needle.len() <= chars.len() {
            if chars[i..i + needle.len()]
                .iter()
                .zip(needle)
                .all(|(&a, &b)| same(a, b))
            {
                if out.len() as u32 == limit {
                    return (out, true);
                }
                out.push(SearchMatch {
                    line: n as u32 + 1,
                    column: i as u32 + 1,
                    length: needle.len() as u32,
                    text: line.to_owned(),
                });
                i += needle.len();
            } else {
                i += 1;
            }
        }
    }
    (out, false)
}
