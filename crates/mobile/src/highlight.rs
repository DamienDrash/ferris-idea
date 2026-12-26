//! Highlighting of the open file (`SPEC-0382` behaviours 11 and 15): the desktop's tree-sitter
//! highlighter (`ferris-idea-languages`) and the scheme key of each capture (`ferris-idea-ui`), so
//! a word has the colour it has on the desktop. It works without a host. Offsets are UTF-16 code
//! units, as the apps' text views count them.

use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ferris_idea_languages::LanguageId;
use ferris_idea_languages::syntax::SyntaxDocument;
use ferris_idea_ui::theme::{capture_key, fallback};

use crate::lock;

/// A file larger than this opens without highlighting (behaviour 15).
pub const HIGHLIGHT_MAX_BYTES: u64 = 1 << 20;

/// The colour roles of the apps' tokens (behaviour 1); a capture of any other role stays plain
/// editor text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HighlightKind {
    /// `DEFAULT_KEYWORD`.
    Keyword,
    /// `DEFAULT_STRING`.
    String,
    /// `DEFAULT_NUMBER`.
    Number,
    /// Line, block and documentation comments.
    Comment,
    /// Function declarations, calls and methods.
    Function,
    /// Class names and type parameters.
    Type,
    /// `DEFAULT_METADATA`: annotations, attributes, decorators.
    Metadata,
    /// `DEFAULT_VALID_STRING_ESCAPE`.
    Escape,
}

/// A coloured run of the text, in UTF-16 code units.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HighlightRun {
    /// Start offset.
    pub start: u32,
    /// Length.
    pub length: u32,
    /// Its colour role.
    pub kind: HighlightKind,
}

/// The role of a desktop scheme key, following its fallback keys as the desktop scheme does
/// (`PY.FUNC_DEFINITION` is a function); `None` for plain text.
fn kind_of(key: &str) -> Option<HighlightKind> {
    let mut key = key;
    // The chains are a few keys long; the bound only guards against a cycle.
    for _ in 0..8 {
        if let Some(kind) = own_kind(key) {
            return Some(kind);
        }
        key = fallback(key)?;
    }
    None
}

fn own_kind(key: &str) -> Option<HighlightKind> {
    Some(match key {
        "DEFAULT_KEYWORD" => HighlightKind::Keyword,
        "DEFAULT_STRING" => HighlightKind::String,
        "DEFAULT_NUMBER" => HighlightKind::Number,
        "DEFAULT_LINE_COMMENT" | "DEFAULT_BLOCK_COMMENT" | "DEFAULT_DOC_COMMENT" => {
            HighlightKind::Comment
        }
        "DEFAULT_FUNCTION_DECLARATION"
        | "DEFAULT_FUNCTION_CALL"
        | "DEFAULT_INSTANCE_METHOD"
        | "DEFAULT_STATIC_METHOD" => HighlightKind::Function,
        "DEFAULT_CLASS_NAME" | "DEFAULT_INTERFACE_NAME" | "TYPE_PARAMETER_NAME_ATTRIBUTES" => {
            HighlightKind::Type
        }
        "DEFAULT_METADATA" => HighlightKind::Metadata,
        "DEFAULT_VALID_STRING_ESCAPE" => HighlightKind::Escape,
        _ => return None,
    })
}

struct State {
    doc: SyntaxDocument,
    /// The UTF-16 offset of each char, and of the end; empty when the text is ASCII.
    utf16: Vec<u32>,
}

impl State {
    fn new(language: LanguageId, tsx: bool, text: &str) -> Option<Self> {
        let doc = SyntaxDocument::new(language, tsx, text).ok()?;
        Some(Self {
            utf16: utf16_table(text),
            doc,
        })
    }

    /// The coloured runs that touch the chars of `range`, in order.
    fn runs(&self, range: Range<usize>) -> Vec<HighlightRun> {
        self.doc
            .highlight_range(range)
            .into_iter()
            .filter_map(|span| {
                let kind = kind_of(capture_key(&span.kind))?;
                let from = self.utf16_of(span.start);
                Some(HighlightRun {
                    start: from,
                    length: self.utf16_of(span.end) - from,
                    kind,
                })
            })
            .collect()
    }

    fn utf16_of(&self, char: usize) -> u32 {
        if self.utf16.is_empty() {
            char as u32
        } else {
            self.utf16[char.min(self.utf16.len() - 1)]
        }
    }

    fn char_of(&self, utf16: u32) -> usize {
        if self.utf16.is_empty() {
            utf16 as usize
        } else {
            self.utf16.partition_point(|&u| u < utf16)
        }
    }
}

fn utf16_table(text: &str) -> Vec<u32> {
    if text.is_ascii() {
        return Vec::new();
    }
    let mut at = 0u32;
    let mut table = Vec::with_capacity(text.len() + 1);
    for c in text.chars() {
        table.push(at);
        at += c.len_utf16() as u32;
    }
    table.push(at);
    table
}

/// The colours of a whole text, for the code of a Markdown preview (`SPEC-0326` behaviour 78).
pub(crate) fn highlighted(language: LanguageId, tsx: bool, text: &str) -> Vec<HighlightRun> {
    let state = State::new(language, tsx, text);
    state.map_or_else(Vec::new, |s| s.runs(0..text.chars().count()))
}

/// The highlighter of one open file: [`Highlighter::update`] after an edit (re-parsed
/// incrementally), [`Highlighter::runs`] for the lines on screen.
#[derive(uniffi::Object)]
pub struct Highlighter {
    language: Option<LanguageId>,
    tsx: bool,
    state: Mutex<Option<State>>,
}

#[uniffi::export]
impl Highlighter {
    /// A highlighter for the file at `path` (its language comes from the name).
    #[uniffi::constructor]
    pub fn new(path: String) -> Arc<Self> {
        let path = Path::new(&path);
        Arc::new(Self {
            language: LanguageId::detect_by_name(path),
            tsx: path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("tsx")),
            state: Mutex::new(None),
        })
    }

    /// Takes the editor's text; `false` when it is not highlighted: an unknown language, or more
    /// than [`HIGHLIGHT_MAX_BYTES`].
    pub fn update(&self, text: String) -> bool {
        let mut st = lock(&self.state);
        let Some(language) = self.language else {
            return false;
        };
        if text.len() as u64 > HIGHLIGHT_MAX_BYTES {
            *st = None;
            return false;
        }
        if let Some(state) = st.as_mut() {
            let (range, insert) = difference(state.doc.text(), &text);
            if state.doc.edit(range, insert).is_ok() {
                state.utf16 = utf16_table(&text);
                return true;
            }
        }
        *st = State::new(language, self.tsx, &text);
        st.is_some()
    }

    /// The coloured runs that touch `start..end` (UTF-16), in order.
    pub fn runs(&self, start: u32, end: u32) -> Vec<HighlightRun> {
        let st = lock(&self.state);
        let Some(state) = st.as_ref() else {
            return Vec::new();
        };
        let range = state.char_of(start)..state.char_of(end);
        state.runs(range)
    }
}

/// The char range of `old` that `new` replaces, and its replacement: the text between the common
/// start and the common end.
fn difference<'a>(old: &str, new: &'a str) -> (Range<usize>, &'a str) {
    let prefix: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let (old_rest, new_rest) = (&old[prefix..], &new[prefix..]);
    let suffix: usize = old_rest
        .chars()
        .rev()
        .zip(new_rest.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>()
        .min(old_rest.len().min(new_rest.len()));
    let start = old[..prefix].chars().count();
    let removed = old_rest[..old_rest.len() - suffix].chars().count();
    (start..start + removed, &new_rest[..new_rest.len() - suffix])
}

#[cfg(test)]
mod tests {
    use super::difference;

    #[test]
    fn difference_is_the_text_between_common_start_and_end() {
        assert_eq!(difference("abc", "abXc"), (2..2, "X"));
        assert_eq!(difference("aaa", "aa"), (2..3, ""));
        assert_eq!(difference("é1é", "é22é"), (1..2, "22"));
        assert_eq!(difference("", "x"), (0..0, "x"));
    }
}
