//! Where the host's problems are marked in the open file (`SPEC-0382` behaviour 14). A problem
//! comes with its line and column only, so the mark covers the word that starts there, or one
//! character where there is none.

use crate::{Problem, ProblemSeverity, TextMatch};

/// The mark of a problem in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ProblemMark {
    /// How bad it is; a weak one gets no mark.
    pub severity: ProblemSeverity,
    /// Line, from 1.
    pub line: u32,
    /// What is underlined, in UTF-16 code units.
    pub range: TextMatch,
}

/// The marks of `problems` in `text`, in the order of the problems. A problem whose place the text
/// no longer has gets none.
#[uniffi::export]
#[must_use]
pub fn problem_marks(text: String, problems: Vec<Problem>) -> Vec<ProblemMark> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        lines.push((start, line.trim_end_matches(['\n', '\r'])));
        start += utf16(line);
    }
    problems
        .iter()
        .filter(|p| p.severity != ProblemSeverity::Weak)
        .filter_map(|p| {
            let (start, line) = *lines.get(usize::try_from(p.line).ok()?.checked_sub(1)?)?;
            let column = usize::try_from(p.column).ok()?.saturating_sub(1);
            let (at, first) = line.char_indices().nth(column)?;
            let rest = &line[at..];
            let word = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let marked = &rest[..word.max(first.len_utf8())];
            Some(ProblemMark {
                severity: p.severity,
                line: p.line,
                range: TextMatch {
                    start: start + utf16(&line[..at]),
                    length: utf16(marked),
                },
            })
        })
        .collect()
}

fn utf16(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}
