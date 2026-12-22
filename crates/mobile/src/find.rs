//! Find and replace in the open file (`SPEC-0382` behaviour 12): match case, whole words and a
//! regular expression, on the editor's text in either mode. Offsets are UTF-16 code units, as the
//! apps' text views count them; the editor takes a replaced text as one undo step.

use regex::{Regex, RegexBuilder};

/// At most this many matches are marked and counted.
pub const FIND_MATCHES_MAX: u32 = 10_000;

/// How the query is matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct FindOptions {
    /// Upper and lower case differ.
    pub match_case: bool,
    /// A match must not start or end inside a word.
    pub whole_words: bool,
    /// The query is a regular expression; the replacement may name its groups (`$1`, `${name}`).
    pub regex: bool,
}

/// A match, in UTF-16 code units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct TextMatch {
    /// Start offset.
    pub start: u32,
    /// Length.
    pub length: u32,
}

/// The matches of a query in a text.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FindResult {
    /// The matches in order, at most [`FIND_MATCHES_MAX`].
    pub matches: Vec<TextMatch>,
    /// There were more.
    pub truncated: bool,
    /// Why nothing was searched: the query is not a valid regular expression.
    pub problem: Option<String>,
}

fn pattern(query: &str, options: FindOptions) -> Result<Option<Regex>, String> {
    if query.is_empty() {
        return Ok(None);
    }
    let body = if options.regex {
        query.to_owned()
    } else {
        regex::escape(query)
    };
    let body = if options.whole_words {
        format!(r"\b(?:{body})\b")
    } else {
        body
    };
    RegexBuilder::new(&body)
        .case_insensitive(!options.match_case)
        .multi_line(true)
        .build()
        .map(Some)
        .map_err(|e| format!("not a valid regular expression: {e}"))
}

/// The byte ranges of the non-empty matches, in order.
fn ranges(re: &Regex, text: &str) -> impl Iterator<Item = std::ops::Range<usize>> {
    re.find_iter(text)
        .map(|m| m.range())
        .filter(|r| !r.is_empty())
}

/// The matches of `query` in `text`.
#[uniffi::export]
pub fn find_in_text(text: String, query: String, options: FindOptions) -> FindResult {
    let re = match pattern(&query, options) {
        Ok(Some(re)) => re,
        Ok(None) => {
            return FindResult {
                matches: Vec::new(),
                truncated: false,
                problem: None,
            };
        }
        Err(problem) => {
            return FindResult {
                matches: Vec::new(),
                truncated: false,
                problem: Some(problem),
            };
        }
    };
    let (mut matches, mut truncated) = (Vec::new(), false);
    // UTF-16 units up to the byte `at`, counted on from the last match.
    let (mut at, mut units) = (0usize, 0u32);
    for r in ranges(&re, &text) {
        if matches.len() as u32 == FIND_MATCHES_MAX {
            truncated = true;
            break;
        }
        units += utf16_len(&text[at..r.start]);
        let length = utf16_len(&text[r.clone()]);
        matches.push(TextMatch {
            start: units,
            length,
        });
        units += length;
        at = r.end;
    }
    FindResult {
        matches,
        truncated,
        problem: None,
    }
}

fn utf16_len(s: &str) -> u32 {
    s.chars().map(|c| c.len_utf16() as u32).sum()
}

/// `text` with the matches of `query` replaced: all of them, or with `only` the one starting at
/// that UTF-16 offset. `None` when nothing was replaced or the query is not valid.
#[uniffi::export]
pub fn replace_in_text(
    text: String,
    query: String,
    replacement: String,
    options: FindOptions,
    only: Option<u32>,
) -> Option<String> {
    let re = pattern(&query, options).ok()??;
    let mut out = String::with_capacity(text.len());
    let (mut at, mut units, mut replaced) = (0usize, 0u32, 0u32);
    for caps in re.captures_iter(&text) {
        let whole = caps.get(0).expect("group 0 is the match");
        if whole.is_empty() {
            continue;
        }
        units += utf16_len(&text[at..whole.start()]);
        out.push_str(&text[at..whole.start()]);
        if only.is_none_or(|o| o == units) {
            if options.regex {
                caps.expand(&replacement, &mut out);
            } else {
                out.push_str(&replacement);
            }
            replaced += 1;
        } else {
            out.push_str(whole.as_str());
        }
        units += utf16_len(whole.as_str());
        at = whole.end();
    }
    out.push_str(&text[at..]);
    (replaced > 0).then_some(out)
}
