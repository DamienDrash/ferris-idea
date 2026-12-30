//! The row a deleted file or folder keeps in the Project tree (`SPEC-0275` v32 behaviour 52): its
//! name struck through, the word "deleted" and the button that puts this one item back. What can
//! come back, and every check before it does, is `ferris_idea_core::file_undo`.

use std::path::Path;

use ferris_idea_core::file_undo::UndoError;
use ferris_idea_i18n::t;
use gpui::{ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px};

use super::answer::does;
use super::{WorkbenchView, c};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Role, Semantics};
use crate::status_note_model::StatusAnswer;

/// The action whose effect the button has: Bring Back in the answer after a delete.
const BRING_BACK: &str = "FerrisIDEA.BringBack";

/// What a screen reader says for the row.
pub(super) fn row_name(name: &str) -> String {
    t!("delete-row-name", name = name)
}

/// The look of the name: a line through it. It gives way, so that the button is always seen.
pub(super) fn struck(name: Div) -> Div {
    name.flex_shrink_1()
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .line_through()
        .text_color(c(Palette::current().ui_muted))
}

impl WorkbenchView {
    /// Tells the tree which deleted items keep a row; it shows them when it is read again. A
    /// project on another machine keeps no history of file operations.
    pub(super) fn keep_deleted_rows(&mut self) {
        let deleted = if self.files_elsewhere() {
            Vec::new()
        } else {
            self.file_undo.deleted()
        };
        self.tree.set_deleted(deleted);
    }

    /// What stands behind the struck name in `row`: the word and the button.
    pub(super) fn struck_row_end(
        &self,
        row: Stateful<Div>,
        id: usize,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = Palette::current();
        let path = self.tree.path(id).to_path_buf();
        let test_id = match path.strip_prefix(&self.root) {
            Ok(rel) => format!("project-bring-back-{}", rel.display()),
            Err(_) => format!("project-bring-back-{name}"),
        };
        let said = Semantics::new(Role::Button)
            .name(t!("delete-row-bring-back", name = name))
            .test_id(test_id.clone())
            .action(AxAction::Click);
        let label = div()
            .whitespace_nowrap()
            .text_color(c(p.ui_text))
            .child(t!("delete-bring-back"));
        let button = crate::metrics::button(gpui::SharedString::from(test_id), label, false)
            .map(crate::welcome_view::stop)
            .flex_none()
            .min_w_0()
            .h(px(p.metrics.tree_row_height))
            .px(px(8.))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.bring_back_row(&path, window, cx);
            }))
            .semantics(does(said, BRING_BACK));
        let word = div()
            .flex_none()
            .text_color(c(p.ui_muted))
            .child(t!("delete-row"));
        row.child(word).child(button)
    }

    /// The button of the row whose item was at `path`: puts back this item and nothing else, or
    /// says why not.
    pub(super) fn bring_back_row(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A press on the button chooses its row, as Enter on it has it chosen.
        self.tree.reveal(path);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let shown = path
            .strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let answer = match self.file_undo.restore(&shown) {
            Ok((outcome, left)) => {
                if let Some(at) = left {
                    self.undo_groups.tree_step_left(at);
                }
                self.keep_deleted_rows();
                self.show_pasted(&outcome.back, window, cx);
                StatusAnswer::outcome(t!("delete-back", name = name))
            }
            Err(why) => {
                // A row whose item cannot come back any more goes.
                self.keep_deleted_rows();
                self.tree = self.tree.reloaded();
                StatusAnswer::failure(match why {
                    UndoError::Occupied(path) => t!("delete-not-back-occupied", path = path),
                    UndoError::Gone(folder) => {
                        t!("delete-not-back-folder", name = name, folder = folder)
                    }
                    why => t!("delete-not-back", name = name, why = why.to_string()),
                })
            }
        };
        self.set_answer(answer, cx);
        window.focus(&self.tree_focus, cx);
        cx.notify();
    }
}
