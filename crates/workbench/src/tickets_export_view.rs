//! Export ▾ of the Tickets tool window (`SPEC-0352` v6 behaviours 86–88): the board shown as CSV
//! or Markdown, copied to the clipboard or saved where the person chooses in the system's save
//! dialog. What the tables are is [`ferris_idea_core::tickets::export`]; nothing leaves the
//! machine.

use ferris_idea_i18n::t;
use std::path::{Path, PathBuf};

use ferris_idea_core::tickets::export::Format;
use gpui::{AnyElement, ClipboardItem, Context, Window, div, prelude::*};

use super::TicketsToolView;

/// The four entries of Export ▾: (test id, format, save).
const ENTRIES: [(&str, Format, bool); 4] = [
    ("tickets-export-copy-csv", Format::Csv, false),
    ("tickets-export-copy-markdown", Format::Markdown, false),
    ("tickets-export-save-csv", Format::Csv, true),
    ("tickets-export-save-markdown", Format::Markdown, true),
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
                t!("tickets-export-copied", format = label(format))
            }
            None => t!("tickets-export-nothing"),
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
                Ok(()) => t!(
                    "tickets-export-saved",
                    format = label(format),
                    file = target.display().to_string()
                ),
                Err(e) => t!(
                    "tickets-export-failed",
                    file = target.display().to_string(),
                    why = e.to_string()
                ),
            },
            None => t!("tickets-export-nothing"),
        };
        self.set_info(note, cx);
    }

    /// Save as PDF…: asks for the file, then writes the board shown as a PDF (`SPEC-0352` v9
    /// behaviour 129).
    pub fn save_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = format!("tickets-{}.pdf", self.model.board_settings().view.name());
        let chosen = cx.prompt_for_new_path(&dirs_home(), Some(&name));
        self.exporting = false;
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(target))) = chosen.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.save_pdf_to(&target, cx));
        })
        .detach();
        cx.notify();
    }

    /// Writes the board shown to `target` as a PDF and says so, or why not (behaviour 129).
    pub fn save_pdf_to(&mut self, target: &Path, cx: &mut Context<Self>) {
        let note = match self
            .model
            .export()
            .map(|e| ferris_idea_core::tickets::pdf::pdf(&e))
        {
            Some(Ok(file)) => match ferris_idea_core::write_atomic(target, &file.bytes) {
                Ok(()) => t!(
                    "tickets-export-saved-pdf",
                    n = file.pages,
                    file = target.display().to_string()
                ),
                Err(e) => t!(
                    "tickets-export-failed",
                    file = target.display().to_string(),
                    why = e.to_string()
                ),
            },
            Some(Err(e)) => t!("tickets-export-no-pdf", why = e.to_string()),
            None => t!("tickets-export-nothing"),
        };
        self.set_info(note, cx);
    }

    /// The row of Export ▾ under the toolbar.
    pub(super) fn export_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut entries: Vec<AnyElement> = ENTRIES
            .iter()
            .map(|&(id, format, save)| {
                let title = match (format, save) {
                    (Format::Csv, false) => t!("tickets-export-copy-csv"),
                    (Format::Markdown, false) => t!("tickets-export-copy-markdown"),
                    (Format::Csv, true) => t!("tickets-export-save-csv"),
                    (Format::Markdown, true) => t!("tickets-export-save-markdown"),
                };
                self.plain_button(id, title, cx, move |this, window, cx| {
                    if save {
                        this.save_export(format, window, cx);
                    } else {
                        this.copy_export(format, cx);
                    }
                })
            })
            .collect();
        entries.push(self.plain_button(
            "tickets-export-save-pdf",
            t!("tickets-export-save-pdf"),
            cx,
            |this, window, cx| this.save_pdf(window, cx),
        ));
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
        // not-shown: the name of a file format
        Format::Markdown => "Markdown",
    }
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}
