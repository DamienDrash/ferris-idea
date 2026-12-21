//! Who wrote which line: the attribution of agent writes (`SPEC-0340` v6 behaviours 56–58,
//! ROADMAP M11.5).
//!
//! Per file the record keeps the line hashes of the text after the last agent write, each with
//! its author or none. The authors of a text are found by matching the record's lines to the
//! text's lines in order, so an undo that takes an agent's lines away and a redo that brings them
//! back need no bookkeeping, and saving or restarting changes nothing. No line text is stored.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use similar::DiffOp;

use crate::change_set::{ChangeSetError, now_ms};

/// Where a workspace keeps the records (behaviour 56).
pub const ATTRIBUTION_FILE: &str = ".ferris-idea/attribution.json";
/// Files with a record kept per workspace (behaviour 56).
pub const MAX_FILES: usize = 1000;
/// How long a write waits for another one to finish with the records (behaviour 56).
pub const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Who wrote a line (behaviour 56).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    /// The agent: MCP client name and version, or a set's agent.
    pub agent: String,
    /// The MCP session, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The change set the lines came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_set: Option<String>,
    /// When it wrote them, in milliseconds since the epoch.
    pub time: u64,
}

/// The record of one file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    /// The authors the lines name.
    pub authors: Vec<Author>,
    /// Per line of the text after the last write: its hash and its author's index.
    pub lines: Vec<(String, Option<usize>)>,
    /// When the record last changed, in milliseconds since the epoch.
    pub updated: u64,
}

/// Consecutive lines with the same author: 1-based, inclusive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    /// First line.
    pub start: usize,
    /// Last line.
    pub end: usize,
    /// Who wrote them.
    #[serde(flatten)]
    pub author: Author,
}

/// The hash of each line of `text`, without its line end (behaviour 56).
pub fn line_hashes(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| {
            Sha256::digest(l.as_bytes())
                .iter()
                .take(8)
                .map(|b| format!("{b:02x}"))
                .collect()
        })
        .collect()
}

/// For each line of `old`, the line of `new` it is kept as.
fn kept(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let mut map = vec![None; old.len()];
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, old, new) {
        if let DiffOp::Equal {
            old_index,
            new_index,
            len,
        } = op
        {
            for k in 0..len {
                map[old_index + k] = Some(new_index + k);
            }
        }
    }
    map
}

impl FileRecord {
    /// The author of each line of `text` (behaviour 57).
    pub fn view(&self, text: &str) -> Vec<Option<&Author>> {
        let current = line_hashes(text);
        let recorded: Vec<String> = self.lines.iter().map(|(h, _)| h.clone()).collect();
        let mut out = vec![None; current.len()];
        for (i, to) in kept(&recorded, &current).into_iter().enumerate() {
            if let Some(to) = to {
                out[to] = self.lines[i].1.and_then(|a| self.authors.get(a));
            }
        }
        out
    }

    /// Records a write of `author` from `before` (`None`: a new file) to `after` (behaviour 58):
    /// unchanged lines keep their authors, added and changed lines get `author`.
    pub fn record(&mut self, before: Option<&str>, after: &str, author: Author) {
        let before_authors: Vec<Option<Author>> = before
            .map(|b| self.view(b).into_iter().map(|a| a.cloned()).collect())
            .unwrap_or_default();
        let old = before.map(line_hashes).unwrap_or_default();
        let new = line_hashes(after);
        let mut authors_of: Vec<Option<Author>> = vec![Some(author); new.len()];
        for (i, to) in kept(&old, &new).into_iter().enumerate() {
            if let Some(to) = to {
                authors_of[to] = before_authors[i].clone();
            }
        }
        let mut authors: Vec<Author> = Vec::new();
        let lines = new
            .into_iter()
            .zip(authors_of)
            .map(|(hash, author)| {
                let index = author.map(|a| match authors.iter().position(|x| *x == a) {
                    Some(i) => i,
                    None => {
                        authors.push(a);
                        authors.len() - 1
                    }
                });
                (hash, index)
            })
            .collect();
        *self = FileRecord {
            authors,
            lines,
            updated: now_ms(),
        };
    }

    /// The spans of consecutive lines of `text` with the same author.
    pub fn spans(&self, text: &str) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        for (i, author) in self.view(text).into_iter().enumerate() {
            let Some(author) = author else { continue };
            match out.last_mut() {
                Some(s) if s.end == i && s.author == *author => s.end = i + 1,
                _ => out.push(Span {
                    start: i + 1,
                    end: i + 1,
                    author: author.clone(),
                }),
            }
        }
        out
    }
}

/// The records of one workspace (behaviour 56).
pub struct AttributionStore {
    file: PathBuf,
}

impl AttributionStore {
    /// The store of the workspace at `root`.
    pub fn of(root: &Path) -> Self {
        Self {
            file: root.join(ATTRIBUTION_FILE),
        }
    }

    /// Every record by workspace-relative path; none when the file does not exist.
    pub fn load(&self) -> Result<BTreeMap<String, FileRecord>, ChangeSetError> {
        match std::fs::read_to_string(&self.file) {
            Ok(t) => serde_json::from_str(&t)
                .map_err(|e| ChangeSetError::Io(format!("{ATTRIBUTION_FILE}: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(ChangeSetError::Io(format!("{ATTRIBUTION_FILE}: {e}"))),
        }
    }

    /// The record of `path`, if any.
    pub fn get(&self, path: &str) -> Result<Option<FileRecord>, ChangeSetError> {
        Ok(self.load()?.remove(path))
    }

    /// Records a write of `path` (see [`FileRecord::record`]) and keeps at most [`MAX_FILES`]
    /// records, dropping the longest unchanged.
    pub fn record(
        &self,
        path: &str,
        before: Option<&str>,
        after: &str,
        author: Author,
    ) -> Result<(), ChangeSetError> {
        // Calls of one server run side by side and several servers share a workspace: each
        // reads, changes and writes the records under one lock, so none is lost.
        let _held = self.locked()?;
        let mut all = self.load()?;
        let entry = all.entry(path.to_owned()).or_default();
        // A new file starts a new record (behaviour 58).
        if before.is_none() {
            *entry = FileRecord::default();
        }
        entry.record(before, after, author);
        while all.len() > MAX_FILES {
            let oldest = all
                .iter()
                .filter(|(p, _)| p.as_str() != path)
                .min_by_key(|(p, r)| (r.updated, (*p).clone()))
                .map(|(p, _)| p.clone());
            match oldest {
                Some(p) => all.remove(&p),
                None => break,
            };
        }
        self.save(&all)
    }

    /// Takes the advisory lock beside the records, waiting at most [`LOCK_WAIT`]; the system
    /// frees it when the returned file is closed or its process ends.
    fn locked(&self) -> Result<std::fs::File, ChangeSetError> {
        let io = |e: std::io::Error| ChangeSetError::Io(format!("{ATTRIBUTION_FILE}.lock: {e}"));
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let at = self.file.with_extension("json.lock");
        let f = ferris_idea_core::private_fs::open(
            &at,
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true),
        )
        .map_err(io)?;
        let start = std::time::Instant::now();
        loop {
            match f.try_lock() {
                Ok(()) => return Ok(f),
                Err(std::fs::TryLockError::WouldBlock) if start.elapsed() < LOCK_WAIT => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    return Err(ChangeSetError::Io(format!(
                        "{ATTRIBUTION_FILE}.lock was not free within {} s",
                        LOCK_WAIT.as_secs()
                    )));
                }
                Err(std::fs::TryLockError::Error(e)) => return Err(io(e)),
            }
        }
    }

    /// Writes the records owner-only and whole: a reader sees the old file or the new one.
    fn save(&self, all: &BTreeMap<String, FileRecord>) -> Result<(), ChangeSetError> {
        use std::io::Write as _;
        let io = |e: std::io::Error| ChangeSetError::Io(format!("{ATTRIBUTION_FILE}: {e}"));
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let text = serde_json::to_string(all).map_err(|e| ChangeSetError::Io(e.to_string()))?;
        let tmp = self.file.with_extension("json.tmp");
        let _ = std::fs::remove_file(&tmp);
        let written = ferris_idea_core::private_fs::create_new(&tmp)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .and_then(|()| std::fs::rename(&tmp, &self.file));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        written.map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(name: &str) -> Author {
        Author {
            agent: name.into(),
            session: Some("s1".into()),
            change_set: None,
            time: 1,
        }
    }

    fn names(r: &FileRecord, text: &str) -> Vec<Option<String>> {
        r.view(text)
            .into_iter()
            .map(|a| a.map(|a| a.agent.clone()))
            .collect()
    }

    /// AK-14: the agent's lines carry the agent across a person's edit, an undo and a redo; a
    /// second agent keeps the first one's untouched lines.
    #[test]
    fn authors_follow_the_text_through_edit_undo_and_redo() {
        let base = "a\nb\nc\n";
        let written = "a\nB1\nB2\nc\nd\n";
        let mut r = FileRecord::default();
        r.record(Some(base), written, agent("x"));
        let x = Some("x".to_owned());
        assert_eq!(
            names(&r, written),
            vec![None, x.clone(), x.clone(), None, x.clone()]
        );
        // The person changes one of the agent's lines.
        assert_eq!(
            names(&r, "a\nB1\nmine\nc\nd\n"),
            vec![None, x.clone(), None, None, x.clone()]
        );
        // Undo: the base has no agent line; redo: they are back.
        assert_eq!(names(&r, base), vec![None, None, None]);
        assert_eq!(names(&r, written)[1], x);
        // A second agent changes the last line only.
        r.record(Some(written), "a\nB1\nB2\nc\ne\n", agent("y"));
        assert_eq!(
            names(&r, "a\nB1\nB2\nc\ne\n"),
            vec![None, x.clone(), x.clone(), None, Some("y".into())]
        );
        let spans = r.spans("a\nB1\nB2\nc\ne\n");
        assert_eq!(
            spans
                .iter()
                .map(|s| (s.start, s.end, s.author.agent.as_str()))
                .collect::<Vec<_>>(),
            vec![(2, 3, "x"), (5, 5, "y")]
        );
        // A new file is the agent's whole.
        let mut n = FileRecord::default();
        n.record(None, "1\n2\n", agent("z"));
        assert_eq!(n.spans("1\n2\n")[0].end, 2);
        // No line text is kept.
        let json = serde_json::to_string(&r).unwrap();
        assert!(!json.contains("B1"), "{json}");
    }

    /// Behaviour 56: writes that run side by side, from calls of one server or from several
    /// servers of the workspace, lose no record, and the records are the owner's only.
    #[test]
    fn writes_side_by_side_keep_every_record() {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-attribution-race-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    let store = AttributionStore::of(&dir);
                    for i in 0..25 {
                        store
                            .record(&format!("t{t}/f{i}.txt"), None, "x\n", agent("a"))
                            .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let store = AttributionStore::of(&dir);
        assert_eq!(store.load().unwrap().len(), 8 * 25);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(ATTRIBUTION_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AK-14: the store keeps at most MAX_FILES records, the longest unchanged going first.
    #[test]
    fn the_store_keeps_the_newest_records() {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-attribution-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let store = AttributionStore::of(&dir);
        let mut all = BTreeMap::new();
        for i in 0..MAX_FILES {
            let mut r = FileRecord::default();
            r.record(None, "x\n", agent("a"));
            r.updated = i as u64;
            all.insert(format!("f{i:04}"), r);
        }
        store.save(&all).unwrap();
        store.record("new.txt", None, "y\n", agent("b")).unwrap();
        let kept = store.load().unwrap();
        assert_eq!(kept.len(), MAX_FILES);
        assert!(!kept.contains_key("f0000"));
        assert!(kept.contains_key("f0001") && kept.contains_key("new.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
