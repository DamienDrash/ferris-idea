//! Find and replace in the open file (`SPEC-0382` behaviour 12).

use ferris_idea_mobile::{FindOptions, TextMatch, find_in_text, replace_in_text};

fn starts(text: &str, query: &str, options: FindOptions) -> Vec<u32> {
    let found = find_in_text(text.into(), query.into(), options);
    assert_eq!(found.problem, None);
    found.matches.iter().map(|m| m.start).collect()
}

const CASE: FindOptions = FindOptions {
    match_case: true,
    whole_words: false,
    regex: false,
};
const WORDS: FindOptions = FindOptions {
    match_case: false,
    whole_words: true,
    regex: false,
};
const REGEX: FindOptions = FindOptions {
    match_case: true,
    whole_words: false,
    regex: true,
};

#[test]
fn match_case_whole_words_and_regex() {
    let text = "Count count counter recount";
    assert_eq!(
        starts(text, "count", FindOptions::default()),
        [0, 6, 12, 22]
    );
    assert_eq!(starts(text, "count", CASE), [6, 12, 22]);
    assert_eq!(starts(text, "count", WORDS), [0, 6]);
    assert_eq!(starts(text, r"c\w+r", REGEX), [12]);
    // A query is literal text unless it is a regular expression.
    assert_eq!(starts("a.b axb", "a.b", FindOptions::default()), [0]);
}

#[test]
fn offsets_are_utf16_units() {
    let found = find_in_text("😀 x é x".into(), "x".into(), CASE);
    assert_eq!(
        found.matches,
        [
            TextMatch {
                start: 3,
                length: 1
            },
            TextMatch {
                start: 7,
                length: 1
            }
        ]
    );
}

#[test]
fn a_bad_regex_is_a_problem_not_a_failure() {
    let found = find_in_text("abc".into(), "(".into(), REGEX);
    assert!(found.matches.is_empty());
    assert!(found.problem.unwrap().contains("regular expression"));
    assert_eq!(
        replace_in_text("abc".into(), "(".into(), "x".into(), REGEX, None),
        None
    );
}

#[test]
fn empty_matches_are_skipped() {
    assert_eq!(starts("abc", "x*", REGEX), Vec::<u32>::new());
    assert!(
        find_in_text("abc".into(), "".into(), CASE)
            .matches
            .is_empty()
    );
}

#[test]
fn replace_all_one_or_with_groups() {
    let text = "let a = 1; let b = 2;";
    assert_eq!(
        replace_in_text(
            text.into(),
            "let".into(),
            "var".into(),
            FindOptions::default(),
            None
        )
        .as_deref(),
        Some("var a = 1; var b = 2;")
    );
    // Only the match at offset 11.
    assert_eq!(
        replace_in_text(text.into(), "let".into(), "const".into(), CASE, Some(11)).as_deref(),
        Some("let a = 1; const b = 2;")
    );
    assert_eq!(
        replace_in_text(
            text.into(),
            r"(\w) = (\d)".into(),
            "$2 = $1".into(),
            REGEX,
            None
        )
        .as_deref(),
        Some("let 1 = a; let 2 = b;")
    );
    // Without regex, `$1` is literal text.
    assert_eq!(
        replace_in_text("a".into(), "a".into(), "$1".into(), CASE, None).as_deref(),
        Some("$1")
    );
    assert_eq!(
        replace_in_text(text.into(), "zzz".into(), "y".into(), CASE, None),
        None
    );
    assert_eq!(
        replace_in_text(text.into(), "let".into(), "y".into(), CASE, Some(3)),
        None
    );
}
