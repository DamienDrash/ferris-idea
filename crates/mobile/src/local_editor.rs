//! Editing a file of a local project (`SPEC-0326` v6 behaviours 43 and 44): the text and its undo
//! history live here, the file on the phone's storage.

use std::fs;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex};

use crate::editor::History;
use crate::history::HistoryReason;
use crate::local::{LOCAL_SEARCH_MATCHES, LocalProject, find_in, io_error, write_atomic};
use crate::local_ops::{match_ranges, replaced};
use crate::{MAX_FILE_BYTES, MobileError, SaveOutcome, SearchMatch, lock};

struct State {
    /// The file's bytes when it was loaded or last saved.
    disk: Vec<u8>,
    /// `history.last` is the text the editor shows.
    history: History,
}

/// A local file open for editing.
#[derive(uniffi::Object)]
pub struct LocalEditor {
    project: Arc<LocalProject>,
    path: String,
    state: Mutex<State>,
}

impl LocalEditor {
    pub(crate) fn open(project: Arc<LocalProject>, path: String) -> Result<Arc<Self>, MobileError> {
        let (disk, text) = project.read_text(&path)?;
        Ok(Arc::new(Self {
            path: LocalProject::normal(&path),
            project,
            state: Mutex::new(State {
                disk,
                history: History::showing(text),
            }),
        }))
    }

    /// Shows `target` as one undo step.
    fn replace(&self, target: String) -> String {
        let mut st = lock(&self.state);
        if st.history.last != target {
            let shown = std::mem::replace(&mut st.history.last, target.clone());
            st.history.push_undo(shown);
            st.history.redo.clear();
        }
        target
    }
}

#[uniffi::export]
impl LocalEditor {
    /// Path in the project.
    pub fn path(&self) -> String {
        self.path.clone()
    }

    /// The text the editor shows.
    pub fn text(&self) -> String {
        lock(&self.state).history.last.clone()
    }

    /// Whether the text differs from the file as loaded or last saved.
    pub fn is_modified(&self) -> bool {
        let st = lock(&self.state);
        st.history.last.as_bytes() != st.disk.as_slice()
    }

    /// The user's text, as one undo step; returns it.
    pub fn set_text(&self, text: String) -> Result<String, MobileError> {
        if text.len() as u64 > MAX_FILE_BYTES {
            return Err(MobileError::TooLarge {
                path: self.path.clone(),
                size: text.len() as u64,
            });
        }
        Ok(self.replace(text))
    }

    /// Takes back the last step; `None` when there is nothing to undo.
    pub fn undo(&self) -> Option<String> {
        let mut st = lock(&self.state);
        let target = st.history.undo.pop_back()?;
        let shown = std::mem::replace(&mut st.history.last, target.clone());
        st.history.redo.push(shown);
        Some(target)
    }

    /// Does an undone step again; `None` when there is nothing to redo.
    pub fn redo(&self) -> Option<String> {
        let mut st = lock(&self.state);
        let target = st.history.redo.pop()?;
        let shown = std::mem::replace(&mut st.history.last, target.clone());
        st.history.push_undo(shown);
        Some(target)
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        !lock(&self.state).history.undo.is_empty()
    }

    /// Whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        !lock(&self.state).history.redo.is_empty()
    }

    /// Writes the text to the file. Without `overwrite`, a file changed or deleted on the phone
    /// since it was loaded (by another app or a sync) is a conflict and nothing is written. The
    /// content a save replaces goes to the local history first.
    pub fn save(&self, overwrite: bool) -> Result<SaveOutcome, MobileError> {
        let full = self.project.resolve(&self.path)?;
        let mut st = lock(&self.state);
        let current = match fs::read(&full) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(io_error(&full, &e)),
        };
        if current.as_deref() != Some(st.disk.as_slice()) && !overwrite {
            return Ok(SaveOutcome::Conflict);
        }
        let text = st.history.last.clone();
        if let Some(old) = current.filter(|old| old.as_slice() != text.as_bytes()) {
            self.project
                .history()
                .record(&self.path, &old, HistoryReason::Save)?;
        }
        write_atomic(&full, text.as_bytes()).map_err(|e| io_error(&full, &e))?;
        st.disk = text.into_bytes();
        Ok(SaveOutcome::Saved)
    }

    /// Shows the file as it is on the phone now; the editor's text becomes an undo step.
    pub fn reload(&self) -> Result<String, MobileError> {
        let (bytes, text) = self.project.read_text(&self.path)?;
        lock(&self.state).disk = bytes;
        Ok(self.replace(text))
    }

    /// The matches of `query` in the editor's text, at most 1000 (v7 behaviour 50).
    pub fn find(&self, query: String, case_sensitive: bool) -> Vec<SearchMatch> {
        let needle: Vec<char> = query.chars().collect();
        if needle.is_empty() {
            return Vec::new();
        }
        find_in(&self.text(), &needle, case_sensitive, LOCAL_SEARCH_MATCHES).0
    }

    /// Replaces every match of `query` as one undo step, without saving; returns how many.
    pub fn replace_all(
        &self,
        query: String,
        replacement: String,
        case_sensitive: bool,
    ) -> Result<u32, MobileError> {
        let text = self.text();
        let needle: Vec<char> = query.chars().collect();
        let ranges = match_ranges(&text, &needle, case_sensitive);
        if !ranges.is_empty() {
            self.set_text(replaced(&text, &ranges, &replacement))?;
        }
        Ok(ranges.len() as u32)
    }

    /// Shows a kept version of the local history as one undo step; saving writes it.
    pub fn restore(&self, id: u64) -> Result<String, MobileError> {
        if !self
            .project
            .local_history(self.path.clone())
            .iter()
            .any(|e| e.id == id)
        {
            return Err(MobileError::Local(format!(
                "version {id} is not one of {}",
                self.path
            )));
        }
        let text = self.project.history_text(id)?;
        Ok(self.replace(text))
    }
}
