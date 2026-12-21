//! Finding files by name, replacing in files, copying a file and deleting a folder in a local
//! project (`SPEC-0326` v7 behaviours 49 and 51 to 53).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::history::{HISTORY_BYTES, HistoryReason};
use crate::local::{LOCAL_SEARCH_FILES, LocalProject, io_error, write_atomic};
use crate::{EntryKind, MAX_FILE_BYTES, MobileError, RemoteEntry};

/// Files `find_files` returns at most.
pub const FIND_FILES_RESULTS: u32 = 100;
/// Files `replace_in_files` changes at most.
pub const REPLACE_FILES: u32 = 1000;

/// The files `find_files` found (behaviour 49).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FoundFiles {
    /// Best first.
    pub files: Vec<RemoteEntry>,
    /// Whether it stopped after 20,000 files.
    pub truncated: bool,
}

/// What `replace_in_files` changed (behaviour 51).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ReplaceOutcome {
    /// Files written.
    pub files: u32,
    /// Matches replaced in them.
    pub replacements: u32,
}

/// Whether two characters are the same, ignoring case unless `case_sensitive`.
pub(crate) fn same_char(a: char, b: char, case_sensitive: bool) -> bool {
    a == b || (!case_sensitive && a.to_lowercase().eq(b.to_lowercase()))
}

/// The byte ranges of `needle` in `text`, not overlapping. A needle with a line break, or an empty
/// one, matches nothing, so a match never crosses a line (behaviour 50).
pub(crate) fn match_ranges(text: &str, needle: &[char], case_sensitive: bool) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if needle.is_empty() || needle.iter().any(|c| matches!(c, '\n' | '\r')) {
        return out;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i + needle.len() <= chars.len() {
        let hit = chars[i..i + needle.len()]
            .iter()
            .zip(needle)
            .all(|(&(_, a), &b)| same_char(a, b, case_sensitive));
        if hit {
            let end = chars.get(i + needle.len()).map_or(text.len(), |&(p, _)| p);
            out.push(chars[i].0..end);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// `text` with every range replaced by `with`.
pub(crate) fn replaced(text: &str, ranges: &[Range<usize>], with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for r in ranges {
        out.push_str(&text[at..r.start]);
        out.push_str(with);
        at = r.end;
    }
    out.push_str(&text[at..]);
    out
}

/// The rank of `path` for `query` (lower case), or `None` when it does not match (behaviour 49).
fn rank(query: &[char], path: &str) -> Option<u8> {
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    let q: String = query.iter().collect();
    let in_order = |hay: &str| {
        let mut want = query.iter().peekable();
        for c in hay.chars() {
            if want.peek() == Some(&&c) {
                want.next();
            }
        }
        want.peek().is_none()
    };
    if name.starts_with(&q) {
        Some(0)
    } else if name.contains(&q) {
        Some(1)
    } else if path.contains(&q) {
        Some(2)
    } else if in_order(name) {
        Some(3)
    } else if in_order(&path) {
        Some(4)
    } else {
        None
    }
}

/// What a folder holds, for deleting it: files with their size, links, and folders parents first.
#[derive(Default)]
struct Tree {
    files: Vec<(PathBuf, u64)>,
    links: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}

impl Tree {
    fn walk(&mut self, dir: &Path) -> Result<(), MobileError> {
        self.dirs.push(dir.to_owned());
        for item in fs::read_dir(dir).map_err(|e| io_error(dir, &e))? {
            let path = item.map_err(|e| io_error(dir, &e))?.path();
            let meta = fs::symlink_metadata(&path).map_err(|e| io_error(&path, &e))?;
            if self.files.len() + self.links.len() + self.dirs.len() >= LOCAL_SEARCH_FILES as usize
            {
                return Err(MobileError::Local(format!(
                    "{} holds more than {LOCAL_SEARCH_FILES} entries; delete parts of it first",
                    dir.display()
                )));
            }
            if meta.file_type().is_symlink() {
                self.links.push(path);
            } else if meta.is_dir() {
                self.walk(&path)?;
            } else {
                self.files.push((path, meta.len()));
            }
        }
        Ok(())
    }
}

impl LocalProject {
    /// The project path of a file below the project folder.
    fn key_of(&self, full: &Path) -> String {
        full.strip_prefix(&self.root)
            .unwrap_or(full)
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/")
    }

    /// The new text of a file for a replace, with the number of matches; `None` without a match.
    fn replace_plan(
        &self,
        path: &str,
        needle: &[char],
        with: &str,
        case_sensitive: bool,
    ) -> Result<Option<(Vec<u8>, String, u32)>, MobileError> {
        let (old, text) = self.read_text(path)?;
        let ranges = match_ranges(&text, needle, case_sensitive);
        if ranges.is_empty() {
            return Ok(None);
        }
        let new = replaced(&text, &ranges, with);
        if new.len() as u64 > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge {
                path: Self::normal(path),
                size: new.len() as u64,
            });
        }
        Ok(Some((old, new, ranges.len() as u32)))
    }
}

#[uniffi::export]
impl LocalProject {
    /// The project's files whose path holds the letters of `query` in order, best first
    /// (behaviour 49).
    pub fn find_files(&self, query: String) -> FoundFiles {
        let mut found = FoundFiles {
            files: Vec::new(),
            truncated: false,
        };
        let query: Vec<char> = query.to_lowercase().chars().collect();
        if query.is_empty() {
            return found;
        }
        let mut hits = Vec::new();
        let mut seen = 0u32;
        let mut stack = vec![(self.root.clone(), String::new())];
        'walk: while let Some((dir, base)) = stack.pop() {
            let Ok(items) = fs::read_dir(&dir) else {
                continue;
            };
            for item in items.flatten() {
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
                    stack.push((item.path(), path));
                    continue;
                }
                if seen == LOCAL_SEARCH_FILES {
                    found.truncated = true;
                    break 'walk;
                }
                seen += 1;
                if let Some(r) = rank(&query, &path) {
                    hits.push((r, path, name, meta.len()));
                }
            }
        }
        hits.sort_by(|a, b| (a.0, a.1.len(), &a.1).cmp(&(b.0, b.1.len(), &b.1)));
        found.files = hits
            .into_iter()
            .take(FIND_FILES_RESULTS as usize)
            .map(|(_, path, name, size)| RemoteEntry {
                name,
                path,
                kind: EntryKind::File,
                size,
            })
            .collect();
        found
    }

    /// Replaces `query` in the chosen saved files, each old content kept in the local history
    /// (behaviour 51). Every file is checked before the first is written.
    pub fn replace_in_files(
        &self,
        paths: Vec<String>,
        query: String,
        replacement: String,
        case_sensitive: bool,
    ) -> Result<ReplaceOutcome, MobileError> {
        if paths.len() > REPLACE_FILES as usize {
            return Err(MobileError::Local(format!(
                "{} files chosen; replace in at most {REPLACE_FILES} at a time",
                paths.len()
            )));
        }
        let needle: Vec<char> = query.chars().collect();
        let mut keys: Vec<String> = paths.iter().map(|p| Self::normal(p)).collect();
        keys.sort();
        keys.dedup();
        for key in &keys {
            self.replace_plan(key, &needle, &replacement, case_sensitive)?;
        }
        let mut outcome = ReplaceOutcome {
            files: 0,
            replacements: 0,
        };
        for key in &keys {
            let Some((old, new, n)) =
                self.replace_plan(key, &needle, &replacement, case_sensitive)?
            else {
                continue;
            };
            let full = self.resolve(key)?;
            self.history().record(key, &old, HistoryReason::Replace)?;
            write_atomic(&full, new.as_bytes()).map_err(|e| io_error(&full, &e))?;
            outcome.files += 1;
            outcome.replacements += n;
        }
        Ok(outcome)
    }

    /// Copies a regular file to a new path; an existing target is refused (behaviour 52).
    pub fn copy_file(&self, from: String, to: String) -> Result<(), MobileError> {
        let (src, dst) = (self.resolve(&from)?, self.resolve(&to)?);
        let meta = fs::symlink_metadata(&src).map_err(|e| io_error(&src, &e))?;
        if !meta.is_file() {
            return Err(MobileError::NotAFile(Self::normal(&from)));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge {
                path: Self::normal(&from),
                size: meta.len(),
            });
        }
        let bytes = fs::read(&src).map_err(|e| io_error(&src, &e))?;
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dst)
            .map_err(|e| io_error(&dst, &e))?;
        out.write_all(&bytes)
            .and_then(|()| out.sync_all())
            .map_err(|e| {
                let _ = fs::remove_file(&dst);
                io_error(&dst, &e)
            })
    }

    /// Deletes a folder and all it holds, each file kept in the local history first
    /// (behaviour 53).
    pub fn delete_folder(&self, path: String) -> Result<(), MobileError> {
        let full = self.resolve(&path)?;
        let key = Self::normal(&path);
        if key.is_empty() {
            return Err(MobileError::Local(
                "the project folder cannot be deleted".into(),
            ));
        }
        let meta = fs::symlink_metadata(&full).map_err(|e| io_error(&full, &e))?;
        if !meta.is_dir() {
            return Err(MobileError::Local(format!("{key} is not a folder")));
        }
        let mut tree = Tree::default();
        tree.walk(&full)?;
        if let Some((big, size)) = tree.files.iter().find(|(_, s)| *s > MAX_FILE_BYTES) {
            return Err(MobileError::TooLarge {
                path: self.key_of(big),
                size: *size,
            });
        }
        let total: u64 = tree.files.iter().map(|(_, s)| s).sum();
        if total > HISTORY_BYTES {
            return Err(MobileError::Local(format!(
                "{key} holds {total} bytes, more than the local history keeps \
                 ({HISTORY_BYTES}); delete parts of it first"
            )));
        }
        for (file, _) in &tree.files {
            let bytes = fs::read(file).map_err(|e| io_error(file, &e))?;
            self.history()
                .record(&self.key_of(file), &bytes, HistoryReason::Delete)?;
            fs::remove_file(file).map_err(|e| io_error(file, &e))?;
        }
        for link in &tree.links {
            fs::remove_file(link).map_err(|e| io_error(link, &e))?;
        }
        for dir in tree.dirs.iter().rev() {
            fs::remove_dir(dir).map_err(|e| io_error(dir, &e))?;
        }
        Ok(())
    }
}
