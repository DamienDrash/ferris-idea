//! The text of an editor as it is shown (`SPEC-0319` v21 behaviour 45f): its visible lines with
//! where their characters stand, the caret and the selection.

use serde::{Deserialize, Serialize};

use crate::tree::{ElementId, Fnv};

/// The most characters of one line that are given: a line of a minified file can hold a million.
pub const LINE_CHARS: usize = 2_000;

/// The characters of one run: a run's words are counted in a byte, so a longer line has several.
pub const RUN_CHARS: usize = 200;

/// A place between two characters: the line in the document and the characters before it, both
/// counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Place {
    /// The line.
    pub line: usize,
    /// The characters of the line before it.
    pub column: usize,
}

/// A line that is shown.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShownLine {
    /// Its number in the document, counted from 0.
    pub number: usize,
    /// The column of the first character given: 0, but for a very long line with the caret far in it.
    pub from: usize,
    /// Its text from there, without the line break, at most [`LINE_CHARS`] characters.
    pub text: String,
    /// Whether another line of the document follows.
    pub breaks: bool,
    /// Its upper left corner in the window, in pixels.
    pub at: (f32, f32),
    /// Its height in pixels.
    pub height: f32,
    /// Where each character of `text` starts, and where the last one ends, from `at`.
    pub edges: Vec<f32>,
}

impl ShownLine {
    /// The number of runs it is given in.
    pub fn runs(&self) -> usize {
        (self.edges.len().saturating_sub(1))
            .div_ceil(RUN_CHARS)
            .max(1)
    }
}

/// What an editor shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShownText {
    /// The lines in view, from the top.
    pub lines: Vec<ShownLine>,
    /// Where the selection started; the caret itself without one.
    pub anchor: Place,
    /// The caret.
    pub caret: Place,
}

impl ShownText {
    /// The lines as one text.
    pub fn value(&self) -> String {
        let mut value = String::with_capacity(self.lines.iter().map(|l| l.text.len() + 1).sum());
        for line in &self.lines {
            value.push_str(&line.text);
            if line.breaks {
                value.push('\n');
            }
        }
        value
    }

    /// Whether both have the same lines in as many runs, so the same nodes in the same places.
    pub fn same_runs(&self, other: &Self) -> bool {
        self.lines.len() == other.lines.len()
            && (self.lines.iter().zip(&other.lines))
                .all(|(a, b)| a.number == b.number && a.runs() == b.runs())
    }

    /// Where `place` is in what is shown: the index of its line, of the run in it and of the
    /// character in that. A place above or below the lines shown, or in a folded one, is at the
    /// nearest shown.
    pub fn index(&self, place: Place) -> Option<(usize, usize, usize)> {
        let last = self.lines.len().checked_sub(1)?;
        let at = self.lines.partition_point(|l| l.number < place.line);
        let (at, column) = match self.lines.get(at) {
            Some(line) if line.number == place.line => (at, place.column),
            Some(_) => (at, 0),
            None => (last, usize::MAX),
        };
        let line = &self.lines[at];
        let chars = line.edges.len().saturating_sub(1);
        let column = column.saturating_sub(line.from).min(chars);
        let run = (column / RUN_CHARS).min(line.runs() - 1);
        Some((at, run, column - run * RUN_CHARS))
    }

    /// Whether the line of the caret is shown, and the caret in the part of it that is given.
    pub fn caret_shown(&self) -> bool {
        self.lines.iter().any(|l| {
            let to = l.from + l.edges.len().saturating_sub(1);
            l.number == self.caret.line && (l.from..=to).contains(&self.caret.column)
        })
    }
}

/// The first column of a line of `length` characters that is given when the caret is at `caret` in
/// it: it moves in steps, so the text stays while the caret moves a little.
pub fn first_column(length: usize, caret: Option<usize>) -> usize {
    const STEP: usize = LINE_CHARS / 2;
    match caret {
        Some(caret) if length > LINE_CHARS => (caret / STEP).saturating_sub(1) * STEP,
        _ => 0,
    }
}

/// The node of run `run` of line `line` in the text of the node `of`.
pub fn run_id(of: ElementId, line: usize, run: usize) -> ElementId {
    use std::fmt::Write;
    let mut key = Fnv::new();
    // Writing into the hash cannot fail.
    let _ = write!(key, "run:{of}:{line}:{run}");
    key.id()
}

/// Where the words of `run` start, in characters: spaces belong to the word before them, a sign
/// that is no letter, digit or underscore starts a word of its own kind.
pub fn word_starts(run: &str) -> Vec<u8> {
    let kind = |c: char| match c {
        c if c.is_whitespace() => 0,
        c if c.is_alphanumeric() || c == '_' => 1,
        _ => 2,
    };
    let mut before = None;
    let mut starts = Vec::new();
    for (at, c) in run.chars().enumerate().take(usize::from(u8::MAX) + 1) {
        let kind = kind(c);
        if before != Some(kind) && (kind != 0 || at == 0) {
            starts.push(at as u8);
        }
        before = Some(kind);
    }
    starts
}

/// A place as people count it, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownPlace {
    /// The line.
    pub line: usize,
    /// The column.
    pub column: usize,
}

impl From<Place> for ShownPlace {
    fn from(p: Place) -> Self {
        Self {
            line: p.line + 1,
            column: p.column + 1,
        }
    }
}

/// The first and the last end of a selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownSelection {
    /// Where it begins.
    pub from: ShownPlace,
    /// Where it ends.
    pub to: ShownPlace,
}

impl ShownText {
    /// The selection, first end first; `None` without one.
    pub fn selection(&self) -> Option<ShownSelection> {
        let (a, b) = (self.anchor, self.caret);
        (a != b).then(|| ShownSelection {
            from: a.min(b).into(),
            to: a.max(b).into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(number: usize, text: &str) -> ShownLine {
        ShownLine {
            number,
            text: text.into(),
            breaks: true,
            edges: (0..=text.chars().count()).map(|i| i as f32).collect(),
            ..ShownLine::default()
        }
    }

    #[test]
    fn a_place_is_found_in_the_lines_shown() {
        let long = "x".repeat(450);
        let text = ShownText {
            lines: vec![line(4, "grün"), line(7, &long), line(8, "")],
            ..ShownText::default()
        };
        let at = |line, column| text.index(Place { line, column });
        assert_eq!(at(4, 2), Some((0, 0, 2)));
        assert_eq!(at(4, 99), Some((0, 0, 4)), "past the end of the line");
        assert_eq!(at(7, 200), Some((1, 1, 0)));
        assert_eq!(at(7, 450), Some((1, 2, 50)));
        assert_eq!(at(8, 0), Some((2, 0, 0)));
        assert_eq!(at(1, 3), Some((0, 0, 0)), "above");
        assert_eq!(at(5, 3), Some((1, 0, 0)), "folded away");
        assert_eq!(at(99, 3), Some((2, 0, 0)), "below");
        assert_eq!(ShownText::default().index(Place::default()), None);
    }

    #[test]
    fn a_full_run_ends_in_itself() {
        let text = ShownText {
            lines: vec![line(0, &"x".repeat(RUN_CHARS))],
            ..ShownText::default()
        };
        let end = Place {
            line: 0,
            column: RUN_CHARS,
        };
        assert_eq!(text.index(end), Some((0, 0, RUN_CHARS)));
    }

    #[test]
    fn words_start_where_the_kind_of_sign_changes() {
        assert_eq!(
            word_starts("  let grüße_1 = f(x);"),
            [0, 2, 6, 14, 16, 17, 18, 19]
        );
        assert!(word_starts("").is_empty());
    }

    #[test]
    fn a_very_long_line_is_given_around_the_caret() {
        assert_eq!(first_column(LINE_CHARS, Some(1_999)), 0);
        assert_eq!(first_column(1_000_000, None), 0);
        assert_eq!(first_column(1_000_000, Some(1_500)), 0);
        assert_eq!(first_column(1_000_000, Some(2_000)), 1_000);
        assert_eq!(first_column(1_000_000, Some(2_999)), 1_000);
        let from = first_column(1_000_000, Some(500_123));
        assert!((from..from + LINE_CHARS).contains(&500_123));
    }
}
