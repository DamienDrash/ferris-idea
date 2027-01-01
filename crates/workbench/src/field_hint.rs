//! The hint of an empty text field (`SPEC-0061` v34 behaviour 83): the grey text that says what to
//! type. It stands where the field's own text starts, so the caret is before its first letter.

use gpui::prelude::*;
use gpui::{App, Div, Entity, SharedString, div, px};

use crate::editor_view::{EditorView, TEXT_PADDING};
use crate::palette::Palette;
use crate::workbench_view::c;

/// `field` with `hint` in it while it is empty. It fills the place it is put in, as the field does.
pub(crate) fn with_hint(
    field: &Entity<EditorView>,
    hint: impl Into<SharedString>,
    cx: &App,
) -> Div {
    let empty = field.read(cx).state.buffer.len_chars() == 0;
    div()
        .relative()
        .size_full()
        .child(field.clone())
        .when(empty, |d| d.child(hint_over(hint)))
}

/// The hint alone, for a place that draws its field itself: a child of the element that the field
/// fills, on the field's first line.
pub(crate) fn hint_over(hint: impl Into<SharedString>) -> Div {
    let hint = hint.into();
    div()
        .absolute()
        .top_0()
        .left(px(TEXT_PADDING))
        .right_0()
        .h(px(crate::fonts::editor_line_height()))
        .flex()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(c(Palette::current().ui_dim))
        // not-shown: test id
        .debug_selector(|| format!("field-hint {hint}"))
        .child(hint.clone())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    fn sources(dir: &Path, all: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, all);
            } else if path.extension().is_some_and(|e| e == "rs") {
                all.push(path);
            }
        }
    }

    /// SPEC-0061 v34 AK-60: no view places the hint of a field by hand.
    #[test]
    fn every_hint_is_drawn_here() {
        let by_hand = regex::Regex::new(
            r"\.when\([^|]*(?i:empty|placeholder|hint)[^|]*\|d\| \{?\s*d\.child\(\s*div\(\)\s*\.absolute\(\)",
        )
        .unwrap();
        let mut all = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut found = Vec::new();
        for path in all {
            let text = std::fs::read_to_string(&path).unwrap();
            for m in by_hand.find_iter(&text) {
                let line = text[..m.start()].matches('\n').count() + 1;
                found.push(format!("{}:{line}", path.display()));
            }
        }
        assert!(found.is_empty(), "use field_hint::with_hint: {found:#?}");
    }
}
