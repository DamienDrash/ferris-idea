//! Colours of SQL without a grammar: what the dialect's lexis decides (`sql_colours.rs` of the desktop) and
//! the keywords. The desktop's SQL grammar is 47 MB of C and stays out of a page.

use std::ops::Range;

use crate::Dialect;
use crate::script::{Statement, split_statements};
use crate::sql_colours::dialect_colours;

include!(concat!(env!("OUT_DIR"), "/words.rs"));
include!(concat!(env!("OUT_DIR"), "/statements.rs"));

/// Words of table definitions, which the desktop takes from its grammar.
const DEFINING: &[&str] = &[
    "check",
    "create",
    "default",
    "foreign",
    "if",
    "index",
    "integer",
    "key",
    "primary",
    "real",
    "references",
    "table",
    "text",
    "unique",
    "view",
];

/// Char ranges with their capture names, in text order.
pub fn colours(text: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    for run in dialect_colours(text, Dialect::Sqlite) {
        words(&chars, at, run.range.start, &mut out);
        out.push((
            run.range.start,
            run.range.end,
            run.kind.unwrap_or("variable").to_owned(),
        ));
        at = run.range.end;
    }
    words(&chars, at, chars.len(), &mut out);
    out
}

fn words(chars: &[char], from: usize, to: usize, out: &mut Vec<(usize, usize, String)>) {
    let mut at = from;
    while at < to {
        let end = (at..to)
            .find(|i| !(chars[*i].is_alphanumeric() || chars[*i] == '_'))
            .unwrap_or(to);
        let word: String = chars[at..end].iter().collect::<String>().to_lowercase();
        if KEYWORDS.contains(&word.as_str()) || DEFINING.contains(&word.as_str()) {
            out.push((at, end, "keyword".to_owned()));
        }
        at = end.max(at + 1);
    }
}
