//! The message field of the AI Chat window wraps (`SPEC-0363` v1.13 behaviour 48a): a line wider
//! than the field goes on in the next row, at a space where it has one; the caret moves by rows and
//! stays in view. Only a field made with [`EditorView::message_field`] wraps.

use ferris_idea_editor::{Caret, Carets};
use gpui::{Bounds, Context, Pixels, Point, ShapedLine, TextRun, Window, point, px, size};

use super::{
    EditorView, Frame, LastLayout, PaintedLine, TEXT_PADDING, color, editor_font, line_height,
};
use crate::layout::{self, DisplayLine};
use crate::palette::Palette;

/// A row: chars `start..end` of the text, on `line`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    line: usize,
    start: usize,
    end: usize,
    /// The line goes on in the next row.
    goes_on: bool,
}

impl Row {
    /// The last place the caret can have in this row: the end of a row whose line goes on is the
    /// start of the next one.
    fn last(&self) -> usize {
        if self.goes_on { self.end - 1 } else { self.end }
    }
}

/// The rows of a wrapping field and where the last frame put them.
#[derive(Default)]
pub(super) struct Wrap {
    rows: Vec<Row>,
    /// What `rows` was made for: revision, width, font size.
    made_for: Option<(u64, f32, f32)>,
    painted: Vec<(Row, PaintedLine)>,
    scroll: f32,
    /// The caret, revision, width and height for which the caret was last brought into view.
    seen: Option<(usize, u64, f32, f32)>,
    /// The column ↑ and ↓ keep, while the caret is where they put it.
    goal: Option<(usize, usize)>,
}

impl Wrap {
    fn row_of(&self, at: usize) -> usize {
        self.rows
            .partition_point(|r| r.start <= at)
            .saturating_sub(1)
    }
}

/// Whether `ch` belongs to the character before it, `before` (an accent, a joined emoji).
fn belongs(before: char, ch: char) -> bool {
    before == '\u{200d}'
        || matches!(ch, '\u{200d}' | '\u{300}'..='\u{36f}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}')
}

/// The bytes of `text` where a new row starts, for rows `width` wide; `x` is where a byte is drawn.
/// Spaces at the end of a row take no room; a word wider than a row is cut.
fn breaks(text: &str, width: f32, x: impl Fn(usize) -> f32) -> Vec<usize> {
    let mut out = Vec::new();
    let (mut from, mut word, mut before) = (0, 0, ' ');
    for (i, ch) in text.char_indices() {
        let end = i + ch.len_utf8();
        if ch == ' ' {
            word = end;
        } else if i > from && x(end) - x(from) > width && !belongs(before, ch) {
            from = if word > from { word } else { i };
            out.push(from);
        }
        before = ch;
    }
    out
}

impl EditorView {
    /// A field for a message: its long lines wrap.
    pub fn message_field(cx: &mut Context<Self>) -> Self {
        Self {
            wrap: Some(Wrap::default()),
            ..Self::field(cx)
        }
    }

    /// The rows of a wrapping field in the width it was last drawn with.
    pub fn wrapped_rows(&mut self, window: &Window) -> usize {
        if self.view_width > 0.0 {
            self.make_rows(self.view_width, window);
        }
        match &self.wrap {
            Some(w) if !w.rows.is_empty() => w.rows.len(),
            _ => self.state.buffer.len_lines(),
        }
    }

    /// The first char of the first row in view and the row of the view the caret is in; `None`
    /// while the caret's row is not in view as a whole. For tests.
    pub fn wrapped_view(&self) -> Option<(usize, usize)> {
        let w = self.wrap.as_ref()?;
        let head = self.state.carets.primary().head;
        let first = w.painted.first()?.0;
        let (_, p) = w
            .painted
            .iter()
            .find(|(r, _)| (r.start..=r.last()).contains(&head))?;
        let top = f32::from(p.origin.y - self.last.origin.y);
        let whole = top >= -0.5 && top + line_height() <= self.view_height + 0.5;
        whole.then(|| (first.start, (top / line_height()).round() as usize))
    }

    fn make_rows(&mut self, width: f32, window: &Window) {
        let font_size = crate::fonts::editor_font_size();
        let made_for = Some((self.revision, width, font_size));
        if self.wrap.as_ref().is_none_or(|w| w.made_for == made_for) {
            return;
        }
        let room = (width - 2.0 * TEXT_PADDING).max(1.0);
        let mut rows = Vec::new();
        for line in 0..self.state.buffer.len_lines() {
            let text = self.state.buffer.line(line).unwrap_or_default();
            let display = DisplayLine::with_tab_width(&text, self.tab_width);
            let shaped = shape(&display.text, window);
            let first = self.line_start(line);
            let mut start = first;
            for byte in breaks(&display.text, room, |b| f32::from(shaped.x_for_index(b))) {
                let end = first + display.column_of(byte);
                if end > start {
                    rows.push(Row {
                        line,
                        start,
                        end,
                        goes_on: true,
                    });
                    start = end;
                }
            }
            rows.push(Row {
                line,
                start,
                end: first + text.chars().count(),
                goes_on: false,
            });
        }
        if let Some(w) = &mut self.wrap {
            w.rows = rows;
            w.made_for = made_for;
        }
    }

    /// [`EditorView::prepare`] of a wrapping field.
    pub(super) fn prepare_wrapped(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
        let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        if self.view_width != width {
            // Whoever gives the field its height asks again with this width.
            window.on_next_frame(|window, _| window.refresh());
        }
        (self.view_width, self.view_height, self.laid_out) = (width, height, true);
        self.make_rows(width, window);
        let head = self.state.carets.primary().head;
        let seen = Some((head, self.revision, width, height));
        let Some(wrap) = &mut self.wrap else {
            return Frame::default();
        };
        let lh = line_height();
        if wrap.seen != seen {
            wrap.seen = seen;
            wrap.scroll = layout::reveal(wrap.scroll, height, lh, wrap.row_of(head));
        }
        wrap.scroll = wrap
            .scroll
            .clamp(0.0, (wrap.rows.len() as f32 * lh - height).max(0.0));
        let (first, count) = layout::visible_lines(wrap.scroll, height, lh, wrap.rows.len());
        let shown: Vec<Row> = wrap.rows[first..first + count].to_vec();
        let top = bounds.origin.y - px(wrap.scroll - first as f32 * lh);
        self.state.viewport.first_line = shown.first().map_or(0, |r| r.line);
        self.state.viewport.lines = (height / lh).floor().max(1.0) as usize;
        let cell = shape("0", window).width;
        let end_x = bounds.origin.x + px(width - 2.0);
        let mut frame = Frame {
            bounds,
            gutter_x: bounds.origin.x,
            field: true,
            ..Frame::default()
        };
        let mut painted = Vec::with_capacity(count);
        for (i, row) in shown.into_iter().enumerate() {
            let line = self.state.buffer.line(row.line).unwrap_or_default();
            let skip = row.start - self.line_start(row.line);
            let text: String = line.chars().skip(skip).take(row.end - row.start).collect();
            let display = DisplayLine::with_tab_width(&text, self.tab_width);
            let shaped = shape(&display.text, window);
            let origin = point(bounds.origin.x + px(TEXT_PADDING), top + px(i as f32 * lh));
            let x = |at: usize| {
                (origin.x + shaped.x_for_index(display.byte_of(at - row.start))).min(end_x)
            };
            for caret in self.state.carets.carets() {
                let range = caret.range();
                if range.start < range.end && range.start <= row.end && range.end > row.start {
                    let from = x(range.start.max(row.start));
                    let mut to = x(range.end.min(row.end));
                    if range.end > row.end && !row.goes_on {
                        to += cell; // the selected line break
                    }
                    frame
                        .selections
                        .push(Bounds::new(point(from, origin.y), size(to - from, px(lh))));
                }
                if (row.start..=row.last()).contains(&caret.head) {
                    frame.carets.push(Bounds::new(
                        point(x(caret.head), origin.y),
                        size(px(layout::caret_width(false, 0.0, f32::from(cell))), px(lh)),
                    ));
                }
            }
            if let Some(m) = &self.marked
                && m.start < row.end
                && m.end > row.start
            {
                let byte = |at: usize| display.byte_of(at.clamp(row.start, row.end) - row.start);
                frame.composition.push((i, byte(m.start)..byte(m.end)));
            }
            frame.lines.push((origin, shaped.clone()));
            painted.push((
                row,
                PaintedLine {
                    line: row.line,
                    display,
                    shaped,
                    origin,
                    above: false,
                    italic: Vec::new(),
                },
            ));
        }
        self.last = LastLayout {
            lines: painted.iter().map(|(_, p)| p.clone()).collect(),
            gutter_x: bounds.origin.x,
            origin: bounds.origin,
            bounds,
            annotation_x: bounds.origin.x,
            costs_x: bounds.origin.x,
            ..LastLayout::default()
        };
        if let Some(w) = &mut self.wrap {
            w.painted = painted;
        }
        frame
    }

    /// The char at `position` of a wrapping field.
    pub(super) fn wrapped_offset_at(&self, position: Point<Pixels>) -> Option<usize> {
        let painted = &self.wrap.as_ref()?.painted;
        let first = painted.first()?.1.origin.y;
        let row = ((position.y - first) / px(line_height())).floor().max(0.0) as usize;
        let (row, p) = painted.get(row).or(painted.last())?;
        let byte = p.shaped.closest_index_for_x(position.x - p.origin.x);
        Some((row.start + p.display.column_of(byte)).min(row.last()))
    }

    /// Where char `at` of a wrapping field is drawn.
    pub(super) fn wrapped_bounds(&self, at: usize) -> Option<Bounds<Pixels>> {
        let painted = &self.wrap.as_ref()?.painted;
        let (row, p) = painted
            .iter()
            .find(|(r, _)| (r.start..=r.last()).contains(&at))?;
        let x = p.shaped.x_for_index(p.display.byte_of(at - row.start));
        Some(Bounds::new(
            point(p.origin.x + x, p.origin.y),
            size(px(2.0), px(line_height())),
        ))
    }

    /// ↑ and ↓ of a wrapping field go by rows; on the first and the last row they do what they do
    /// in every text. Whether the caret moved.
    pub(super) fn wrapped_move(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let (down, select) = match id {
            "EditorUp" => (false, false),
            "EditorDown" => (true, false),
            "EditorUpWithSelection" => (false, true),
            "EditorDownWithSelection" => (true, true),
            _ => return false,
        };
        let caret = self.state.carets.primary();
        let several = self.state.carets.carets().len() > 1;
        let revision = self.revision;
        let Some(w) = &mut self.wrap else {
            return false;
        };
        if several || w.made_for.is_none_or(|(r, _, _)| r != revision) {
            return false;
        }
        let at = w.row_of(caret.head);
        let to = if down {
            Some(at + 1)
        } else {
            at.checked_sub(1)
        };
        let (Some(from), Some(to)) = (w.rows.get(at), to.and_then(|to| w.rows.get(to))) else {
            return false;
        };
        let column = match w.goal {
            Some((head, column)) if head == caret.head => column,
            _ => caret.head - from.start,
        };
        let head = (to.start + column).min(to.last());
        w.goal = Some((head, column));
        self.state.carets = if select {
            Carets::from_carets(vec![Caret::select(caret.anchor, head)])
        } else {
            Carets::new(head)
        };
        self.after_change(true, cx);
        cx.notify();
        true
    }

    /// The wheel over a wrapping field. Whether it is one.
    pub(super) fn wrapped_scroll(&mut self, by: f32, cx: &mut Context<Self>) -> bool {
        let height = self.view_height;
        let Some(w) = &mut self.wrap else {
            return false;
        };
        let max = (w.rows.len() as f32 * line_height() - height).max(0.0);
        w.scroll = (w.scroll - by).clamp(0.0, max);
        cx.notify();
        true
    }
}

fn shape(text: &str, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: editor_font(),
        color: color(Palette::current().text),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = px(crate::fonts::editor_font_size());
    window
        .text_system()
        .shape_line(text.to_owned().into(), size, &[run], None)
}

#[cfg(test)]
mod tests {
    use super::breaks;

    fn rows(text: &str, width: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut from = 0;
        let x = |b: usize| text[..b].chars().count() as f32;
        for at in breaks(text, width as f32, x) {
            out.push(text[from..at].to_owned());
            from = at;
        }
        out.push(text[from..].to_owned());
        out
    }

    #[test]
    fn lines_break_at_spaces_and_long_words_are_cut() {
        assert_eq!(rows("", 5), [""]);
        assert_eq!(rows("one two", 7), ["one two"]);
        assert_eq!(rows("one two three", 7), ["one two ", "three"]);
        assert_eq!(rows("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(rows("ab cdefghij", 4), ["ab ", "cdef", "ghij"]);
        assert_eq!(rows("ab      cd", 3), ["ab      ", "cd"]);
        assert_eq!(rows("日本語日本語", 4), ["日本語日", "本語"]);
        assert_eq!(rows("abce\u{301}", 4), ["abce\u{301}"]);
    }
}
