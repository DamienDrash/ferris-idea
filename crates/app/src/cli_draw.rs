//! Drawing for `ferris-idea <domain> <verb>` at a terminal (`SPEC-0366` v4 behaviours 22 and 23):
//! rows of styled text in the terminal's own 16 colors, rules instead of boxes, and tables cut to
//! the width. Foreign text enters a [`Row`] only through the common cleaner.

use ferris_idea_core::terminal_text::one_line;
use ferris_idea_terminal::char_width;

/// Styles by what they mean; none carries a meaning alone, a word or sign stands beside it.
pub(crate) const PLAIN: &str = "";
pub(crate) const HEAD: &str = "1";
pub(crate) const FOUND: &str = "1;4";
pub(crate) const ACCENT: &str = "36";
pub(crate) const GOOD: &str = "32";
pub(crate) const BAD: &str = "1;31";
pub(crate) const NOTE: &str = "33";

/// The widest a page gets; tables use the whole terminal.
const PAGE: usize = 120;

/// How the terminal wants its answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) width: usize,
    pub(crate) color: bool,
    /// Sentences line by line for a screen reader or a terminal that cannot draw.
    pub(crate) linear: bool,
}

impl Look {
    /// From the variables `get` and the terminal's `columns`.
    pub(crate) fn new(
        get: impl Fn(&str) -> Option<String>,
        columns: Option<usize>,
        linear: bool,
    ) -> Self {
        let set = |name: &str| get(name).is_some_and(|v| !v.is_empty());
        let on = get("FERRIS_IDEA_LINEAR").is_some_and(|v| !v.is_empty() && v != "0");
        let linear = linear || on || get("TERM").as_deref() == Some("dumb");
        let columns = columns.or_else(|| get("COLUMNS")?.parse().ok());
        Self {
            width: columns.filter(|c| *c > 0).unwrap_or(80).max(40),
            color: !linear && !set("NO_COLOR"),
            linear,
        }
    }

    pub(crate) fn page(&self) -> usize {
        self.width.min(PAGE)
    }
}

/// Foreign text on one line: cleaned, a line break shown as `↵`, a tab as a space.
pub(crate) fn line(text: &str) -> String {
    one_line(text).replace('\t', " ")
}

/// Columns `text` takes in a terminal.
pub(crate) fn width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// `text` cut to `columns`, with `…` when something is missing.
pub(crate) fn fit(text: &str, columns: usize) -> String {
    if width(text) <= columns {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += char_width(c);
        if used > columns {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

/// `text` in pieces of at most `columns`.
pub(crate) fn wrapped(text: &str, columns: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut used = 0;
    for c in text.chars() {
        if used + char_width(c) > columns {
            out.push(String::new());
            used = 0;
        }
        used += char_width(c);
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// One line of the answer.
#[derive(Default)]
pub(crate) struct Row(Vec<(String, &'static str)>);

impl Row {
    pub(crate) fn text(mut self, text: &str, style: &'static str) -> Self {
        self.0.push((line(text), style));
        self
    }

    pub(crate) fn width(&self) -> usize {
        self.0.iter().map(|(t, _)| width(t)).sum()
    }

    /// Spaces up to `column`.
    pub(crate) fn to(self, column: usize) -> Self {
        let gap = column.saturating_sub(self.width());
        self.text(&" ".repeat(gap), PLAIN)
    }

    /// `other` with its end at column `end`, at least two spaces behind this row.
    pub(crate) fn right(self, end: usize, other: Row) -> Self {
        let at = end.saturating_sub(other.width()).max(self.width() + 2);
        let mut row = self.to(at);
        row.0.extend(other.0);
        row
    }

    pub(crate) fn print(self, look: &Look, out: &mut String) {
        let mut plain = String::new();
        for (text, style) in &self.0 {
            if look.color && !style.is_empty() && !text.trim().is_empty() {
                plain.push_str(&format!("\u{1B}[{style}m{text}\u{1B}[0m"));
            } else {
                plain.push_str(text);
            }
        }
        out.push_str(plain.trim_end());
        out.push('\n');
    }
}

/// The head of an answer: what it is, of what, and the count at the right, over a rule.
pub(crate) fn head(what: &str, of: &str, count: Row, look: &Look, out: &mut String) {
    let of = line(of);
    let title = |room| {
        let row = Row::default().text(what, PLAIN).text(" › ", PLAIN);
        row.text(&fit(&of, room), HEAD)
    };
    let room = look.page().saturating_sub(width(what) + 3);
    let beside = room.saturating_sub(count.width() + 2);
    if beside < width(&of).min(12) {
        title(room).print(look, out);
        count.print(look, out);
    } else {
        title(beside).right(look.page(), count).print(look, out);
    }
    Row::default()
        .text(&"━".repeat(look.page()), ACCENT)
        .print(look, out);
}

/// `1 row`, `3 rows`.
pub(crate) fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0366 v4 AK-20: what the environment says about color, width and the linear mode.
    #[test]
    fn the_environment_decides_the_look() {
        let look = |env: &[(&str, &str)], columns, linear| {
            let get = |name: &str| {
                let found = env.iter().find(|(k, _)| *k == name);
                found.map(|(_, v)| (*v).to_owned())
            };
            let l = Look::new(get, columns, linear);
            (l.width, l.color, l.linear)
        };
        assert_eq!(
            look(&[("TERM", "xterm")], Some(120), false),
            (120, true, false)
        );
        assert_eq!(look(&[], None, false), (80, true, false));
        assert_eq!(look(&[("COLUMNS", "100")], None, false), (100, true, false));
        assert_eq!(
            look(&[("NO_COLOR", "1")], Some(80), false),
            (80, false, false)
        );
        assert_eq!(
            look(&[("NO_COLOR", "")], Some(80), false),
            (80, true, false)
        );
        assert_eq!(
            look(&[("TERM", "dumb")], Some(80), false),
            (80, false, true)
        );
        assert_eq!(
            look(&[("FERRIS_IDEA_LINEAR", "1")], Some(80), false),
            (80, false, true)
        );
        assert_eq!(
            look(&[("FERRIS_IDEA_LINEAR", "0")], Some(80), false),
            (80, true, false)
        );
        assert_eq!(look(&[], Some(80), true), (80, false, true));
    }

    #[test]
    fn wide_characters_count_twice() {
        assert_eq!(width("a日"), 3);
        assert_eq!(fit("日本語", 5), "日本…");
        assert_eq!(fit("日本語", 4), "日…");
        assert_eq!(fit("abc", 3), "abc");
        assert_eq!(wrapped("a日本b", 3), ["a日", "本b"]);
        assert_eq!(wrapped("", 3), [""]);
    }
}
