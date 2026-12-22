//! Editing a file of the paired host (`SPEC-0326` v4 behaviours 16 to 18): the document lives in
//! the host's session, the undo history here.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ferris_idea_session::{ClientSession, ErrorCode, TextOp};
use serde_json::json;

use crate::{MAX_FILE_BYTES, MobileError, RemoteProject, lock, too_large};

/// Undo steps an editor keeps.
const UNDO_STEPS: usize = 100;
/// Bytes of text the undo and redo history of one editor keep together.
const UNDO_BYTES: usize = 32 << 20;

/// How a save ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SaveOutcome {
    /// The host file now holds the editor's text.
    Saved,
    /// The host file changed since it was loaded; nothing was written (behaviour 17).
    Conflict,
}

/// What a reload brought.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReloadOutcome {
    /// The text the editor shows now.
    pub text: String,
    /// Another client still has unsaved changes in the file; they stay.
    pub others_unsaved: bool,
}

/// The undo history of an editor, remote or local (`SPEC-0326` v6 behaviour 43).
#[derive(Default)]
pub(crate) struct History {
    /// The text the phone last showed or sent.
    pub(crate) last: String,
    pub(crate) undo: VecDeque<String>,
    pub(crate) redo: Vec<String>,
    /// Cleared because of another client's change; the next undo says so once.
    cleared: bool,
}

impl History {
    fn bytes(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(String::len).sum()
    }

    /// A history showing `text`, with nothing to undo.
    pub(crate) fn showing(text: String) -> Self {
        Self {
            last: text,
            ..Self::default()
        }
    }

    pub(crate) fn push_undo(&mut self, text: String) {
        self.undo.push_back(text);
        while self.undo.len() > UNDO_STEPS || (self.bytes() > UNDO_BYTES && self.undo.len() > 1) {
            self.undo.pop_front();
        }
    }

    fn clear(&mut self) {
        self.cleared = !self.undo.is_empty() || !self.redo.is_empty();
        self.undo.clear();
        self.redo.clear();
    }
}

/// A file open for editing. Calls block; the app makes them off the main thread.
#[derive(uniffi::Object)]
pub struct RemoteEditor {
    project: Arc<RemoteProject>,
    path: String,
    doc: String,
    editable: bool,
    history: Mutex<History>,
}

impl RemoteEditor {
    pub(crate) fn open(
        project: Arc<RemoteProject>,
        path: String,
    ) -> Result<Arc<Self>, MobileError> {
        let editable = project.may("edit");
        let (doc, text) = {
            let mut s = project.session();
            let stat = s.call("fs.stat", json!({ "path": path }))?;
            if stat["kind"].as_str() != Some("file") {
                return Err(MobileError::NotAFile(path));
            }
            let size = stat["size"].as_u64().unwrap_or(0);
            if size > MAX_FILE_BYTES {
                return Err(MobileError::TooLarge { path, size });
            }
            let d = s.open_doc(&path).map_err(|e| match e.code {
                ErrorCode::Invalid if e.message.contains("UTF-8") => {
                    MobileError::NotText(path.clone())
                }
                _ => too_large(e, &path),
            })?;
            (d.doc.clone(), d.text())
        };
        Ok(Arc::new(Self {
            project,
            path,
            doc,
            editable,
            history: Mutex::new(History {
                last: text,
                ..History::default()
            }),
        }))
    }

    pub(crate) fn project(&self) -> &RemoteProject {
        &self.project
    }

    /// The document's id on the host.
    pub(crate) fn doc_id(&self) -> &str {
        &self.doc
    }

    /// The document's text and the phone's local version, after handling what arrived.
    fn current(&self) -> Result<(String, Option<String>), MobileError> {
        self.current_in(&self.project.session())
    }

    /// The document's text and the phone's local version in `s`. A change computed on this text
    /// is sent through the same `s`: taking the session again handles what arrived meanwhile, and
    /// the change would land on a text it was not made on (behaviour 18).
    fn current_in(&self, s: &ClientSession) -> Result<(String, Option<String>), MobileError> {
        let d = s
            .doc(&self.doc)
            .ok_or_else(|| MobileError::Remote(format!("{} is no longer open", self.path)))?;
        Ok((d.text(), d.local_version.clone()))
    }

    /// Sends `target` through `s` as one edit of the document, whose text in `s` is `from`;
    /// returns the text after it.
    fn send(&self, s: &mut ClientSession, from: &str, target: &str) -> Result<String, MobileError> {
        let op = TextOp::diff(from, target);
        if !op.is_noop() {
            s.edit(&self.doc, &op.to_ops())?;
        }
        Ok(s.doc(&self.doc).map(|d| d.text()).unwrap_or_default())
    }

    /// Undo or redo: the text shown now and the step taken become the other list's step.
    fn step(&self, undo: bool) -> Result<Option<String>, MobileError> {
        self.writable()?;
        // The session before the history, everywhere, so two calls never wait on each other.
        let mut s = self.project.session();
        let (text, local) = self.current_in(&s)?;
        let text = local.unwrap_or(text);
        let mut h = lock(&self.history);
        if text != h.last {
            h.clear();
            h.last.clone_from(&text);
        }
        if std::mem::take(&mut h.cleared) {
            return Err(MobileError::HistoryCleared(self.path.clone()));
        }
        let target = if undo {
            h.undo.pop_back()
        } else {
            h.redo.pop()
        };
        let Some(target) = target else {
            return Ok(None);
        };
        let after = self.send(&mut s, &text, &target)?;
        if undo {
            h.redo.push(text);
        } else {
            h.push_undo(text);
        }
        h.last = after.clone();
        Ok(Some(after))
    }

    /// Hands over `text`, typed on `base` (`None`: on the text the core returned last).
    fn typed(&self, base: Option<&str>, text: &str) -> Result<String, MobileError> {
        self.writable()?;
        let mut s = self.project.session();
        let (current, local) = self.current_in(&s)?;
        if local.is_some() {
            return Err(MobileError::Unresolved(self.path.clone()));
        }
        let mut h = lock(&self.history);
        let base = base.unwrap_or(&h.last);
        if text == base {
            return Ok(current);
        }
        let mine = TextOp::diff(base, text);
        let ops = if current == base {
            mine.to_ops()
        } else {
            // Another client changed it after the phone showed it: theirs came first.
            let theirs = TextOp::diff(base, &current);
            let (_, moved) = TextOp::transform(&theirs, &mine)?;
            moved.to_ops()
        };
        if current != h.last {
            h.clear();
        }
        s.edit(&self.doc, &ops)?;
        let after = s.doc(&self.doc).map(|d| d.text()).unwrap_or_default();
        drop(s);
        h.last = after.clone();
        h.push_undo(current);
        h.redo.clear();
        h.cleared = false;
        Ok(after)
    }

    fn writable(&self) -> Result<(), MobileError> {
        if self.editable {
            Ok(())
        } else {
            Err(MobileError::ReadOnly(self.path.clone()))
        }
    }
}

#[uniffi::export]
impl RemoteEditor {
    /// Path in the project.
    pub fn path(&self) -> String {
        self.path.clone()
    }

    /// Whether the host refuses changes from this device (no `edit` right).
    pub fn is_read_only(&self) -> bool {
        !self.editable
    }

    /// The text to show: the phone's local version while one exists (after a reconnection that
    /// found the host file changed), otherwise the document with everyone's changes. A change of
    /// another client clears the undo history (behaviour 18).
    pub fn text(&self) -> Result<String, MobileError> {
        let (text, local) = self.current()?;
        if let Some(local) = local {
            return Ok(local);
        }
        let mut h = lock(&self.history);
        if text != h.last {
            h.clear();
            h.last = text.clone();
        }
        Ok(text)
    }

    /// Whether the phone has a version from before a reconnection that differs from the host's.
    pub fn has_local_version(&self) -> Result<bool, MobileError> {
        Ok(self.current()?.1.is_some())
    }

    /// Unsaved changes on the host's document or a local version.
    pub fn is_modified(&self) -> Result<bool, MobileError> {
        let s = self.project.session();
        Ok(s.doc(&self.doc)
            .is_some_and(|d| d.modified || d.local_version.is_some()))
    }

    /// The user's text: sent as one replacement and one undo step. Changes another client made
    /// meanwhile are kept (the phone's change is moved past them). Returns the text to show.
    pub fn set_text(&self, text: String) -> Result<String, MobileError> {
        self.typed(None, &text)
    }

    /// The user's text like [`RemoteEditor::set_text`], typed on `base`: the text the editor showed
    /// when it was last handed over. An editor in which typing went on while a call ran has not
    /// shown the text that call returned; without `base`, another client's change in it would look
    /// like something the user deleted.
    pub fn type_text(&self, base: String, text: String) -> Result<String, MobileError> {
        self.typed(Some(&base), &text)
    }

    /// Takes back the last step; returns the text, `None` when there is nothing to undo.
    pub fn undo(&self) -> Result<Option<String>, MobileError> {
        self.step(true)
    }

    /// Does an undone step again; `None` when there is nothing to redo.
    pub fn redo(&self) -> Result<Option<String>, MobileError> {
        self.step(false)
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        self.editable && !lock(&self.history).undo.is_empty()
    }

    /// Whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        self.editable && !lock(&self.history).redo.is_empty()
    }

    /// Saves to the host file. Without `overwrite`, a host file changed since it was loaded is a
    /// conflict and nothing is written (behaviour 17).
    pub fn save(&self, overwrite: bool) -> Result<SaveOutcome, MobileError> {
        self.writable()?;
        let mut s = self.project.session();
        let (current, local) = self.current_in(&s)?;
        if let Some(local) = local {
            if !overwrite {
                return Ok(SaveOutcome::Conflict);
            }
            s.take_local_version(&self.doc);
            let after = self.send(&mut s, &current, &local)?;
            lock(&self.history).last = after;
        }
        drop(s);
        match self.project.session().save(&self.doc, overwrite) {
            Ok(_) => Ok(SaveOutcome::Saved),
            Err(e) if e.code == ErrorCode::Conflict => Ok(SaveOutcome::Conflict),
            Err(e) => Err(e.into()),
        }
    }

    /// Shows the host's file again: the document is closed and opened anew, so nothing is
    /// written. The phone's text becomes an undo step (behaviours 17 and 18).
    pub fn reload(&self) -> Result<ReloadOutcome, MobileError> {
        let shown = {
            let (text, local) = self.current()?;
            local.unwrap_or(text)
        };
        let (text, others_unsaved) = {
            let mut s = self.project.session();
            s.take_local_version(&self.doc);
            s.close_doc(&self.doc)?;
            let d = s
                .open_doc(&self.path)
                .map_err(|e| too_large(e, &self.path))?;
            (d.text(), d.modified)
        };
        let mut h = lock(&self.history);
        if shown != text {
            h.push_undo(shown);
        }
        h.redo.clear();
        h.cleared = false;
        h.last = text.clone();
        Ok(ReloadOutcome {
            text,
            others_unsaved,
        })
    }

    /// Closes the document on the host; unsaved changes of this phone are dropped there unless
    /// another client has it open. Not `close`: in Kotlin that name belongs to `AutoCloseable`.
    pub fn close_document(&self) -> Result<(), MobileError> {
        Ok(self.project.session().close_doc(&self.doc)?)
    }
}
