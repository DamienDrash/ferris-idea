//! The parts of an inline suggestion that ⌥→ and ⌘→ take (`SPEC-0162` v3 behaviour 3).

/// Whether `c` belongs to a word: letters, digits and `_`.
fn wordy(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The characters of `suggestion` its next word takes: the white space at its start, then a run
/// of letters, digits and `_`, or else a run of other characters that are no white space; at a
/// line break, the line break and the next line's indentation.
pub fn next_word(suggestion: &str) -> usize {
    let chars: Vec<char> = suggestion.chars().collect();
    let mut i = 0;
    // White space up to a line break, which ends the part with the next line's indentation.
    while i < chars.len() && chars[i].is_whitespace() && chars[i] != '\n' {
        i += 1;
    }
    if i < chars.len() && chars[i] == '\n' {
        i += 1;
        while i < chars.len() && chars[i].is_whitespace() && chars[i] != '\n' {
            i += 1;
        }
        return i;
    }
    if i < chars.len() {
        let word = wordy(chars[i]);
        while i < chars.len() && !chars[i].is_whitespace() && wordy(chars[i]) == word {
            i += 1;
        }
    }
    i
}

/// The characters of `suggestion` its next line takes: the rest of its first line without the
/// line break; when it starts with a line break, that line break and the next line.
pub fn next_line(suggestion: &str) -> usize {
    let (skip, rest) = match suggestion.strip_prefix('\n') {
        Some(rest) => (1, rest),
        None => (0, suggestion),
    };
    skip + rest.split('\n').next().unwrap_or_default().chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(s: &str, part: fn(&str) -> usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = s;
        while !rest.is_empty() {
            let n = part(rest);
            assert!(n > 0, "a part of {rest:?} takes something");
            let at = rest.char_indices().nth(n).map_or(rest.len(), |(b, _)| b);
            out.push(rest[..at].to_owned());
            rest = &rest[at..];
        }
        out
    }

    /// SPEC-0162 v3 AK-6.
    #[test]
    fn words_and_lines_of_a_suggestion() {
        assert_eq!(split(" a + b_2);", next_word), [" a", " +", " b_2", ");"]);
        assert_eq!(
            split("sum(xs) / len(xs)\n    return ø", next_word),
            [
                "sum", "(", "xs", ")", " /", " len", "(", "xs", ")", "\n    ", "return", " ø"
            ]
        );
        assert_eq!(split("  \n  x", next_word), ["  \n  ", "x"]);
        assert_eq!(next_word(""), 0);
        assert_eq!(
            split("a + b\n    c\n", next_line),
            ["a + b", "\n    c", "\n"]
        );
        assert_eq!(next_line("only"), 4);
        assert_eq!(next_line("\n"), 1);
    }
}
