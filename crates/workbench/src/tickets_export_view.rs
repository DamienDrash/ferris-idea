//! Export ▾ of the Tickets tool window (`SPEC-0352` v6 behaviours 86–88): the board shown as CSV
//! or Markdown, copied to the clipboard or saved where the person chooses in the system's save
//! dialog. What the tables are is [`ferris_idea_core::tickets::export`]; nothing leaves the
//! machine.

use std::path::{Path, PathBuf};

use ferris_idea_core::tickets::export::Format;
use gpui::{AnyElement, ClipboardItem, Context, Window, div, prelude::*};

use super::TicketsToolView;

/// The four entries of Export ▾: (test id, title, format, save).
pub(super) const ENTRIES: [(&str, &str, Format, bool); 4] = [
    ("tickets-export-copy-csv", "Copy as CSV", Format::Csv, false),
    (
        "tickets-export-copy-markdown",
        "Copy as Markdown",
        Format::Markdown,
        false,
    ),
    ("tickets-export-save-csv", "Save as CSV…", Format::Csv, true),
    (
        "tickets-export-save-markdown",
        "Save as Markdown…",
        Format::Markdown,
        true,
    ),
];

impl TicketsToolView {
    /// The board shown as text in `format`; `None` before the first read.
    pub fn export_text(&self, format: Format) -> Option<String> {
        Some(self.model.export()?.text(format))
    }

    /// Whether Export ▾ is open.
    pub fn exporting(&self) -> bool {
        self.exporting
    }

    /// Opens or closes Export ▾.
    pub fn set_exporting(&mut self, on: bool, cx: &mut Context<Self>) {
        self.exporting = on;
        cx.notify();
    }

    /// Copy as CSV or Markdown: the board shown on the clipboard (behaviour 86).
    pub fn copy_export(&mut self, format: Format, cx: &mut Context<Self>) {
        let note = match self.export_text(format) {
            Some(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                format!("Copied the board as {}", label(format))
            }
            None => "Nothing to export yet".to_owned(),
        };
        self.exporting = false;
        self.set_info(note, cx);
    }

    /// Save as CSV or Markdown…: asks for the file, then writes it through a rename.
    pub fn save_export(&mut self, format: Format, window: &mut Window, cx: &mut Context<Self>) {
        let name = format!(
            "tickets-{}.{}",
            self.model.board_settings().view.name(),
            format.extension()
        );
        let dir = dirs_home();
        let chosen = cx.prompt_for_new_path(&dir, Some(&name));
        self.exporting = false;
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(target))) = chosen.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.save_export_to(format, &target, cx));
        })
        .detach();
        cx.notify();
    }

    /// Writes the board shown to `target` and says so (behaviour 86).
    pub fn save_export_to(&mut self, format: Format, target: &Path, cx: &mut Context<Self>) {
        let note = match self.export_text(format) {
            Some(text) => match ferris_idea_core::write_atomic(target, text) {
                Ok(()) => format!(
                    "Saved the board as {} to {}",
                    label(format),
                    target.display()
                ),
                Err(e) => format!("Could not write {}: {e}", target.display()),
            },
            None => "Nothing to export yet".to_owned(),
        };
        self.set_info(note, cx);
    }

    /// The row of Export ▾ under the toolbar.
    pub(super) fn export_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries: Vec<AnyElement> = ENTRIES
            .iter()
            .map(|&(id, title, format, save)| {
                self.plain_button(id, title, cx, move |this, window, cx| {
                    if save {
                        this.save_export(format, window, cx);
                    } else {
                        this.copy_export(format, cx);
                    }
                })
            })
            .collect();
        div()
            .flex_none()
            .px_2()
            .pb_1()
            .flex()
            .gap_1()
            .children(entries)
            .into_any_element()
    }
}

fn label(format: Format) -> &'static str {
    match format {
        Format::Csv => "CSV",
        Format::Markdown => "Markdown",
    }
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}
