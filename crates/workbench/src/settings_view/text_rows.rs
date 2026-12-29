//! The text rows Shell path and Protected branches follow the one apply rule (`SPEC-0388` behaviour
//! 17): Enter and leaving the field apply, Escape restores the saved value, and what differs from
//! it is marked "not applied".

use gpui::{App, Context, Window, div, prelude::*};

use super::{SettingsEvent, SettingsView};
use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::settings_model::Page;
use crate::workbench_view::c;

/// A row with a text field that applies when it is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextRow {
    Shell,
    Protected,
}

impl TextRow {
    fn label(self) -> &'static str {
        match self {
            TextRow::Shell => "Shell path",
            TextRow::Protected => "Protected branches",
        }
    }
}

impl SettingsView {
    fn text_row_field(&self, row: TextRow) -> &gpui::Entity<crate::EditorView> {
        match row {
            TextRow::Shell => &self.shell,
            TextRow::Protected => &self.protected,
        }
    }

    fn text_row_saved(&self, row: TextRow) -> String {
        match row {
            TextRow::Shell => self.ide.terminal.shell.clone().unwrap_or_default(),
            TextRow::Protected => self.ide.vcs.protected_branches.clone(),
        }
    }

    /// Whether the field of `row` holds something else than what is saved, blanks around it aside.
    pub(super) fn text_row_changed(&self, row: TextRow, cx: &App) -> bool {
        let text = self.text_row_field(row).read(cx).state.buffer.text();
        text.trim() != self.text_row_saved(row).trim()
    }

    /// Applies the field of `row` when it differs from what is saved, and says what holds now.
    pub(super) fn apply_text_row(&mut self, row: TextRow, cx: &mut Context<Self>) {
        if !self.text_row_changed(row, cx) {
            return;
        }
        match row {
            TextRow::Shell => self.apply_shell(cx),
            TextRow::Protected => {
                let text = self.protected.read(cx).state.buffer.text();
                let before = self.ide.clone();
                self.change_ide(|s| s.vcs.protected_branches = text.trim().to_owned(), cx);
                let note = match self.ide.vcs.protected_branches.as_str() {
                    "" => "No branch is protected now".into(),
                    all => format!("Protected branches: {all}"),
                };
                self.say_of_change(&before, note);
                cx.notify();
            }
        }
        let (page, at) = match row {
            TextRow::Shell => (Page::Terminal, 0),
            TextRow::Protected => (Page::VersionControl, 2),
        };
        self.change_was_at(page, at);
    }

    /// Escape in the field of `row`: the saved value again.
    pub(super) fn restore_text_row(&mut self, row: TextRow, cx: &mut Context<Self>) {
        let saved = self.text_row_saved(row);
        self.text_row_field(row)
            .clone()
            .update(cx, |f, cx| f.set_text(&saved, cx));
        cx.notify();
    }

    /// Closes the dialog; text typed into the two rows is applied before.
    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        self.apply_text_row(TextRow::Shell, cx);
        self.apply_text_row(TextRow::Protected, cx);
        cx.emit(SettingsEvent::Close);
    }

    /// Applies each of the two rows when the focus leaves its field, however it leaves. Another
    /// program in front is no leaving: the person comes back to a half-typed name.
    pub(super) fn watch_text_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text_rows_watched.is_empty() {
            return;
        }
        for row in [TextRow::Shell, TextRow::Protected] {
            let field = self.text_row_field(row).read(cx).focus();
            let left = cx.on_blur(&field, window, move |this: &mut Self, window, cx| {
                if window.is_window_active() {
                    this.apply_text_row(row, cx);
                }
            });
            self.text_rows_watched.push(left);
        }
    }

    /// The mark beside the label while the field of `row` differs from what is saved.
    pub(super) fn not_applied(&self, row: TextRow, cx: &App) -> Option<gpui::AnyElement> {
        self.text_row_changed(row, cx).then(|| {
            div()
                .flex_none()
                .text_xs()
                .text_color(c(Palette::current().ui_muted))
                .relative()
                .semantics(
                    Semantics::new(Role::Status)
                        .name(format!("{} not applied", row.label()))
                        .test_id(format!("settings-unsaved-{}", row.label())),
                )
                .child("● not applied")
                .into_any_element()
        })
    }
}
