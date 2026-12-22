//! The line authors in the editor's annotation column (`SPEC-0340` v9 behaviours 67–69): showing
//! them, following the records while they are shown, and their nodes in the semantic tree. Mapping
//! and painting are the annotation column's own.

use std::time::Duration;

use gpui::{Context, div, prelude::*, px};

use super::{EditorView, line_height};
use crate::blame_model::Column;
use crate::line_authors_model::LineAuthors;
use crate::semantics::{Annotated, Role, Semantics};

/// How often the records are looked at while the column shows them.
const WATCH: Duration = Duration::from_secs(1);

/// The test id of the authors' node that begins on 0-based `line`: `line-author-` and the line
/// counted from 1.
pub fn line_author_id(line: usize) -> String {
    format!("line-author-{}", line + 1)
}

impl EditorView {
    /// Shows `authors` in the annotation column, in place of Git annotations;
    /// [`EditorView::set_annotations`] with `None` closes it.
    pub fn set_line_authors(&mut self, authors: LineAuthors, cx: &mut Context<Self>) {
        self.annotation_hover = None;
        self.annotations = Some(Column::Authors(authors.clone()));
        self.remap_annotations(cx);
        cx.notify();
        // An agent's write is recorded after its text arrived: follow the records.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(WATCH).await;
                let shown = this.read_with(cx, |this, _| {
                    this.line_authors()
                        .filter(|a| a.same_source(&authors))
                        .cloned()
                });
                let Ok(Some(shown)) = shown else { return };
                let stale = cx.background_executor().spawn(async move { shown.stale() });
                if stale.await {
                    let _ = this.update(cx, |this, cx| this.remap_annotations(cx));
                }
            }
        })
        .detach();
    }

    /// The line authors shown, if any.
    pub fn line_authors(&self) -> Option<&LineAuthors> {
        match &self.annotations {
            Some(Column::Authors(a)) => Some(a),
            _ => None,
        }
    }

    /// Notes the newest undo step as not the person's, when it was made since `before`.
    pub(super) fn note_others_step(&mut self, before: Option<u64>) {
        let now = self.state.buffer.top_step();
        if now != before {
            self.others_steps.extend(now);
        }
    }

    /// Invisible boxes over the painted lines, one per run of lines with the same author, named
    /// for a screen reader; they take no clicks.
    pub(super) fn line_author_overlays(&self) -> Vec<gpui::AnyElement> {
        let Some(authors) = self.line_authors() else {
            return Vec::new();
        };
        let (origin, lines) = (self.last.origin, authors.lines());
        // First and last line of each run, with where it begins and ends.
        let mut runs: Vec<(usize, usize, gpui::Pixels, gpui::Pixels)> = Vec::new();
        for p in &self.last.lines {
            let Some(who) = lines.get(p.line) else {
                continue;
            };
            let (top, bottom) = (p.origin.y, p.origin.y + px(line_height()));
            match runs.last_mut() {
                Some(r) if p.line <= r.1 + 1 && lines.get(r.1) == Some(who) => {
                    (r.1, r.3) = (p.line, bottom)
                }
                _ => runs.push((p.line, p.line, top, bottom)),
            }
        }
        runs.into_iter()
            .filter_map(|(first, last, top, bottom)| {
                Some(
                    div()
                        .absolute()
                        .left_0()
                        .top(top - origin.y)
                        .w(self.last.annotation_x - origin.x)
                        .h(bottom - top)
                        .semantics(
                            Semantics::new(Role::Label)
                                .name(authors.spoken(first, last)?)
                                .test_id(line_author_id(first)),
                        )
                        .into_any_element(),
                )
            })
            .collect()
    }
}
