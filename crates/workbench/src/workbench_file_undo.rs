//! Undo and redo of the project tree's file operations in the window (`SPEC-0275` v16 behaviours
//! 38–43, v22 behaviours 38 and 49, `SPEC-0057` v8 behaviour 29): the question before a step is taken, what the window
//! follows afterwards (tabs, tree, status), the Edit menu's titles, and the MCP tool
//! `file_operation_undo`. The history itself and its checks are `ferris_idea_core::file_undo`.

use ferris_idea_i18n::protected;
use std::path::Path;

use ferris_idea_core::file_undo::{StepInfo, StepKind, UndoError};
use ferris_idea_i18n::t;
use gpui::{Context, Window};

use super::{DrawnFor, WorkbenchView};
use crate::menu_bar::UndoTitles;
use crate::status_note_model::StatusAnswer;

/// The action behind "Bring Back" in the answer after a delete (behaviour 51).
const BRING_BACK: &str = "FerrisIDEA.BringBack";

/// The name of the only item, or how many there are.
fn items(step: &StepInfo) -> Result<String, usize> {
    match step.paths.as_slice() {
        [one] => Ok(name_of(Path::new(one))),
        many => Err(many.len()),
    }
}

impl WorkbenchView {
    /// `$Undo` (or `$Redo`) while the Project tree has the focus: asks about the next step of the
    /// file operations; without one the status bar says so. The editor's text is never touched
    /// (`SPEC-0057` v8 behaviour 29).
    pub(super) fn tree_undo_action(&mut self, redo: bool, cx: &mut Context<Self>) {
        // A refactoring that moved files (Move, F6) after the newest file operation is taken back
        // as a whole, as ⌘Z in one of its editors does (`SPEC-0193` v7 behaviour 12).
        let tree_steps = self.file_undo.steps().0.len();
        let tree_redo = self.file_undo.next_redo().is_some();
        if let Some(i) = self.undo_groups.for_tree(redo, tree_steps, tree_redo) {
            // A step that would be refused asks nothing (`SPEC-0275` v22 behaviour 38).
            let refused = self
                .undo_groups
                .get(i)
                .and_then(|g| self.group_occupied(g, redo));
            if let Some(reason) = refused {
                self.status = Some(reason);
                cx.notify();
                return;
            }
            // Asked first, as the tree's own file operations are (`SPEC-0193` v8 behaviour 12,
            // `SPEC-0275` v22 behaviour 49; the reference asks, OBS-0088 U1).
            let name = self
                .undo_groups
                .get(i)
                .map(|g| crate::step_words::change_step(&g.name))
                .unwrap_or_default();
            self.drawn_question = Some((
                crate::dialogs::DrawnQuestion {
                    message: if redo {
                        protected!("e3-ask-group-redo", name = name).to_string()
                    } else {
                        protected!("e3-ask-group-undo", name = name).to_string()
                    },
                    detail: protected!("e3-ask-group-detail").to_string(),
                    buttons: vec![
                        if redo {
                            protected!("e3-ask-redo").to_string()
                        } else {
                            protected!("e3-ask-undo").to_string()
                        },
                        protected!("e3-ask-undo-cancel").to_string(),
                    ],
                    default: 0,
                    cancel: Some(1),
                    keys: Default::default(),
                },
                DrawnFor::GroupUndo(i, redo),
            ));
            cx.notify();
            return;
        }
        let step = if redo {
            self.file_undo.next_redo()
        } else {
            self.file_undo.next_undo()
        };
        let Some(step) = step else {
            self.status = Some(nothing(redo));
            cx.notify();
            return;
        };
        // A step that would be refused is not offered: the reason at once, no question
        // (`SPEC-0275` v22 behaviour 38).
        if let Err(reason) = self.file_undo_refusal(redo, cx) {
            self.status = Some(reason);
            cx.notify();
            return;
        }
        let (message, detail) = question(&step, redo);
        self.drawn_question = Some((
            crate::dialogs::DrawnQuestion {
                message,
                detail,
                buttons: vec![
                    if redo {
                        protected!("e3-ask-redo").to_string()
                    } else {
                        protected!("e3-ask-undo").to_string()
                    },
                    protected!("e3-ask-undo-cancel").to_string(),
                ],
                default: 0,
                cancel: Some(1),
                keys: Default::default(),
            },
            DrawnFor::FileUndo(redo),
        ));
        cx.notify();
    }

    /// The answer to the question of [`Self::tree_undo_action`]: the first button carries the
    /// step out; either way the tree has the focus again.
    /// Why a group's move cannot go back (or on): its place is taken (`SPEC-0193` v8).
    pub(super) fn group_occupied(
        &self,
        group: &ferris_idea_languages::undo_group::Group,
        redo: bool,
    ) -> Option<String> {
        let at = group.occupied(redo)?;
        let shown = at.strip_prefix(&self.root).unwrap_or(at);
        let path = shown.display().to_string();
        Some(if redo {
            t!("e3-redo-occupied", path = path)
        } else {
            t!("e3-undo-occupied", path = path)
        })
    }

    pub(super) fn answer_group_undo(
        &mut self,
        i: usize,
        redo: bool,
        yes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if yes {
            self.undo_group_at(i, redo, cx);
        }
        window.focus(&self.tree_focus, cx);
        cx.notify();
    }

    /// The answer to the question of [`Self::tree_undo_action`]: the first button carries the
    /// step out; either way the tree has the focus again.
    pub(super) fn answer_file_undo(
        &mut self,
        redo: bool,
        yes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if yes {
            self.status = Some(match self.apply_file_undo(redo, window, cx) {
                Ok(done) | Err(done) => done,
            });
        }
        window.focus(&self.tree_focus, cx);
        cx.notify();
    }

    /// Takes the next step of the file operations back (or makes it again) and lets the window
    /// follow: tabs of items that went close, tabs of moved items follow, the tree shows what is
    /// back. `Ok` is the status line, `Err` the reason nothing was done (behaviours 39 and 40).
    /// Why the next undo (or redo) step would be refused, checked without touching anything:
    /// an editor of one of its items with unsaved changes, then the checks of behaviour 40.
    fn file_undo_refusal(&self, redo: bool, cx: &Context<Self>) -> Result<(), String> {
        // An editor with unsaved changes of an item of the step refuses it, as it refuses Rename.
        if let Some(unsaved) = self
            .file_undo
            .touched(redo)
            .iter()
            .find(|p| self.open_and_modified(p, cx))
        {
            let file = name_of(unsaved);
            return Err(if redo {
                t!("e3-redo-unsaved", file = file)
            } else {
                t!("e3-undo-unsaved", file = file)
            });
        }
        self.file_undo.check_next(redo).map_err(|e| match e {
            UndoError::Nothing => nothing(redo),
            e => refused(redo, &e),
        })
    }

    /// The answer after a delete whose items are all kept: what went, and the way back.
    pub(super) fn answer_deleted(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.file_undo.next_undo() else {
            return;
        };
        let said = match items(&step) {
            Ok(name) => t!("delete-done", name = name),
            Err(count) => t!("delete-done-items", count = count),
        };
        self.last_delete = Some(step);
        let answer = StatusAnswer::outcome(said).with_button(t!("delete-bring-back"), BRING_BACK);
        self.set_answer(answer, cx);
    }

    /// Takes back the delete the answer spoke of, under every check of behaviour 40 and without a
    /// question: the press names what comes back. Any other step is left alone (behaviour 51).
    pub(super) fn bring_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.file_undo.next_undo().filter(|s| {
            s.kind == StepKind::Delete
                && self.last_delete.as_ref() == Some(s)
                && !self.files_elsewhere()
        });
        let Some(step) = step else {
            self.last_delete = None;
            self.set_answer(StatusAnswer::failure(t!("delete-gone")), cx);
            return;
        };
        let answer = match self.apply_file_undo(false, window, cx) {
            Ok(_) => {
                self.last_delete = None;
                StatusAnswer::outcome(match items(&step) {
                    Ok(name) => t!("delete-back", name = name),
                    Err(count) => t!("delete-back-items", count = count),
                })
            }
            // The reason may go, and the press then works.
            Err(why) => StatusAnswer::failure(why).with_button(t!("delete-bring-back"), BRING_BACK),
        };
        self.set_answer(answer, cx);
        window.focus(&self.tree_focus, cx);
    }

    pub(super) fn apply_file_undo(
        &mut self,
        redo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        // Checked again: the disk may have changed while the question was open.
        self.file_undo_refusal(redo, cx)?;
        let turned = if redo {
            self.file_undo.redo()
        } else {
            self.file_undo.undo()
        };
        let outcome = turned.map_err(|e| match e {
            UndoError::Nothing => nothing(redo),
            e => refused(redo, &e),
        })?;
        for gone in &outcome.gone {
            self.close_tabs_under(gone, window, cx);
        }
        self.relist(&outcome.gone);
        let moved_from: Vec<_> = outcome.moved.iter().map(|(from, _)| from.clone()).collect();
        self.relist(&moved_from);
        for (from, to) in &outcome.moved {
            if to.is_file() {
                self.tabs_follow(from, to, window, cx);
            }
            self.close_tabs_under(from, window, cx);
        }
        self.keep_deleted_rows();
        self.show_pasted(&outcome.back, window, cx);
        let what = worded_label(&outcome.info);
        Ok(if redo {
            t!("e3-redone", what = what)
        } else {
            t!("e3-undone", what = what)
        })
    }

    /// What Edit › Undo and Edit › Redo are called now: the next step of the file operations
    /// while the Project tree has the focus, else plain (behaviour 42).
    pub fn file_undo_titles(&self, window: &Window) -> UndoTitles {
        if !self.tree_focus.is_focused(window) {
            return UndoTitles::default();
        }
        UndoTitles {
            undo: self.file_undo.next_undo().map(|s| worded_label(&s)),
            redo: self.file_undo.next_redo().map(|s| worded_label(&s)),
        }
    }

    /// Shows [`Self::file_undo_titles`] in the menu bar when they changed; called while the
    /// window is drawn, the menu bar is set afterwards.
    pub(super) fn sync_undo_titles(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !window.is_window_active() {
            return;
        }
        let titles = self.file_undo_titles(window);
        if self.undo_titles_shown.as_ref() == Some(&titles) {
            return;
        }
        self.undo_titles_shown = Some(titles.clone());
        cx.defer(move |cx| crate::menu_bar::set_undo_titles(titles, cx));
    }

    /// The history of file operations as the MCP tool `file_operation_undo` reports it
    /// (behaviour 43).
    pub fn file_undo_state(&self) -> serde_json::Value {
        let list = |steps: Vec<StepInfo>| -> Vec<serde_json::Value> {
            steps
                .into_iter()
                .map(|s| {
                    serde_json::json!({
                        "label": s.label, "kind": s.kind.id(), "paths": s.paths,
                    })
                })
                .collect()
        };
        let (undo, redo) = self.file_undo.steps();
        serde_json::json!({ "undo": list(undo), "redo": list(redo) })
    }

    /// One call of the MCP tool `file_operation_undo`: `request` holds `action` (`list`, `undo`,
    /// `redo`). `undo` and `redo` take the next step without the question, under every check;
    /// the reply is the history afterwards with `done`, the status line.
    pub fn file_undo_call(
        &mut self,
        request: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<serde_json::Value, String> {
        let action = request["action"].as_str().unwrap_or("list");
        let done = match action {
            "list" => None,
            "undo" | "redo" => {
                // A `local://` window's file operations are steps as in a local window
                // (`SPEC-0317` v16 detail 11).
                if self.files_elsewhere() {
                    return Err(
                        // not-shown: agents read it
                        "a project on another machine keeps no history of file operations (SPEC-0275 v16)"
                            .into(),
                    );
                }
                // Agents read this answer.
                let done = ferris_idea_i18n::in_english(|| {
                    self.apply_file_undo(action == "redo", window, cx)
                })?;
                self.status = Some(done.clone());
                cx.notify();
                Some(done)
            }
            // not-shown: agents read it
            other => return Err(format!("unknown action `{other}`; one of list, undo, redo")),
        };
        let mut state = self.file_undo_state();
        if let Some(done) = done {
            state["done"] = done.into();
        }
        Ok(state)
    }

    /// `file_operation_undo` for the project window of `workspace` (MCP over HTTP).
    pub fn file_undo_in(
        workspace: &Path,
        request: &serde_json::Value,
        cx: &mut gpui::App,
    ) -> Result<serde_json::Value, String> {
        let wanted = workspace.canonicalize().unwrap_or(workspace.to_path_buf());
        let bench = crate::project_windows::workbenches(cx)
            .into_iter()
            .find(|b| {
                let root = b.read(cx).root.clone();
                root.canonicalize().unwrap_or(root) == wanted
            })
            .ok_or("no project window is open for this workspace")?; // not-shown: agents read it
        let window = crate::project_windows::project_window(&bench.read(cx).root, cx)
            .ok_or("no project window is open for this workspace")?; // not-shown: agents read it
        window
            .update(cx, |_, window, cx| {
                bench.update(cx, |b, cx| b.file_undo_call(request, window, cx))
            })
            .map_err(|e| e.to_string())?
    }
}

fn refused(redo: bool, why: &UndoError) -> String {
    let why = worded_why(why);
    if redo {
        t!("e3-redo-refused", why = why)
    } else {
        t!("e3-undo-refused", why = why)
    }
}

fn nothing(redo: bool) -> String {
    if redo {
        t!("e3-nothing-redo")
    } else {
        t!("e3-nothing-undo")
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// The message selector of what a step did.
fn kind_of(step: &StepInfo) -> &'static str {
    match (step.kind, step.dir) {
        (StepKind::Create, true) => "new-folder",
        (StepKind::Create, false) => "new-file",
        (StepKind::Rename, _) => "rename",
        (StepKind::Move, _) => "move",
        (StepKind::Copy, _) => "copy",
        (StepKind::Delete, _) => "delete",
    }
}

/// [`StepInfo::label`] in the window's language; agents get the English one.
fn worded_label(step: &StepInfo) -> String {
    let kind = kind_of(step);
    let [path] = step.paths.as_slice() else {
        return t!("e4-step-many", kind = kind, n = step.paths.len());
    };
    let name = name_of(Path::new(path));
    match step.kind {
        StepKind::Rename => {
            let old = step.from.as_deref().map(|p| name_of(Path::new(p)));
            t!("e4-step-rename", old = old.unwrap_or_default(), name = name)
        }
        StepKind::Move => match Path::new(path).parent() {
            Some(dir) if !dir.as_os_str().is_empty() => {
                t!("e4-step-move", name = name, dir = dir.display().to_string())
            }
            _ => t!("e4-step-move-root", name = name),
        },
        _ => t!("e4-step-one", kind = kind, name = name),
    }
}

/// [`StepInfo::question`] in the window's language.
fn question(step: &StepInfo, redo: bool) -> (String, String) {
    let kind = kind_of(step);
    let message = match (step.paths.as_slice(), &step.from) {
        ([to], Some(from)) => {
            let (name, old) = (to.clone(), from.clone());
            if redo {
                protected!("e4-ask-redo-to", kind = kind, old = old, name = name)
            } else {
                protected!("e4-ask-undo-to", kind = kind, old = old, name = name)
            }
        }
        ([one], None) if redo => protected!("e4-ask-redo-one", kind = kind, name = one.clone()),
        ([one], None) => protected!("e4-ask-undo-one", kind = kind, name = one.clone()),
        (many, _) if redo => protected!("e4-ask-redo-many", kind = kind, n = many.len()),
        (many, _) => protected!("e4-ask-undo-many", kind = kind, n = many.len()),
    }
    .to_string();
    let form = match (step.paths.len(), step.dir) {
        (1, true) => "folder",
        (1, false) => "file",
        _ => "other",
    };
    let mut detail = match (step.kind, redo) {
        (StepKind::Create, false) => protected!("e4-does-create-undo", form = form),
        (StepKind::Copy, false) => protected!("e4-does-copy-undo", form = form),
        (StepKind::Create | StepKind::Copy, true) => protected!("e4-does-put-back", form = form),
        (StepKind::Rename, false) => protected!("e4-does-rename-undo", form = form),
        (StepKind::Rename, true) => protected!("e4-does-rename-redo", form = form),
        (StepKind::Move, false) => protected!("e4-does-move-undo", form = form),
        (StepKind::Move, true) => protected!("e4-does-move-redo", form = form),
        (StepKind::Delete, false) => protected!("e4-does-delete-undo", form = form),
        (StepKind::Delete, true) => protected!("e4-does-delete-redo", form = form),
    }
    .to_string();
    if step.paths.len() > 1 {
        for path in step.paths.iter().take(10) {
            detail.push('\n');
            detail.push_str(path);
        }
        if step.paths.len() > 10 {
            detail.push('\n');
            detail.push_str(&protected!("e4-and-more", n = step.paths.len() - 10).to_string());
        }
    }
    (message, detail)
}

/// Why undo or redo was refused, in the window's language. What the system says stays as it is.
fn worded_why(why: &UndoError) -> String {
    match why {
        UndoError::Changed(p) => t!("e4-undo-changed", path = p.clone()),
        UndoError::Occupied(p) => t!("e4-undo-exists", path = p.clone()),
        UndoError::Gone(p) => t!("e4-undo-gone", path = p.clone()),
        UndoError::StoreChanged(p) => t!("e4-undo-store-changed", path = p.clone()),
        UndoError::StoreGone(p) => t!("e4-undo-store-gone", path = p.clone()),
        UndoError::NoStore => t!(
            "e4-undo-no-store",
            dir = ferris_idea_core::file_undo::UNDO_DIR
        ),
        other => other.to_string(),
    }
}
