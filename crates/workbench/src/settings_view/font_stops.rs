//! Tab on the Font page (`SPEC-0388` behaviours 67, 68 and 70; `SPEC-0129` behaviour 10): the list
//! of families, −, field and + of Size and of Line spacing, the ligatures box and the preview, in
//! reading order. The one that has the keys carries the focus outline.

use gpui::{Context, Window, prelude::*};

use super::key_zones::{KeyZone, focus_outline};
use super::text_rows::TextRow;
use super::{Page, SettingsView};

/// A place of the page that can have the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FontStop {
    /// A row as a whole: 0 the families, 3 the ligatures. The arrows also reach 1 and 2.
    Row(usize),
    /// − (`false`) or + of a number row.
    Step(usize, bool),
    /// The field of a number row.
    Field(usize),
    Preview,
}

const STOPS: [FontStop; 9] = [
    FontStop::Row(0),
    FontStop::Step(1, false),
    FontStop::Field(1),
    FontStop::Step(1, true),
    FontStop::Step(2, false),
    FontStop::Field(2),
    FontStop::Step(2, true),
    FontStop::Row(3),
    FontStop::Preview,
];

/// The outline on the control that has the keys.
pub(super) fn outline(on: bool) -> Option<impl IntoElement> {
    on.then(focus_outline)
}

impl SettingsView {
    /// What has the keys on the Font page, `None` when nothing of the page has them.
    pub(super) fn font_stop(&self, window: &Window, cx: &gpui::App) -> Option<FontStop> {
        if self.page != Page::Font || self.covered() {
            return None;
        }
        let has = |f: &gpui::Entity<crate::EditorView>| f.read(cx).focus().is_focused(window);
        if has(&self.font_preview) {
            return Some(FontStop::Preview);
        }
        if let Some(i) = self.font_fields.iter().position(has) {
            return Some(FontStop::Field(i + 1));
        }
        if self.key_zone() != KeyZone::Page {
            return None;
        }
        Some(match self.font_step {
            Some((row, more)) if row == self.selected => FontStop::Step(row, more),
            _ => FontStop::Row(self.selected),
        })
    }

    /// Tab (`back`: Shift+Tab) on the Font page: whether there was one more stop that way.
    pub(super) fn tab_on_font(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(stop) = self.font_stop(window, cx) else {
            return false;
        };
        // A number row chosen with the arrows stands where its field is.
        let stop = match stop {
            FontStop::Row(i @ 1..=2) => FontStop::Field(i),
            s => s,
        };
        let at = STOPS.iter().position(|s| *s == stop).unwrap_or(0);
        let next = if back {
            at.checked_sub(1)
        } else {
            Some(at + 1)
        };
        let next = next.and_then(|i| STOPS.get(i));
        match next {
            Some(s) => self.enter_font_stop(*s, window, cx),
            None => window.focus(&self.focus, cx),
        }
        next.is_some()
    }

    /// Tab comes to the page from another part of the dialog: its first or its last stop. A row
    /// that a search has found keeps the keys.
    pub(super) fn tab_into_font(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if back {
            self.enter_font_stop(FontStop::Preview, window, cx);
        } else if self.query.is_empty() {
            self.enter_font_stop(FontStop::Row(0), window, cx);
        }
    }

    pub(super) fn enter_font_stop(
        &mut self,
        stop: FontStop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.take_zone(KeyZone::Page);
        let (row, focus) = match stop {
            FontStop::Row(i) => (i, self.focus.clone()),
            FontStop::Step(i, more) => {
                self.font_step = Some((i, more));
                (i, self.focus.clone())
            }
            FontStop::Field(i) => {
                self.select_font_field(i - 1, cx);
                (i, self.font_fields[i - 1].read(cx).focus())
            }
            FontStop::Preview => (3, self.font_preview.read(cx).focus()),
        };
        self.selected = row;
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The value in effect in field `i`, all of it selected, so that typing replaces it.
    fn select_font_field(&mut self, i: usize, cx: &mut Context<Self>) {
        let text = self.font_field_saved(i);
        self.font_fields[i].update(cx, |f, cx| f.set_text_selected(&text, cx));
    }

    /// Up and Down in field `i`: one step from the number typed.
    pub(super) fn step_font_field(&mut self, i: usize, by: f32, cx: &mut Context<Self>) {
        self.apply_text_row(TextRow::of_font(i), cx);
        self.selected = i + 1;
        self.adjust(by, cx);
        self.select_font_field(i, cx);
    }

    /// A key of the page's rows: Enter and Space press the − or + that has the keys, Enter on a
    /// number row goes into its field. Whether it was one.
    pub(super) fn font_row_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match (self.font_stop(window, cx), key) {
            (Some(FontStop::Step(_, more)), "enter" | "space") => {
                self.adjust(if more { 1. } else { -1. }, cx);
                true
            }
            (Some(FontStop::Row(i @ 1..=2)), "enter") => {
                self.enter_font_stop(FontStop::Field(i), window, cx);
                true
            }
            (_, "up" | "down") => {
                self.font_step = None;
                false
            }
            _ => false,
        }
    }
}
