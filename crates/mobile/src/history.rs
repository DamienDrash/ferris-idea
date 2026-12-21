//! The local history of a local project (`SPEC-0326` v6 behaviour 44): the content a save or a
//! delete replaced, kept in the app's own folder outside the project.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::MobileError;
use crate::local::{io_error, write_atomic};

/// Versions kept per file.
pub const HISTORY_VERSIONS: usize = 50;
/// Bytes the history of one project keeps in all.
pub const HISTORY_BYTES: u64 = 64 << 20;
const INDEX: &str = "index.json";

/// Why a version was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum HistoryReason {
    /// A save replaced it.
    Save,
    /// The file was deleted.
    Delete,
    /// A replace in files changed it (v7 behaviour 51).
    Replace,
}

/// One kept version of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct HistoryEntry {
    /// Its id within the project's history.
    pub id: u64,
    /// The file's path in the project when it was kept.
    pub path: String,
    /// When it was kept, milliseconds since 1970.
    pub time_ms: u64,
    /// Its size in bytes.
    pub size: u64,
    /// Why it was kept.
    pub reason: HistoryReason,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    next: u64,
    /// Oldest first.
    entries: Vec<HistoryEntry>,
}

pub(crate) struct LocalHistory {
    dir: PathBuf,
    index: Index,
}

impl LocalHistory {
    /// Reads the history in `dir`. A damaged index is reported and left in place.
    pub(crate) fn open(dir: PathBuf) -> Result<Self, MobileError> {
        fs::create_dir_all(&dir).map_err(|e| io_error(&dir, &e))?;
        let file = dir.join(INDEX);
        let index = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
                MobileError::Local(format!(
                    "the local history {} is damaged: {e}",
                    file.display()
                ))
            })?,
            Err(e) if e.kind() == ErrorKind::NotFound => Index::default(),
            Err(e) => return Err(io_error(&file, &e)),
        };
        Ok(Self { dir, index })
    }

    fn blob(&self, id: u64) -> PathBuf {
        self.dir.join(id.to_string())
    }

    fn store(&self) -> Result<(), MobileError> {
        let file = self.dir.join(INDEX);
        let bytes = serde_json::to_vec(&self.index)
            .map_err(|e| MobileError::Local(format!("the local history: {e}")))?;
        write_atomic(&file, &bytes).map_err(|e| io_error(&file, &e))
    }

    /// Keeps `bytes` as a version of `path`, unless the newest version already holds them.
    pub(crate) fn record(
        &mut self,
        path: &str,
        bytes: &[u8],
        reason: HistoryReason,
    ) -> Result<(), MobileError> {
        if let Some(newest) = self.index.entries.iter().rev().find(|e| e.path == path)
            && newest.size == bytes.len() as u64
            && fs::read(self.blob(newest.id)).is_ok_and(|b| b == bytes)
        {
            return Ok(());
        }
        let id = self.index.next;
        let blob = self.blob(id);
        write_atomic(&blob, bytes).map_err(|e| io_error(&blob, &e))?;
        self.index.next += 1;
        let time_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        self.index.entries.push(HistoryEntry {
            id,
            path: path.to_owned(),
            time_ms,
            size: bytes.len() as u64,
            reason,
        });
        self.prune();
        self.store()
    }

    /// Drops the oldest versions past the limits of behaviour 44.
    fn prune(&mut self) {
        let mut drop = Vec::new();
        let mut per_path = std::collections::BTreeMap::<&str, usize>::new();
        for (i, e) in self.index.entries.iter().enumerate().rev() {
            let n = per_path.entry(e.path.as_str()).or_default();
            *n += 1;
            if *n > HISTORY_VERSIONS {
                drop.push(i);
            }
        }
        let mut total: u64 = self.index.entries.iter().map(|e| e.size).sum();
        for (i, e) in self.index.entries.iter().enumerate() {
            if total <= HISTORY_BYTES || i + 1 == self.index.entries.len() {
                break;
            }
            if !drop.contains(&i) {
                drop.push(i);
                total -= e.size;
            }
        }
        drop.sort_unstable();
        for i in drop.into_iter().rev() {
            let e = self.index.entries.remove(i);
            // A blob left behind only costs space; the index no longer names it.
            let _ = fs::remove_file(self.blob(e.id));
        }
    }

    /// The versions of `path`, newest first.
    pub(crate) fn entries(&self, path: &str) -> Vec<HistoryEntry> {
        self.index
            .entries
            .iter()
            .rev()
            .filter(|e| e.path == path)
            .cloned()
            .collect()
    }

    /// The text of a version.
    pub(crate) fn text(&self, id: u64) -> Result<String, MobileError> {
        let entry = self
            .index
            .entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| MobileError::Local(format!("no version {id} in the local history")))?;
        let blob = self.blob(id);
        let bytes = fs::read(&blob).map_err(|e| io_error(&blob, &e))?;
        String::from_utf8(bytes).map_err(|_| MobileError::NotText(entry.path.clone()))
    }

    /// The versions of `from`, or of the files below it, follow a rename to `to`.
    pub(crate) fn rename(&mut self, from: &str, to: &str) -> Result<(), MobileError> {
        let below = format!("{from}/");
        let mut changed = false;
        for e in &mut self.index.entries {
            if e.path == from {
                e.path = to.to_owned();
            } else if let Some(rest) = e.path.strip_prefix(&below) {
                e.path = format!("{to}/{rest}");
            } else {
                continue;
            }
            changed = true;
        }
        if changed { self.store() } else { Ok(()) }
    }
}
