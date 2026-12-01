//! The thirteenth package of workbench actions that exist under their keymap id
//! (`docs/research/KEYMAP_COVERAGE.md`): Surround with Live Template, the custom folding
//! templates around the selected lines (`SPEC-0072` v23 behaviour 58), and Dump Lookup Element
//! Weights, the order keys of the open completion list (behaviour 59).

use std::ops::Range;

use gpui::{ClipboardItem, Context, Window};

use super::WorkbenchView;

/// The status text where the file has no line comment for the templates (behaviour 58).
pub const NO_SURROUND_TEMPLATES: &str = "No live templates to surround with in this file";

/// The status text of Dump Lookup Element Weights without an open completion list (behaviour 59).
pub const NO_LOOKUP: &str = "Dump Lookup Element Weights needs an open completion list";

/// A template that surrounds the selected lines (behaviour 58).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurroundTemplate {
    /// `region` and `endregion` comments.
    Region,
    /// `<editor-fold desc="">` and `</editor-fold>` comments.
    EditorFold,
}

impl SurroundTemplate {
    /// The templates in the order of the popup.
    pub const ALL: [SurroundTemplate; 2] = [SurroundTemplate::Region, SurroundTemplate::EditorFold];

    /// The template's row in the popup.
    pub fn label(self) -> &'static str {
        match self {
            SurroundTemplate::Region => "region...endregion Comments",
            SurroundTemplate::EditorFold => "<editor-fold...> Comments",
        }
    }
}

/// The text placeholder of a surround template, selected after inserting it.
pub const DESCRIPTION: &str = "Description";

/// What surrounding lines `first..=last` (0-based) of `text` with `template` changes: the char
/// range of those lines (without the last line's line break), its new text, and the char range
/// selected afterwards (the description in the opening comment). The two comment lines take the
/// smallest indent of the lines that are not blank and the line comment `comment` of the file's
/// language (behaviour 58).
pub fn surround_lines(
    text: &str,
    first: usize,
    last: usize,
    comment: &str,
    template: SurroundTemplate,
) -> Option<(Range<usize>, String, Range<usize>)> {
    let lines: Vec<&str> = text.split('\n').collect();
    if first > last || last >= lines.len() {
        return None;
    }
    let start: usize = lines[..first].iter().map(|l| l.chars().count() + 1).sum();
    let body = lines[first..=last].join("\n");
    let end = start + body.chars().count();
    let indent = lines[first..=last]
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let trimmed = l.trim_start();
            &l[..l.len() - trimmed.len()]
        })
        .min_by_key(|i| i.chars().count())
        .unwrap_or("");
    let (open_head, open_tail, close) = match template {
        SurroundTemplate::Region => (
            format!("{indent}{comment}region "),
            String::new(),
            format!("{indent}{comment}endregion"),
        ),
        SurroundTemplate::EditorFold => (
            format!("{indent}{comment} <editor-fold desc=\""),
            "\">".to_owned(),
            format!("{indent}{comment} </editor-fold>"),
        ),
    };
    let new_text = format!("{open_head}{DESCRIPTION}{open_tail}\n{body}\n{close}");
    let at = start + open_head.chars().count();
    Some((start..end, new_text, at..at + DESCRIPTION.chars().count()))
}

impl WorkbenchView {
    /// The actions of the thirteenth package by id; false for another id or where the action is
    /// not available (then the next action of the chord is tried).
    pub(super) fn run_thirteenth_package_action(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match id {
            "SurroundWithLiveTemplate" => {
                if self.active_editor().is_none() {
                    return false;
                }
                self.surround_with_live_template(window, cx);
                true
            }
            "DumpLookupElementWeights" => {
                self.dump_lookup_element_weights(cx);
                true
            }
            _ => false,
        }
    }

    /// `SurroundWithLiveTemplate` (⌥⌘J, Ctrl+Alt+J): the templates that surround the selected
    /// lines, or the caret's line, in a popup; the chosen one is inserted (behaviour 58).
    fn surround_with_live_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        if editor.read(cx).state.comment.is_none() {
            self.status = Some(NO_SURROUND_TEMPLATES.into());
            cx.notify();
            return;
        }
        let items = SurroundTemplate::ALL
            .iter()
            .map(|t| t.label().to_owned())
            .collect();
        self.show_jvm_popup(
            "Surround with Live Template".into(),
            items,
            window,
            cx,
            |this, i, _window, cx| {
                this.surround_with_template(SurroundTemplate::ALL[i], cx);
            },
        );
    }

    /// Inserts `template` around the selected lines of the active editor, or its caret's line,
    /// in one undoable edit, and selects the description (behaviour 58).
    pub fn surround_with_template(&mut self, template: SurroundTemplate, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let change = {
            let e = editor.read(cx);
            let Some(comment) = e.state.comment.clone() else {
                return;
            };
            let caret = e.state.carets.primary();
            let (a, b) = (caret.anchor.min(caret.head), caret.anchor.max(caret.head));
            let first = e.line_of(a);
            let mut last = e.line_of(b);
            // A selection that ends at the start of a line does not take that line.
            let last_start = e
                .state
                .buffer
                .position_to_offset(ferris_idea_editor::Position::new(last, 0))
                .ok();
            if b > a && last > first && last_start == Some(b) {
                last -= 1;
            }
            surround_lines(&e.state.buffer.text(), first, last, &comment, template)
        };
        let Some((range, text, select)) = change else {
            return;
        };
        editor.update(cx, |e, cx| {
            e.replace_ranges(&[(range, text)], cx);
            e.select_range(select, cx);
        });
        self.status = Some(format!("Surrounded with {}", template.label()));
        cx.notify();
    }

    /// `DumpLookupElementWeights` (⌥⇧⌘W, Ctrl+Alt+Shift+W): the order keys of each item of the
    /// open completion list, one line per item, on the clipboard; the status says how many
    /// (behaviour 59).
    fn dump_lookup_element_weights(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.completion.as_ref() else {
            self.status = Some(NO_LOOKUP.into());
            cx.notify();
            return;
        };
        let lines = ferris_idea_languages::completion_filter::weights(&c.shown, &c.prefix);
        let text = lines.join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status = Some(format!(
            "Weights of {} suggestions copied to the clipboard",
            lines.len()
        ));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_languages::folding::{RegionMarker, region_marker};

    /// SPEC-0072 v23 AK-44 (behaviour 58): both templates surround the lines with the smallest
    /// indent of the lines that are not blank, select the description, and fold as custom
    /// regions.
    #[test]
    fn surround_templates_wrap_the_lines() {
        let text = "fn a() {\n    let x = 1;\n\n        y();\n}\n";
        let (range, new, select) =
            surround_lines(text, 1, 3, "//", SurroundTemplate::Region).expect("lines");
        assert_eq!(range, 9..37);
        assert_eq!(
            new,
            "    //region Description\n    let x = 1;\n\n        y();\n    //endregion"
        );
        let mut after: String = text.chars().take(range.start).collect();
        after.push_str(&new);
        after.extend(text.chars().skip(range.end));
        let selected: String = after
            .chars()
            .skip(select.start)
            .take(select.len())
            .collect();
        assert_eq!(selected, DESCRIPTION);
        let lines: Vec<&str> = after.lines().collect();
        assert_eq!(
            region_marker(lines[1]),
            Some(RegionMarker::Start(DESCRIPTION.into()))
        );
        assert_eq!(region_marker(lines[5]), Some(RegionMarker::End));
        assert_eq!(lines[6], "}");

        let (_, fold, select) =
            surround_lines("x = 1", 0, 0, "#", SurroundTemplate::EditorFold).expect("line");
        assert_eq!(
            fold,
            "# <editor-fold desc=\"Description\">\nx = 1\n# </editor-fold>"
        );
        assert_eq!(select, 21..32);
        let fold_lines: Vec<&str> = fold.lines().collect();
        assert_eq!(
            region_marker(fold_lines[0]),
            Some(RegionMarker::Start(DESCRIPTION.into()))
        );
        assert_eq!(region_marker(fold_lines[2]), Some(RegionMarker::End));

        // Lines past the end, and a reversed range, change nothing.
        assert!(surround_lines("a", 0, 1, "//", SurroundTemplate::Region).is_none());
        assert!(surround_lines("a\nb", 1, 0, "//", SurroundTemplate::Region).is_none());
    }
}
