//! Local history of workspace files (`SPEC-0044` v4: bounded log, stable revision ids) and its
//! deleted files (`SPEC-0085` v3).

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::beneath;
use crate::watch::FileChange;

/// Directory of the history, relative to the workspace root.
pub const HISTORY_DIR: &str = ".ferris-idea/history";
/// Largest file that is recorded.
pub const MAX_RECORDED_BYTES: u64 = 2 * 1024 * 1024;

/// The longest line of the log read; ours are far shorter.
const MAX_LINE: u64 = 1024 * 1024;
/// Default retention for [`LocalHistory::prune`].
pub const DEFAULT_RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Entries kept per file, and workspace labels kept, after a compaction (behaviour 8).
pub const MAX_REVISIONS_PER_FILE: usize = 1000;
/// Entries of one file (or workspace labels) that trigger a compaction (behaviour 8).
pub const COMPACT_AT: usize = MAX_REVISIONS_PER_FILE + MAX_REVISIONS_PER_FILE / 4;

/// Most deleted files [`LocalHistory::deleted_below`] lists (`SPEC-0085` behaviour 15).
pub const MAX_DELETED_LISTED: usize = 500;

/// What went wrong with the local history.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    /// Reading or writing failed.
    #[error("local history: {0}")]
    Io(String),
    /// No such revision for the file.
    #[error("no revision {revision} for {path}")]
    NoRevision {
        /// The file.
        path: String,
        /// The revision id asked for.
        revision: usize,
    },
    /// The history keeps no deleted file of that name.
    #[error("no deleted file {0} in the local history")]
    NotDeleted(String),
    /// A restore never writes over what is there.
    #[error("{0} already exists")]
    Exists(String),
    /// The place is not one a deleted file is put back to (`SPEC-0085` behaviour 17).
    #[error("{0} is not restored: {1}")]
    Refused(String, &'static str),
}

fn io<E: std::fmt::Display>(e: E) -> HistoryError {
    HistoryError::Io(e.to_string())
}

/// Why a revision was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RevisionKind {
    /// Content changed (or the file was deleted).
    Change,
    /// A label without new content.
    Label,
    /// Content written by a restore.
    Restore,
}

/// One line of `revisions.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    /// Sequence number (behaviour 9); lines written before v2 have none and count on from the
    /// previous line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<usize>,
    /// Workspace-relative path; `None` for a workspace label.
    path: Option<String>,
    /// Milliseconds since the epoch.
    time: u64,
    /// Content hash; `None` for a deletion or a label.
    hash: Option<String>,
    /// Size in bytes of the content.
    #[serde(default)]
    size: u64,
    /// Label text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    kind: RevisionKind,
}

/// A revision as listed for a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Revision {
    /// Id within the history; never changes (behaviour 9).
    pub id: usize,
    /// Milliseconds since the epoch.
    pub time: u64,
    /// Size in bytes (0 for deletions and labels).
    pub size: u64,
    /// Label, if any.
    pub label: Option<String>,
    /// Kind of revision.
    pub kind: RevisionKind,
    /// Whether the file was deleted at this point.
    pub deleted: bool,
    /// Whether this is a workspace-wide label.
    pub workspace_label: bool,
}

/// A deleted file that can be restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeletedFile {
    /// Workspace-relative path, with `/`.
    pub path: String,
    /// When it was deleted, in milliseconds since the epoch; for a deletion that was not noted,
    /// the time of its last revision.
    pub time: u64,
    /// The revision that holds what comes back.
    pub revision: usize,
    /// Its size in bytes.
    pub size: u64,
}

/// The answer of [`LocalHistory::deleted_below`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeletedFiles {
    /// Newest deletion first.
    pub files: Vec<DeletedFile>,
    /// Whether there are more than [`MAX_DELETED_LISTED`].
    pub more: bool,
}

/// Why `path` is no place to put a deleted file back to, if it is none.
fn unfit(path: &str) -> Option<&'static str> {
    let parts = Path::new(path).components();
    if path.is_empty() || !parts.clone().all(|c| matches!(c, Component::Normal(_))) {
        return Some("not a plain path inside the project");
    }
    // Any case: some disks do not tell them apart.
    let own = |c: Component| {
        let name = c.as_os_str();
        name.eq_ignore_ascii_case(".git") || name.eq_ignore_ascii_case(".ferris-idea")
    };
    { parts }
        .any(own)
        .then_some("it lies in .git or .ferris-idea")
}

/// The local history of one workspace.
pub struct LocalHistory {
    root: PathBuf,
    /// The history is reached beneath this folder, no part of `place` a link (`SPEC-0317`
    /// behaviour 18b).
    base: PathBuf,
    /// Where it is there.
    place: PathBuf,
    entries: Vec<Entry>,
    /// How far the log has been read, for [`LocalHistory::refresh`].
    read: u64,
    /// The last line read, which ends there. A log another holder rewrote has something else in that
    /// place; the file's number does not tell on every system (behaviour 8a).
    last: Vec<u8>,
}

/// Whether `last` still ends at `end` in `file`, which is left there.
fn ends_with_line(file: &mut std::fs::File, end: u64, last: &[u8]) -> std::io::Result<bool> {
    file.seek(SeekFrom::Start(end.saturating_sub(last.len() as u64)))?;
    let mut there = Vec::with_capacity(last.len());
    file.take(last.len() as u64).read_to_end(&mut there)?;
    Ok(there == last)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl LocalHistory {
    /// Opens (or creates) the history of the workspace at `root` (behaviour 1).
    pub fn open(root: &Path) -> Result<Self, HistoryError> {
        let dir = root.join(HISTORY_DIR);
        std::fs::create_dir_all(dir.join("objects")).map_err(io)?;
        // Of this machine's user, who may have put the history elsewhere with a link.
        let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
        Self::at(root, dir, PathBuf::new())
    }

    /// Records `contents`, which `path` had one after the other, in the history at `place` beneath
    /// the project folder `root` (canonical; no part of `place` a link): nothing is read or
    /// written outside of it, whatever its programs do meanwhile (`SPEC-0317` behaviour 18b).
    pub fn record_saved(
        root: &Path,
        place: &Path,
        path: &str,
        contents: &[&[u8]],
    ) -> Result<(), HistoryError> {
        let mut history = Self::at(root, root.to_path_buf(), place.to_path_buf())?;
        for bytes in contents {
            if bytes.len() as u64 <= MAX_RECORDED_BYTES {
                history.add(path, now_ms(), RevisionKind::Change, Some(bytes))?;
            }
        }
        Ok(())
    }

    /// The history at `place` beneath the project folder `root`, both as for [`Self::record_saved`].
    pub fn beneath(root: &Path, place: &Path) -> Result<Self, HistoryError> {
        Self::at(root, root.to_path_buf(), place.to_path_buf())
    }

    /// Records what `files` (relative to `folder`) hold on the disk and labels it `label`, before
    /// something throws it away (`SPEC-0063` v16 behaviour 27). Gives back the files whose contents
    /// are not kept: too large, outside of the project, no regular file, or not read or written. A
    /// file that is not there has nothing to lose.
    pub fn keep(&mut self, folder: &Path, files: &[String], label: &str) -> Vec<String> {
        let kept = |file: &&String, history: &mut Self| {
            let file = folder.join(file.as_str());
            if let Err(e) = std::fs::symlink_metadata(&file)
                && beneath::is_gone(&e)
            {
                return true;
            }
            let Ok(place) = file.strip_prefix(&history.root) else {
                return false;
            };
            let path = place.to_string_lossy().replace('\\', "/");
            let read = beneath::Entry::inside(&history.root, place, false)
                .and_then(|e| e.read(MAX_RECORDED_BYTES));
            read.is_ok_and(|(_, bytes)| {
                history
                    .add(&path, now_ms(), RevisionKind::Change, Some(&bytes))
                    .and_then(|_| history.label_once(&path, label))
                    .is_ok()
            })
        };
        files.iter().filter(|f| !kept(f, self)).cloned().collect()
    }

    /// Labels the newest contents of `path`, once however often it is asked for.
    fn label_once(&mut self, path: &str, label: &str) -> Result<(), HistoryError> {
        let newest = self
            .entries
            .iter()
            .rev()
            .find(|e| e.path.as_deref() == Some(path));
        if newest.is_some_and(|e| e.label.as_deref() == Some(label)) {
            return Ok(());
        }
        self.append(Entry {
            id: None,
            path: Some(path.to_owned()),
            time: now_ms(),
            hash: None,
            size: 0,
            label: Some(label.to_owned()),
            kind: RevisionKind::Label,
        })
    }

    fn at(root: &Path, base: PathBuf, place: PathBuf) -> Result<Self, HistoryError> {
        let mut history = Self {
            root: root.to_path_buf(),
            base,
            place,
            entries: Vec::new(),
            read: 0,
            last: Vec::new(),
        };
        history.refresh()?;
        Ok(history)
    }

    fn log(&self) -> std::io::Result<beneath::Entry> {
        beneath::Entry::inside(&self.base, &self.place.join("revisions.jsonl"), true)
    }

    fn objects(&self) -> std::io::Result<beneath::Entry> {
        beneath::Entry::inside(&self.base, &self.place.join("objects"), true)
    }

    /// The stored contents `hash`, which a damaged log may name as anything.
    fn object(&self, hash: &str) -> std::io::Result<beneath::Entry> {
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(std::io::Error::other("a damaged entry names no contents"));
        }
        let place = self.place.join("objects").join(hash);
        beneath::Entry::inside(&self.base, &place, true)
    }

    /// Reads what other processes appended to the log since it was last read, or the whole log
    /// again when it was replaced by a compaction, so a long-lived holder stays current without
    /// parsing the whole log for every request (behaviour 8).
    pub fn refresh(&mut self) -> Result<(), HistoryError> {
        let mut file = match self.log().and_then(|log| log.open()) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.entries.clear();
                self.read = 0;
                self.last.clear();
                return Ok(());
            }
            Err(e) => return Err(io(e)),
        };
        let len = file.metadata().map_err(io)?.len();
        if len < self.read || !ends_with_line(&mut file, self.read, &self.last).map_err(io)? {
            self.entries.clear();
            self.read = 0;
            self.last.clear();
            file.seek(SeekFrom::Start(0)).map_err(io)?;
        }
        if len == self.read {
            return Ok(());
        }
        let mut next = self.next_id();
        // Line by line, without a copy of the whole log (behaviour 8).
        let mut reader = std::io::BufReader::new(file.take(len - self.read));
        let mut line = Vec::new();
        loop {
            line.clear();
            let mut one = std::io::Read::take(&mut reader, MAX_LINE);
            let n = one.read_until(b'\n', &mut line).map_err(io)?;
            // A line still being written is read next time.
            if n == 0 || line.last() != Some(&b'\n') {
                break;
            }
            self.read += n as u64;
            self.last.clone_from(&line);
            // A damaged line is skipped, not the whole history (behaviour 6).
            let Ok(mut entry) = serde_json::from_slice::<Entry>(&line) else {
                continue;
            };
            let id = entry.id.unwrap_or(next);
            // Our own appends are already known.
            if id < next {
                continue;
            }
            entry.id = Some(id);
            next = id + 1;
            self.entries.push(entry);
        }
        Ok(())
    }

    fn next_id(&self) -> usize {
        self.entries
            .last()
            .and_then(|e| e.id)
            .map_or(0, |id| id + 1)
    }

    fn append(&mut self, mut entry: Entry) -> Result<(), HistoryError> {
        // Numbers on from what other processes appended meanwhile.
        self.refresh()?;
        entry.id = Some(self.next_id());
        let mut line = serde_json::to_string(&entry).map_err(io)?;
        line.push('\n');
        self.log()
            .and_then(|log| log.append(line.as_bytes()))
            .map_err(io)?;
        let path = entry.path.clone();
        let time = entry.time;
        self.entries.push(entry);
        let same = self.entries.iter().filter(|e| e.path == path).count();
        if same > COMPACT_AT {
            self.compact(DEFAULT_RETENTION, time)?;
        }
        Ok(())
    }

    fn store(&self, bytes: &[u8]) -> Result<String, HistoryError> {
        let h = hash(bytes);
        let object = self.object(&h).map_err(io)?;
        if !object.stat().is_ok_and(|m| m.regular) {
            object.replace(bytes).map_err(io)?;
        }
        Ok(h)
    }

    /// Latest content state of `path`: `Some(Some(hash))`, `Some(None)` if deleted, `None` if unknown.
    fn latest(&self, path: &str) -> Option<Option<&str>> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.path.as_deref() == Some(path) && e.kind != RevisionKind::Label)
            .map(|e| e.hash.as_deref())
    }

    /// Records the current state of `path` at `time`; returns whether a revision was added (behaviour 2).
    pub fn record_at(&mut self, path: &str, time: u64) -> Result<bool, HistoryError> {
        self.record_kind(path, time, RevisionKind::Change)
    }

    fn record_kind(
        &mut self,
        path: &str,
        time: u64,
        kind: RevisionKind,
    ) -> Result<bool, HistoryError> {
        let file = self.root.join(path);
        let bytes = match std::fs::metadata(&file) {
            Ok(m) if m.is_file() => {
                if m.len() > MAX_RECORDED_BYTES {
                    return Ok(false);
                }
                Some(std::fs::read(&file).map_err(io)?)
            }
            Ok(_) => return Ok(false),
            Err(_) => None,
        };
        self.add(path, time, kind, bytes.as_deref())
    }

    /// Records `bytes` as the contents of `path`, `None` when it is gone.
    fn add(
        &mut self,
        path: &str,
        time: u64,
        kind: RevisionKind,
        bytes: Option<&[u8]>,
    ) -> Result<bool, HistoryError> {
        self.refresh()?;
        let hash = bytes.map(|b| self.store(b)).transpose()?;
        let size = bytes.map_or(0, |b| b.len() as u64);
        match self.latest(path) {
            Some(last) if last == hash.as_deref() => return Ok(false),
            // Never seen and not there: nothing to remember.
            None if hash.is_none() => return Ok(false),
            _ => {}
        }
        self.append(Entry {
            id: None,
            path: Some(path.to_owned()),
            time,
            hash,
            size,
            label: None,
            kind,
        })?;
        Ok(true)
    }

    /// Records the current state of `path` now.
    pub fn record(&mut self, path: &str) -> Result<bool, HistoryError> {
        self.record_at(path, now_ms())
    }

    /// Records the files of watcher changes; returns how many revisions were added.
    pub fn record_changes(&mut self, changes: &[FileChange]) -> Result<usize, HistoryError> {
        let time = now_ms();
        let mut added = 0;
        for change in changes {
            let mut paths = vec![change.path()];
            if let FileChange::Renamed { from, .. } = change {
                paths.push(from);
            }
            for path in paths {
                let path = path.to_string_lossy().replace('\\', "/");
                added += usize::from(self.record_at(&path, time)?);
            }
        }
        Ok(added)
    }

    /// Puts a label on `path`, or on the whole workspace when `None` (behaviour 3).
    pub fn put_label_at(
        &mut self,
        path: Option<&str>,
        label: &str,
        time: u64,
    ) -> Result<(), HistoryError> {
        if let Some(p) = path {
            self.record_at(p, time)?;
        }
        self.append(Entry {
            id: None,
            path: path.map(str::to_owned),
            time,
            hash: None,
            size: 0,
            label: Some(label.to_owned()),
            kind: RevisionKind::Label,
        })
    }

    /// Revisions of `path`, newest first, with workspace labels (behaviour 4).
    pub fn revisions(&self, path: &str) -> Vec<Revision> {
        let first = self
            .entries
            .iter()
            .position(|e| e.path.as_deref() == Some(path));
        let mut out: Vec<Revision> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                e.path.as_deref() == Some(path)
                    || (e.path.is_none() && first.is_some_and(|f| *i > f))
            })
            .map(|(i, e)| Revision {
                id: e.id.unwrap_or(i),
                time: e.time,
                size: e.size,
                label: e.label.clone(),
                kind: e.kind,
                deleted: e.kind != RevisionKind::Label && e.hash.is_none(),
                workspace_label: e.path.is_none(),
            })
            .collect();
        out.reverse();
        out
    }

    fn entry(&self, path: &str, revision: usize) -> Result<&Entry, HistoryError> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.id == Some(revision))
            .filter(|e| e.path.as_deref() == Some(path) && e.kind != RevisionKind::Label)
            .ok_or_else(|| HistoryError::NoRevision {
                path: path.to_owned(),
                revision,
            })
    }

    /// Content of a revision; `None` for a deletion.
    pub fn content(&self, path: &str, revision: usize) -> Result<Option<Vec<u8>>, HistoryError> {
        match &self.entry(path, revision)?.hash {
            Some(h) => self
                .object(h)
                .and_then(|o| o.read(MAX_RECORDED_BYTES))
                .map(|(_, bytes)| Some(bytes))
                .map_err(io),
            None => Ok(None),
        }
    }

    /// Restores `path` to `revision` (behaviour 5).
    pub fn restore_at(
        &mut self,
        path: &str,
        revision: usize,
        time: u64,
    ) -> Result<(), HistoryError> {
        // Before anything is read or recorded through it.
        self.guard(path)?;
        let content = self.content(path, revision)?;
        // Keep what is there now, so the restore can be undone.
        self.record_at(path, time)?;
        match content {
            Some(bytes) => self
                .beneath_root(path, true)
                .and_then(|file| file.replace(&bytes))
                .map_err(io)?,
            // Only a file: `remove` would take a folder with everything in it.
            None => match self.beneath_root(path, false) {
                Ok(file) if file.stat().is_ok_and(|m| m.kind != "dir") => {
                    file.remove().map_err(io)?;
                }
                Ok(file) if file.exists() => return Err(io("a folder has that name")),
                _ => {}
            },
        }
        self.record_kind(path, time, RevisionKind::Restore)?;
        Ok(())
    }

    /// Restores `path` to `revision` now.
    pub fn restore(&mut self, path: &str, revision: usize) -> Result<(), HistoryError> {
        self.restore_at(path, revision, now_ms())
    }

    /// Per file, the index of its latest contents or deletion, and of its latest contents.
    fn states(&self) -> BTreeMap<&str, (usize, Option<usize>)> {
        let mut states: BTreeMap<&str, (usize, Option<usize>)> = BTreeMap::new();
        for (i, e) in self.entries.iter().enumerate() {
            if let (Some(p), true) = (e.path.as_deref(), e.kind != RevisionKind::Label) {
                let state = states.entry(p).or_insert((i, None));
                state.0 = i;
                if e.hash.is_some() {
                    state.1 = Some(i);
                }
            }
        }
        states
    }

    /// The deleted files below `folder` (workspace-relative; empty for the whole project), which
    /// need not exist any more (`SPEC-0085` behaviour 15).
    pub fn deleted_below(&self, folder: &str) -> DeletedFiles {
        let folder = folder.trim_end_matches('/');
        let mut found: Vec<(u64, usize, &str, &Entry)> = self
            .states()
            .into_iter()
            .filter(|(path, _)| {
                folder.is_empty()
                    || path
                        .strip_prefix(folder)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            .filter_map(|(path, (last, kept))| {
                Some((self.entries[last].time, last, path, &self.entries[kept?]))
            })
            .collect();
        found.sort_unstable_by_key(|f| std::cmp::Reverse((f.0, f.1)));
        // The disk is asked last and only until the list is full.
        let mut files: Vec<DeletedFile> = found
            .into_iter()
            .filter(|(_, _, path, _)| {
                unfit(path).is_none()
                    && std::fs::symlink_metadata(self.root.join(path))
                        .is_err_and(|e| beneath::is_gone(&e))
            })
            .take(MAX_DELETED_LISTED + 1)
            .map(|(time, _, path, kept)| DeletedFile {
                path: path.to_owned(),
                time,
                revision: kept.id.unwrap_or_default(),
                size: kept.size,
            })
            .collect();
        let more = files.len() > MAX_DELETED_LISTED;
        files.truncate(MAX_DELETED_LISTED);
        DeletedFiles { files, more }
    }

    /// Refuses a place nothing is restored to (`SPEC-0085` behaviour 17).
    fn guard(&self, path: &str) -> Result<(), HistoryError> {
        let refused = |why| HistoryError::Refused(path.to_owned(), why);
        if let Some(why) = unfit(path) {
            return Err(refused(why));
        }
        let mut on_the_way = self.root.clone();
        for part in Path::new(path) {
            on_the_way.push(part);
            if std::fs::symlink_metadata(&on_the_way).is_ok_and(|m| m.is_symlink()) {
                return Err(refused("a link is on the way"));
            }
        }
        Ok(())
    }

    /// `path` beneath the project folder, following no link, whatever changed since the look of
    /// [`LocalHistory::guard`].
    fn beneath_root(&self, path: &str, make: bool) -> std::io::Result<beneath::Entry> {
        let root = std::fs::canonicalize(&self.root)?;
        beneath::Entry::inside(&root, Path::new(path), make)
    }

    /// Puts the deleted file `path` back as it last was (`SPEC-0085` behaviours 16 and 17).
    pub fn restore_deleted(&mut self, path: &str) -> Result<(), HistoryError> {
        self.guard(path)?;
        self.refresh()?;
        let revision = self
            .states()
            .get(path)
            .and_then(|(_, kept)| self.entries[(*kept)?].id)
            .ok_or_else(|| HistoryError::NotDeleted(path.to_owned()))?;
        if std::fs::symlink_metadata(self.root.join(path)).is_ok() {
            return Err(HistoryError::Exists(path.to_owned()));
        }
        let bytes = self.content(path, revision)?.unwrap_or_default();
        let time = now_ms();
        self.record_at(path, time)?;
        let file = self.beneath_root(path, true).map_err(io)?;
        if let Err(e) = file.create(&bytes) {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                return Err(HistoryError::Exists(path.to_owned()));
            }
            // Half a file would stand in the way of the next try.
            let _ = file.remove();
            return Err(io(e));
        }
        self.record_kind(path, time, RevisionKind::Restore)?;
        Ok(())
    }

    /// Drops revisions older than `retention` before `now` (keeping each file's latest), all but
    /// the newest [`MAX_REVISIONS_PER_FILE`] entries per file and workspace labels, and
    /// unreferenced contents; returns how many revisions were removed (behaviours 6 and 8).
    pub fn prune_at(&mut self, retention: Duration, now: u64) -> Result<usize, HistoryError> {
        self.compact(retention, now)
    }

    fn compact(&mut self, retention: Duration, now: u64) -> Result<usize, HistoryError> {
        let cutoff = now.saturating_sub(retention.as_millis() as u64);
        // Each file's latest; of a file deleted lately also what it held (behaviour 6).
        let mut keep = HashSet::new();
        for (last, kept) in self.states().into_values() {
            keep.insert(last);
            if self.entries[last].time >= cutoff {
                keep.extend(kept);
            }
        }
        // Newest first: how many entries of the same file (or workspace labels) came later.
        let mut seen: BTreeMap<Option<&str>, usize> = BTreeMap::new();
        let mut within = vec![false; self.entries.len()];
        for (i, e) in self.entries.iter().enumerate().rev() {
            let n = seen.entry(e.path.as_deref()).or_default();
            within[i] = *n < MAX_REVISIONS_PER_FILE;
            *n += 1;
        }
        let before = self.entries.len();
        let kept: Vec<Entry> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(i, e)| keep.contains(i) || (within[*i] && e.time >= cutoff))
            .map(|(_, e)| e.clone())
            .collect();
        let removed = before - kept.len();
        let mut text = String::new();
        let mut last = String::new();
        for e in &kept {
            last = serde_json::to_string(e).map_err(io)?;
            last.push('\n');
            text.push_str(&last);
        }
        let log = self.log().map_err(io)?;
        log.replace(text.as_bytes()).map_err(io)?;
        // What was written, not what is there by now: others may have added to it already.
        self.read = text.len() as u64;
        self.last = last.into_bytes();
        self.entries = kept;
        let used: HashSet<&str> = self
            .entries
            .iter()
            .filter_map(|e| e.hash.as_deref())
            .collect();
        let objects = self.objects().map_err(io)?;
        for (name, meta) in objects.list().map_err(io)? {
            if meta.kind != "dir" && !used.contains(name.to_string_lossy().as_ref()) {
                let place = objects.place.join(name);
                beneath::Entry::inside(&self.base, &place, false)
                    .and_then(|object| object.remove())
                    .map_err(io)?;
            }
        }
        Ok(removed)
    }

    /// Number of stored contents.
    pub fn object_count(&self) -> usize {
        self.objects().and_then(|o| o.list()).map_or(0, |o| o.len())
    }
}
