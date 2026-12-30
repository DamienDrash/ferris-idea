//! The text rows Shell path and Protected branches and the number fields Size and Line spacing follow
//! the one apply rule (`SPEC-0388` behaviour 17): Enter and leaving the field apply, Escape restores
//! the saved value, and what differs from it is marked "not applied".

use ferris_idea_i18n::t;
use gpui::{App, Context, Window, div, prelude::*};

use super::{AI_OPTION_ROWS, SettingsEvent, SettingsView};
use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::settings_model::Page;
use crate::settings_rows::label_of;
use crate::workbench_view::c;

/// A row with a text field that applies when it is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextRow {
    Shell,
    Protected,
    Size,
    LineSpacing,
}

impl TextRow {
    const ALL: [TextRow; 4] = [
        TextRow::Shell,
        TextRow::Protected,
        TextRow::Size,
        TextRow::LineSpacing,
    ];

    /// The number field `i` of the Font page: 0 Size, 1 Line spacing.
    pub(super) fn of_font(i: usize) -> Self {
        if i == 0 {
            TextRow::Size
        } else {
            TextRow::LineSpacing
        }
    }

    fn label(self) -> &'static str {
        label_of(match self {
            TextRow::Shell => "terminal.shell",
            TextRow::Protected => "vcs.protected_branches",
            TextRow::Size => "editor.font_size",
            TextRow::LineSpacing => "editor.line_spacing",
        })
    }
}

impl SettingsView {
    fn text_row_field(&self, row: TextRow) -> &gpui::Entity<crate::EditorView> {
        match row {
            TextRow::Shell => &self.shell,
            TextRow::Protected => &self.protected,
            TextRow::Size => &self.font_fields[0],
            TextRow::LineSpacing => &self.font_fields[1],
        }
    }

    fn text_row_saved(&self, row: TextRow) -> String {
        match row {
            TextRow::Shell => self.ide.terminal.shell.clone().unwrap_or_default(),
            TextRow::Protected => self.ide.vcs.protected_branches.clone(),
            TextRow::Size => self.font_field_saved(0),
            TextRow::LineSpacing => self.font_field_saved(1),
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
            TextRow::Shell => {
                self.apply_shell(cx);
                self.change_was_at(Page::Terminal, 0);
            }
            TextRow::Protected => {
                let text = self.protected.read(cx).state.buffer.text();
                let before = self.ide.clone();
                self.change_ide(|s| s.vcs.protected_branches = text.trim().to_owned(), cx);
                let note = match self.ide.vcs.protected_branches.as_str() {
                    "" => "No branch is protected now".into(),
                    all => format!("Protected branches: {all}"),
                };
                self.say_of_change(&before, note);
                self.change_was_at(Page::VersionControl, 2);
                cx.notify();
            }
            TextRow::Size => {
                self.apply_font_field(0, cx);
            }
            TextRow::LineSpacing => {
                self.apply_font_field(1, cx);
            }
        }
    }

    /// Escape in the field of `row`: the saved value again.
    pub(super) fn restore_text_row(&mut self, row: TextRow, cx: &mut Context<Self>) {
        let saved = self.text_row_saved(row);
        self.text_row_field(row)
            .clone()
            .update(cx, |f, cx| f.set_text(&saved, cx));
        cx.notify();
    }

    /// Closes the dialog; text typed into the rows is applied before. The AI fields have Apply and
    /// Revert of their own: while one is not applied the status line asks first, so nothing typed
    /// is lost without a word (`SPEC-0138` v11 behaviour 13h).
    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for row in TextRow::ALL {
            self.apply_text_row(row, cx);
        }
        if self.ai_unapplied(cx).is_empty() {
            cx.emit(SettingsEvent::Close);
        } else {
            self.asking_reset = None;
            self.asking_close = true;
            self.enter_zone(super::KeyZone::Status(0), window, cx);
            cx.notify();
        }
    }

    /// The AI fields shown whose text is not applied, in the order drawn.
    pub(super) fn ai_unapplied(&self, cx: &App) -> Vec<usize> {
        (self.ai_row_order(usize::MAX).into_iter())
            .filter_map(|row| row.checked_sub(AI_OPTION_ROWS))
            .filter(|i| self.ai_field_changed(*i, cx))
            .collect()
    }

    /// The answers to the question before closing.
    pub(super) fn answer_close(
        &mut self,
        answer: super::status_line::StatusButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use super::status_line::StatusButton;
        self.asking_close = false;
        let open = self.ai_unapplied(cx);
        match (answer, open.first()) {
            // Back into the first of the fields.
            (StatusButton::Stay, Some(i)) => {
                if self.page != Page::Ai {
                    self.show(Page::Ai, cx);
                }
                self.enter_zone(super::KeyZone::Page, window, cx);
                self.selected = AI_OPTION_ROWS + i;
                self.enter_ai_field_row(window, cx);
            }
            (StatusButton::Stay, None) => self.leave_button(window, cx),
            (StatusButton::Apply, _) => {
                self.apply_ai_fields(&open, cx);
                cx.emit(SettingsEvent::Close);
            }
            _ => cx.emit(SettingsEvent::Close),
        }
    }

    /// Applies each of the rows when the focus leaves its field, however it leaves. Another
    /// program in front is no leaving: the person comes back to a half-typed name.
    pub(super) fn watch_text_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text_rows_watched.is_empty() {
            return;
        }
        for row in TextRow::ALL {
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
                        .name(t!("settings-unsaved-name", field = row.label()))
                        .test_id(format!("settings-unsaved-{}", row.label())),
                )
                .child(t!("settings-unsaved"))
                .into_any_element()
        })
    }
}
