//! Foreign text on its way to a terminal (`SPEC-0366` v3 behaviour 20). What agents, files,
//! programs, Git and databases say may hold bytes a terminal obeys: a file name that sets the
//! title, a commit message that hides a line. [`clean`] leaves only text to be read, and a mark
//! where something went. The commands on the command line and the terminal companion print through
//! it; the system check of the window shares [`is_hidden`].
//!
//! A program of commands defines `println!`, `eprintln!` and `eprint!` in its crate root as
//! [`clean_println`](crate::clean_println) and its siblings, so that no message of any file is
//! left out; `clippy::print_stdout` and `clippy::print_stderr` refuse the standard ones. Text with
//! lines of its own goes through [`print_text`], JSON through [`print_json`].

use std::io::{IsTerminal, Write};

/// Stands for a removed run, so that a name that hides something never looks like a clean one.
pub const MARK: char = '\u{FFFD}';

/// The longest line that is printed whole, in characters; a longer one keeps [`LINE_KEPT`] and
/// says how many more it has, so that the result is a line that would be printed whole.
pub const LINE_MAX: usize = 4000;
const LINE_KEPT: usize = LINE_MAX - 50;

/// Characters that draw nothing or change how the text around them is drawn: control
/// characters, zero-width and other invisible characters, bidirectional controls, variation
/// selectors, tag characters, the byte-order mark.
pub fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}' | '\u{1160}'
            | '\u{17B4}' | '\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}')
}

/// `text` as a terminal may show it: no escape sequence, no control character but tab and line
/// break, nothing invisible, no line over [`LINE_MAX`]. Text without any of these is unchanged.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        // A carriage return would write over the text before it: it starts a line instead.
        for (n, part) in line.trim_end_matches('\r').split('\r').enumerate() {
            if n > 0 {
                out.push('\n');
            }
            clean_line(part, &mut out);
        }
    }
    out
}

/// [`clean`] on one line: a line break inside a name or a message is shown as `↵`, so that what
/// follows it does not stand there as a line of ours.
pub fn one_line(text: &str) -> String {
    clean(text).replace('\n', "↵")
}

/// The message `text` for a stream: [`one_line`] when it is a terminal, else as it is.
pub fn message(text: String, terminal: bool) -> String {
    if terminal { one_line(&text) } else { text }
}

/// The JSON `text` for a terminal (`SPEC-0366` v7 behaviour 21): the same value, with every
/// character that draws nothing written as `\uXXXX`. JSON holds them only inside strings, where
/// that is allowed; the line breaks between its values stay.
pub fn json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c != '\n' && is_hidden(c) {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Prints the JSON `text` as a line on standard output, at a terminal as [`json`].
pub fn print_json(text: &str) {
    if std::io::stdout().is_terminal() {
        println!("{}", json(text));
    } else {
        println!("{text}");
    }
}

/// Prints `text`, whose line breaks are its own (a help text, an outline), at a terminal [`clean`].
pub fn print_text(text: &str) {
    if std::io::stdout().is_terminal() {
        print!("{}", clean(text));
    } else {
        print!("{text}");
    }
}

/// [`print_text`] on standard error.
pub fn eprint_text(text: &str) {
    if std::io::stderr().is_terminal() {
        eprint!("{}", clean(text));
    } else {
        eprint!("{text}");
    }
}

/// `println!` whose text is one [`message`](crate::terminal_text::message).
#[macro_export]
macro_rules! clean_println {
    ($($text:tt)*) => {
        ::std::println!("{}", $crate::terminal_text::message(
            ::std::format!($($text)*),
            ::std::io::IsTerminal::is_terminal(&::std::io::stdout()),
        ))
    };
}

/// `eprintln!` whose text is one [`message`](crate::terminal_text::message).
#[macro_export]
macro_rules! clean_eprintln {
    ($($text:tt)*) => {
        ::std::eprintln!("{}", $crate::terminal_text::message(
            ::std::format!($($text)*),
            ::std::io::IsTerminal::is_terminal(&::std::io::stderr()),
        ))
    };
}

/// `eprint!` whose text is one [`message`](crate::terminal_text::message).
#[macro_export]
macro_rules! clean_eprint {
    ($($text:tt)*) => {
        ::std::eprint!("{}", $crate::terminal_text::message(
            ::std::format!($($text)*),
            ::std::io::IsTerminal::is_terminal(&::std::io::stderr()),
        ))
    };
}

/// A stream at a terminal: what one `write!` or `writeln!` gives it is one message, as
/// [`one_line`].
pub struct Cleaned<W>(pub W);

impl<W: Write> Write for Cleaned<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .write_all(clean(&String::from_utf8_lossy(bytes)).as_bytes())?;
        Ok(bytes.len())
    }

    fn write_fmt(&mut self, text: std::fmt::Arguments<'_>) -> std::io::Result<()> {
        let text = text.to_string();
        let (text, end) = match text.strip_suffix('\n') {
            Some(line) => (line, "\n"),
            None => (text.as_str(), ""),
        };
        write!(self.0, "{}{end}", one_line(text))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// Appends one line, without its break.
fn clean_line(line: &str, out: &mut String) {
    let mut chars = 0;
    // Where a line that turns out too long is cut: in `out` and in `line`.
    let mut cut = (0, 0);
    let mut marked = false;
    let mut at = 0;
    while let Some(c) = line[at..].chars().next() {
        let (len, shown) = match c {
            '\t' => (1, Some(c)),
            // Joiners and variation selectors: part of emoji and of several scripts.
            '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' => (c.len_utf8(), None),
            _ if c.is_control() => {
                let (len, everyday) = sequence(&line[at..]);
                (len, (!everyday).then_some(MARK))
            }
            _ if is_hidden(c) => (c.len_utf8(), Some(MARK)),
            _ => (c.len_utf8(), Some(c)),
        };
        at += len;
        let Some(shown) = shown else { continue };
        if shown == MARK && marked {
            continue;
        }
        marked = shown == MARK;
        if chars == LINE_KEPT {
            cut = (out.len(), at - len);
        }
        if chars == LINE_MAX {
            out.truncate(cut.0);
            let more = line[cut.1..].chars().count();
            out.push_str(&format!("… ({more} more characters)"));
            return;
        }
        out.push(shown);
        chars += 1;
    }
}

/// The length of the control character or sequence `text` starts with, and whether it is one of
/// the everyday ones that leave no mark: color and style, erase in line, the ASCII character set.
fn sequence(text: &str) -> (usize, bool) {
    let mut chars = text.chars();
    let first = chars.next().map_or(0, char::len_utf8);
    let (kind, body) = match (text.chars().next(), chars.next()) {
        (Some('\u{1B}'), Some(c @ ' '..='~')) => (c, first + 1),
        (Some('\u{9B}'), _) => ('[', first),
        (Some('\u{90}' | '\u{98}' | '\u{9D}'..='\u{9F}'), _) => (']', first),
        _ => return (first, false),
    };
    let rest = &text[body..];
    match kind {
        '[' => {
            let end = rest.find(|c| !matches!(c, ' '..='?')).unwrap_or(rest.len());
            match rest[end..].chars().next() {
                Some(last @ '@'..='~') => {
                    let plain = rest[..end]
                        .chars()
                        .all(|c| matches!(c, '0'..='9' | ';' | ':'));
                    (body + end + 1, plain && matches!(last, 'm' | 'K'))
                }
                // Not a sequence: what follows is text.
                _ => (body, false),
            }
        }
        // A string runs to its end in this line; without one only the introducer goes. The
        // search stops at the next control character, so a line is read once.
        ']' | 'P' | 'X' | '^' | '_' => match rest.find(char::is_control) {
            Some(end) if rest[end..].starts_with(['\u{7}', '\u{9C}']) => {
                let last = if rest[end..].starts_with('\u{7}') {
                    1
                } else {
                    2
                };
                (body + end + last, false)
            }
            Some(end) if rest[end..].starts_with("\u{1B}\\") => (body + end + 2, false),
            _ => (body, false),
        },
        ' '..='/' => {
            let end = rest.find(|c| !matches!(c, ' '..='/')).unwrap_or(rest.len());
            match rest[end..].chars().next() {
                Some(last @ '0'..='~') => (body + end + 1, kind == '(' && end == 0 && last == 'B'),
                _ => (body, false),
            }
        }
        _ => (body, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0366 v3 AK-16: nothing that commands a terminal is left, and one mark says so.
    #[test]
    fn sequences_leave_one_mark_and_no_command() {
        for (raw, shown) in [
            // Strings with an end, 7-bit and C1: title, clipboard, link.
            ("a\u{1B}]0;title\u{7}b", "a\u{FFFD}b"),
            ("a\u{1B}]52;c;eA==\u{1B}\\b", "a\u{FFFD}b"),
            ("a\u{9D}0;title\u{9C}b", "a\u{FFFD}b"),
            ("a\u{1B}P1$q\u{1B}\\\u{1B}_x\u{1B}\\b", "a\u{FFFD}b"),
            // Without an end only the introducer goes: the text behind it stays readable.
            ("a\u{1B}]0;rm -rf /", "a\u{FFFD}0;rm -rf /"),
            ("a\u{1B}]0;x\u{1B}[2Jb", "a\u{FFFD}0;x\u{FFFD}b"),
            // Cursor, screen, modes, reset, lone and cut introducers.
            ("a\u{1B}[2J\u{1B}[1;1Hb", "a\u{FFFD}b"),
            ("a\u{9B}?1049hb", "a\u{FFFD}b"),
            ("a\u{1B}cb\u{1B}", "a\u{FFFD}b\u{FFFD}"),
            ("a\u{1B}[12", "a\u{FFFD}12"),
            ("a\u{1B}[1é", "a\u{FFFD}1é"),
            ("a\u{1B}(0lqk", "a\u{FFFD}lqk"),
            ("a\u{8}\u{8}\u{7F}\u{0}b", "a\u{FFFD}b"),
            // Everyday ones leave none.
            ("\u{1B}[1;31mred\u{1B}(B\u{1B}[0m\u{1B}[K ok", "red ok"),
            ("\u{1B}[38:2::1:2:3mx\u{9B}m", "x"),
        ] {
            assert_eq!(clean(raw), shown, "{raw:?}");
            assert_eq!(clean(shown), shown, "{raw:?}");
        }
    }

    #[test]
    fn invisible_and_turning_characters_leave_a_mark() {
        assert_eq!(
            clean("a\u{202E}txt.exe\u{202C}"),
            "a\u{FFFD}txt.exe\u{FFFD}"
        );
        for c in
            "\u{AD}\u{61C}\u{180E}\u{200B}\u{200F}\u{2028}\u{2060}\u{3164}\u{FEFF}\u{E0041}".chars()
        {
            assert_eq!(clean(&format!("a{c}{c}b")), "a\u{FFFD}b", "{c:?}");
        }
        // Every hidden character is taken out, wherever it stands.
        let all: String = ('\0'..=char::MAX).filter(|c| is_hidden(*c)).collect();
        let left = clean(&all);
        assert!(
            left.chars()
                .all(|c| c == '\t' || c == '\n' || !is_hidden(c)),
            "{left:?}"
        );
    }

    #[test]
    fn readable_text_stays_and_carriage_returns_break_the_line() {
        for same in [
            "",
            "a\tb\n\n  c\n",
            "größer 日本語 עברית 🚀 ┌─┐ …",
            "\u{FFFD}",
        ] {
            assert_eq!(clean(same), same);
        }
        assert_eq!(clean("👩\u{200D}💻 ♻\u{FE0F}"), "👩💻 ♻");
        assert_eq!(clean("a\r\nb\r\r\nc"), "a\nb\nc");
        assert_eq!(clean("rm -rf /\rls"), "rm -rf /\nls");
    }

    #[test]
    fn a_long_line_is_cut_and_says_so() {
        let fits = "x".repeat(LINE_MAX);
        assert_eq!(clean(&fits), fits);
        let long = format!("{}\nnext", "ü".repeat(5000));
        let shown = clean(&long);
        assert_eq!(
            shown,
            format!("{}… (1050 more characters)\nnext", "ü".repeat(LINE_KEPT))
        );
        assert_eq!(clean(&shown), shown);
    }

    /// SPEC-0366 v7 AK-17: JSON keeps its value and holds nothing that draws nothing.
    #[test]
    fn json_stays_the_same_value() {
        let value = serde_json::json!({
            "\u{202e}key": "a\u{7f}\u{9b}8m\u{200d}\u{fe0f}\u{e0041}\n\t\u{1b}[31m ü 漢 🦀",
        });
        let raw = serde_json::to_string_pretty(&value).unwrap();
        let shown = json(&raw);
        assert!(
            !shown.chars().any(|c| c != '\n' && is_hidden(c)),
            "{shown:?}"
        );
        assert!(shown.contains("\\udb40\\udc41"), "{shown}");
        assert!(shown.contains("ü 漢 🦀"), "{shown}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&shown).unwrap(),
            value
        );
        let plain = "{\n  \"a\": \"ü\"\n}";
        assert_eq!(json(plain), plain);
    }

    /// SPEC-0366 v7 AK-17: a message is one line at a terminal and as it is elsewhere.
    #[test]
    fn a_message_is_one_clean_line() {
        let raw = "a\u{1b}]0;title\nb\rc\u{202e}\td";
        let shown = "a\u{fffd}0;title↵b↵c\u{fffd}\td";
        assert_eq!(message(raw.into(), true), shown);
        assert_eq!(message(raw.into(), false), raw);
        let mut out = Vec::new();
        let stream: &mut dyn Write = &mut Cleaned(&mut out);
        writeln!(stream, "Saved: {raw}").unwrap();
        write!(stream, "{raw}? ").unwrap();
        let out = String::from_utf8(out).unwrap();
        assert_eq!(out, format!("Saved: {shown}\n{shown}? "));
    }

    /// Every introducer is looked at once: a line made of them does not take quadratic time.
    #[test]
    fn a_million_introducers_are_read_once() {
        for raw in ["\u{1B}]", "\u{1B}[", "\u{9D}", "\u{1B}(", "\u{1B}[1;"] {
            let start = std::time::Instant::now();
            let shown = clean(&raw.repeat(1_000_000));
            assert!(shown.chars().count() <= LINE_MAX, "{raw:?}");
            assert!(start.elapsed().as_secs() < 20, "{raw:?}");
        }
    }
}
