//! Why an own language is not read or not used, in the bundled language (`SPEC-0369` behaviours
//! 25, 30, 32 and 33). The crates hand over kinds; agents and logs read their English words.

use ferris_idea_core::own_languages::{MAX_LANGUAGES, Problem};
use ferris_idea_i18n::own::{HeadProblem, MAX_MESSAGES, MAX_NAME, Refused};
use ferris_idea_i18n::{Protected, protected};

/// What keeps the program from the file or the folder.
pub fn stored(problem: &Problem) -> Protected {
    match problem {
        Problem::Link => protected!("own-lang-store-link"),
        Problem::Rights => protected!("own-lang-store-rights"),
        Problem::TooLarge => protected!("own-lang-store-too-large"),
        Problem::Changed => protected!("own-lang-store-changed"),
        Problem::TooMany => protected!("own-lang-store-too-many", max = MAX_LANGUAGES),
        Problem::Missing => protected!("own-lang-store-missing"),
        Problem::Io(why) => protected!("own-lang-store-io", why = why),
    }
}

/// Why the whole file is refused.
pub fn refused(why: &Refused) -> Protected {
    match why {
        Refused::TooLarge => protected!("own-lang-store-too-large"),
        Refused::NotUtf8 { line } => protected!("own-lang-file-utf8", line = *line),
        Refused::Character { line, c } => {
            protected!("own-lang-file-character", line = *line, code = code(*c))
        }
        Refused::TooDeep { line } => protected!("own-lang-file-deep", line = *line),
        Refused::Syntax { line } => protected!("own-lang-file-syntax", line = *line),
        Refused::TooManyMessages => protected!("own-lang-file-many", max = MAX_MESSAGES),
        Refused::Twice { line, id } => {
            protected!("own-lang-file-twice", line = *line, id = id)
        }
        Refused::Head(problem) => head(problem),
        Refused::TooSlow => protected!("own-lang-file-slow"),
    }
}

/// What is wrong with the lines the file begins with.
fn head(problem: &HeadProblem) -> Protected {
    match problem {
        HeadProblem::NoHead => protected!("own-lang-head-none"),
        HeadProblem::Missing(key) => protected!("own-lang-head-missing", key = *key),
        HeadProblem::Twice(key) => protected!("own-lang-head-twice", key = *key),
        HeadProblem::Format(value) => protected!("own-lang-head-format", value = visible(value)),
        HeadProblem::Tag(value) => protected!("own-lang-head-tag", value = visible(value)),
        HeadProblem::Name => protected!("own-lang-head-name", max = MAX_NAME),
    }
}

/// A character nobody sees, by its number.
fn code(c: char) -> String {
    format!("U+{:04X}", c as u32)
}

/// Words of the file without line breaks, so they stay in the sentence they are quoted in.
fn visible(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every reason is a sentence of its own; none shows its id or an empty place.
    #[test]
    fn every_reason_has_its_own_words() {
        let line = 7;
        let all = [
            stored(&Problem::Link),
            stored(&Problem::Rights),
            stored(&Problem::TooLarge),
            stored(&Problem::Changed),
            stored(&Problem::TooMany),
            stored(&Problem::Missing),
            stored(&Problem::Io("disk full".into())),
            refused(&Refused::NotUtf8 { line }),
            refused(&Refused::Character {
                line,
                c: '\u{202e}',
            }),
            refused(&Refused::TooDeep { line }),
            refused(&Refused::Syntax { line }),
            refused(&Refused::TooManyMessages),
            refused(&Refused::Twice {
                line,
                id: "welcome-open".into(),
            }),
            refused(&Refused::TooSlow),
            refused(&Refused::Head(HeadProblem::NoHead)),
            refused(&Refused::Head(HeadProblem::Missing("tag"))),
            refused(&Refused::Head(HeadProblem::Twice("tag"))),
            refused(&Refused::Head(HeadProblem::Format("9".into()))),
            refused(&Refused::Head(HeadProblem::Tag("x\ny".into()))),
            refused(&Refused::Head(HeadProblem::Name)),
        ]
        .map(|p| p.to_string());
        let different: std::collections::BTreeSet<_> = all.iter().collect();
        assert_eq!(different.len(), all.len());
        for text in &all {
            assert!(!text.contains("own-lang") && !text.contains("{$"), "{text}");
            assert!(!text.contains('\n'), "{text}");
        }
        assert!(all[8].contains("line 7") && all[8].contains("U+202E"));
        assert!(all[18].contains("“x y”"));
    }
}
