//! Which mouse pointer the parts of the editor have (`SPEC-0061` v32 behaviour 80): the text pointer
//! over text, the arrow over what a click acts on, and the pointing hand over a name while the
//! modifier of a jump to the declaration is held (`SPEC-0071`).

use super::*;
use gpui::{CursorStyle, Hitbox, HitboxBehavior};

impl EditorView {
    /// The parts of the last frame with their pointers, a later one over an earlier one.
    fn pointer_parts(&self) -> Vec<(Bounds<Pixels>, CursorStyle)> {
        let all = self.last.bounds;
        if self.field {
            return vec![(all, CursorStyle::IBeam)];
        }
        let right = all.origin.x + all.size.width;
        let from = |x: Pixels, y: Pixels, height: Pixels| {
            Bounds::new(point(x, y), size((right - x).max(px(0.)), height))
        };
        let mut parts = vec![(
            from(self.last.gutter_x, all.origin.y, all.size.height),
            CursorStyle::IBeam,
        )];
        // Behind the text of a folded line a click unfolds it.
        for line in self.last.lines.iter().filter(|l| !l.above) {
            if self.folds.folded_at(line.line).is_some() {
                let end = line.origin.x + line.shaped.width;
                parts.push((
                    from(end, line.origin.y, px(line_height())),
                    CursorStyle::Arrow,
                ));
            }
        }
        // Usage counts and authors between the lines are buttons.
        let hints = self.last.usage_hits.iter().map(|(b, _)| *b);
        let hints = hints.chain(self.last.author_hints.iter().map(|(b, _, _)| *b));
        parts.extend(hints.map(|b| (b, CursorStyle::Arrow)));
        if let Some(word) = self.jump_name.clone().and_then(|w| self.word_bounds(w)) {
            parts.push((word, CursorStyle::PointingHand));
        }
        parts
    }

    /// Where the last frame drew `word`, a stretch of one line.
    fn word_bounds(&self, word: Range<usize>) -> Option<Bounds<Pixels>> {
        let line = self.line_of(word.start);
        let start = self.line_start(line);
        let painted = self
            .last
            .lines
            .iter()
            .find(|p| !p.above && p.line == line)?;
        let x = |at: usize| {
            let byte = painted.display.byte_of(at - start);
            painted.origin.x + painted.shaped.x_for_index(byte)
        };
        let (from, to) = (x(word.start), x(word.end));
        Some(Bounds::new(
            point(from, painted.origin.y),
            size(to - from, px(line_height())),
        ))
    }

    /// The parts as hitboxes of the frame being drawn.
    pub(super) fn pointer_hitboxes(&self, window: &mut Window) -> Vec<(Hitbox, CursorStyle)> {
        let parts = self.pointer_parts().into_iter();
        parts
            .map(|(b, style)| (window.insert_hitbox(b, HitboxBehavior::Normal), style))
            .collect()
    }

    /// Follows the name a click with these modifiers would jump from, with the pointer at
    /// `position`. Keywords, comments, strings and numbers are no names.
    pub(super) fn track_jump_name(
        &mut self,
        position: gpui::Point<Pixels>,
        m: &gpui::Modifiers,
        cx: &mut Context<Self>,
    ) {
        // As the click decides (`EditorView::on_mouse_down`).
        let held = match cfg!(target_os = "macos") {
            true => m.platform,
            false => m.control,
        };
        let jumps = held && !m.shift && !m.alt && !self.field;
        let name = jumps
            .then(|| self.char_under(position))
            .flatten()
            .and_then(|at| crate::doc_model::word_at(|i| self.state.buffer.char_at(i), at))
            .filter(|w| {
                let first = self.state.buffer.char_at(w.start);
                first.is_some_and(|c| c.is_alphabetic() || c == '_')
                    && !self.syntax_style_at(w.start).is_some_and(|(kind, _)| {
                        ["keyword", "comment", "string", "number", "boolean"]
                            .iter()
                            .any(|k| kind.starts_with(k))
                    })
            });
        if name != self.jump_name {
            self.jump_name = name;
            cx.notify();
        }
    }
}
