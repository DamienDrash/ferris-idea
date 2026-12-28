//! Saving over a text another program wrote asks (`SPEC-0026` v6 behaviours 7 to 9, `SPEC-0317` v32
//! detail 39): the question, what its answers do, and what the answer place says, for files of this
//! machine and of a session.

use std::path::{Path, PathBuf};

use ferris_idea_i18n::t;
use ferris_idea_session::rpc::ErrorCode;
use gpui::{App, Context, Entity, EntityId, Window, prelude::*};
use serde_json::json;

use super::WorkbenchView;
use crate::DiffView;
use crate::status_note_model::StatusAnswer;

/// The action behind "Decide…": asks again, writes nothing itself.
const DECIDE: &str = "FerrisIDEA.FileConflict";

/// The questions of one save.
#[derive(Default)]
pub(super) struct SaveAsks {
    /// The file asked about, or whose text is on its way from the host.
    file: PathBuf,
    /// The files to ask about after it.
    next: Vec<PathBuf>,
    reading: bool,
    popup: Option<EntityId>,
    /// What the answer place says beside the open question.
    said: Option<StatusAnswer>,
}

/// What another program left in the file, as the question knows it.
#[derive(Default)]
struct Theirs {
    /// `None` when it cannot be shown: gone, too large or not text.
    text: Option<String>,
    /// The host's hash of it, empty when the file is gone; `None` for a file of this machine and
    /// from a host that does not tell it.
    hash: Option<String>,
}

impl Theirs {
    fn gone(&self) -> bool {
        self.hash.as_deref() == Some("")
    }

    /// The answers in the order shown; the last one is selected.
    fn answers(&self) -> Vec<(Answer, String)> {
        let write = match self.gone() {
            true => t!("save-asks-write"),
            false => t!("save-asks-overwrite"),
        };
        let mut answers = vec![(Answer::Overwrite, write)];
        if self.text.is_some() {
            answers.insert(0, (Answer::Compare, t!("save-asks-compare")));
            answers.push((Answer::Load, t!("save-asks-load")));
        }
        answers.push((Answer::Cancel, t!("save-asks-cancel")));
        answers
    }
}

#[derive(Clone, Copy)]
enum Answer {
    Compare,
    Overwrite,
    Load,
    Cancel,
}

impl WorkbenchView {
    fn name_in_project(&self, path: &Path) -> String {
        let name = path.strip_prefix(&self.root).unwrap_or(path);
        ferris_idea_core::verbatim::shown(name)
    }

    /// The open files with unsaved text that another program changed too, the one in front first.
    fn changed_files(&self, cx: &App) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self
            .editors
            .iter()
            .chain(self.groups.iter().flat_map(|g| g.editors.iter()))
            .filter(|(_, e)| e.read(cx).others_text().is_some())
            .map(|(p, _)| p.clone())
            .chain(self.remote_changed_files())
            .filter(|p| self.doc_modified(p, cx))
            .collect();
        let front = self.active_path();
        files.sort_by_key(|p| (front.as_ref() != Some(p), p.clone()));
        files.dedup();
        files
    }

    /// `answer` with "Decide…" when a file waits for that.
    pub(super) fn with_decide(&self, answer: StatusAnswer, cx: &App) -> StatusAnswer {
        match self.changed_files(cx).is_empty() {
            true => answer,
            false => answer.with_button(t!("save-asks-decide"), DECIDE),
        }
    }

    /// The answer after a save nobody pressed a key for: `None` when no other program is the reason.
    pub(super) fn not_saved_by_itself(&self, left: usize, cx: &App) -> Option<StatusAnswer> {
        let first = self.changed_files(cx).into_iter().next()?;
        let file = self.name_in_project(&first);
        let said = t!("save-asks-by-itself", file = file, more = left.max(1) - 1);
        Some(self.with_decide(StatusAnswer::failure(said), cx))
    }

    /// Asks about every changed file, one after the other (Save All, "Decide…").
    pub(super) fn decide_file_conflict(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.changed_files(cx);
        self.ask_about_changes(files, window, cx);
    }

    /// Asks about `files`, one after the other; behind the question that is open.
    pub(super) fn ask_about_changes(
        &mut self,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.jvm_popup.as_ref().map(Entity::entity_id);
        let asks = &mut self.save_asks;
        if asks.reading || asks.popup.is_some() && asks.popup == shown {
            for file in files {
                if file != asks.file && !asks.next.contains(&file) {
                    asks.next.push(file);
                }
            }
            // The save that asked again took the answer away.
            if let Some(said) = asks.said.clone().filter(|_| !asks.reading) {
                self.set_answer(said, cx);
            }
            return;
        }
        asks.next = files;
        self.ask_next(window, cx);
    }

    fn ask_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while !self.save_asks.next.is_empty() {
            let file = self.save_asks.next.remove(0);
            if self.doc_modified(&file, cx) {
                return self.ask_about(file, window, cx);
            }
        }
    }

    fn ask_about(&mut self, file: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.save_asks.file.clone_from(&file);
        let Some((live, id)) = self.remote_doc(&file) else {
            let text = self
                .any_view(&file)
                .and_then(|v| v.read(cx).others_text().map(str::to_owned));
            if text.is_some() {
                self.show_change(file, Theirs { text, hash: None }, window, cx);
            }
            return;
        };
        self.save_asks.reading = true;
        let read = cx.background_executor().spawn(async move {
            match live.call("fs.read", json!({ "path": id })) {
                Ok(v) => Ok(Theirs {
                    text: v["text"].as_str().map(str::to_owned),
                    hash: v["hash"].as_str().map(str::to_owned),
                }),
                Err(e) if e.code == ErrorCode::NotFound => Ok(Theirs {
                    text: None,
                    hash: Some(String::new()),
                }),
                Err(e) => Err(e.message),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let theirs = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.save_asks.reading = false;
                match theirs {
                    Ok(theirs) => this.show_change(file, theirs, window, cx),
                    Err(why) => {
                        let file = this.name_in_project(&file);
                        let said = t!("save-asks-unread", file = file, why = why);
                        let said = this.with_decide(StatusAnswer::failure(said), cx);
                        this.set_answer(said, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// The question about `file`, which holds `theirs`: Cancel is selected.
    fn show_change(
        &mut self,
        file: PathBuf,
        theirs: Theirs,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mine = self.any_view(&file).map(|v| v.read(cx).state.buffer.text());
        if theirs.text.is_some() && theirs.text == mine {
            // Both wrote the same: nothing is lost.
            return self.answer_change(&file, &theirs, Answer::Overwrite, window, cx);
        }
        let name = self.name_in_project(&file);
        let said = if theirs.gone() {
            t!("save-asks-gone", file = name)
        } else if self.files_elsewhere() {
            t!(
                "save-asks-host",
                file = name,
                host = self.remote_host_label()
            )
        } else {
            t!("save-asks-file", file = name)
        };
        let answer = StatusAnswer::failure(&*said).with_button(t!("save-asks-decide"), DECIDE);
        self.save_asks.said = Some(answer.clone());
        self.set_answer(answer, cx);
        let (answers, items): (Vec<Answer>, Vec<String>) = theirs.answers().into_iter().unzip();
        let last = items.len() - 1;
        self.show_popup_question(said, items, window, cx, move |this, i, window, cx| {
            this.answer_change(&file, &theirs, answers[i], window, cx)
        });
        if let Some(view) = &self.jvm_popup {
            self.save_asks.popup = Some(view.entity_id());
            view.update(cx, |v, _| v.select(last));
        }
    }

    fn answer_change(
        &mut self,
        file: &Path,
        theirs: &Theirs,
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(view), text) = (self.any_view(file), theirs.text.as_deref()) else {
            return;
        };
        let of_session = self.remote_doc(file).is_some();
        let name = self.name_in_project(file);
        match (answer, text) {
            (Answer::Compare, Some(theirs)) => {
                return self.compare_change(file, theirs, window, cx);
            }
            (Answer::Compare | Answer::Cancel, _) => return,
            (Answer::Load, Some(text)) if of_session => {
                view.update(cx, |e, cx| e.replace_text(text, cx));
                self.remote_save_over(file, theirs.hash.clone(), window, cx);
            }
            (_, _) if of_session => self.remote_save_over(file, theirs.hash.clone(), window, cx),
            (Answer::Load, _) => {
                view.update(cx, |e, cx| e.reload_from_disk(cx));
                self.mirror(file, Some(&view), &[], cx);
                self.set_answer(
                    StatusAnswer::outcome(t!("save-asks-loaded", file = name)),
                    cx,
                );
            }
            (Answer::Overwrite, _) => {
                if !view.update(cx, |e, cx| e.save_over(text, cx)) {
                    // Changed once more since the question.
                    self.save_asks.next.insert(0, file.to_path_buf());
                } else if !view.read(cx).is_modified() {
                    let said = t!("save-asks-overwritten", file = name);
                    self.set_answer(StatusAnswer::outcome(said), cx);
                }
            }
        }
        self.ask_next(window, cx);
    }

    /// The text of `file` here beside `theirs`; writes nothing.
    fn compare_change(
        &mut self,
        file: &Path,
        theirs: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.any_view(file) else {
            return;
        };
        let mine = view.read(cx).state.buffer.text();
        let rows = ferris_idea_vcs::side_by_side(theirs, &mine);
        let (unified, title) = (self.diff_unified, self.name_in_project(file));
        let view = cx.new(|cx| {
            DiffView::new(title, rows, cx)
                .with_sides(&t!("save-asks-theirs"), &t!("save-asks-mine"))
                .with_texts(file, theirs, &mine)
                .with_unified(unified)
        });
        self.diff_file = None;
        self.present_diff(view, window, cx);
    }
}
