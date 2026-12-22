//! The marks of a file's problems (`SPEC-0382` behaviour 14).

use ferris_idea_mobile::{Problem, ProblemSeverity, problem_marks};

fn problem(severity: ProblemSeverity, line: u32, column: u32) -> Problem {
    Problem {
        severity,
        message: "m".into(),
        line,
        column,
        source: "Ferris IDEA".into(),
    }
}

/// The marked text of one error, `None` without a mark.
fn marked(text: &str, line: u32, column: u32) -> Option<String> {
    let marks = problem_marks(
        text.into(),
        vec![problem(ProblemSeverity::Error, line, column)],
    );
    let range = marks.first()?.range;
    let units: Vec<u16> = text.encode_utf16().collect();
    let (from, length) = (range.start as usize, range.length as usize);
    Some(String::from_utf16(&units[from..from + length]).expect("whole characters"))
}

#[test]
fn the_word_at_the_place_is_marked() {
    let text = "import os\nprint(undefined_name)\n";
    assert_eq!(marked(text, 1, 8).as_deref(), Some("os"));
    assert_eq!(marked(text, 2, 7).as_deref(), Some("undefined_name"));
}

#[test]
fn a_sign_is_marked_alone() {
    assert_eq!(marked("f(x))\n", 1, 5).as_deref(), Some(")"));
}

#[test]
fn columns_are_characters_and_offsets_utf16_units() {
    // The crab is one character and two units.
    assert_eq!(marked("🦀\r\n🦀 größe = 1", 2, 3).as_deref(), Some("größe"));
    assert_eq!(marked("🦀", 1, 1).as_deref(), Some("🦀"));
}

#[test]
fn a_place_the_text_no_longer_has_gets_no_mark() {
    for (line, column) in [(0, 1), (3, 1), (1, 4), (u32::MAX, u32::MAX)] {
        assert_eq!(marked("abc\r\nd", line, column), None, "{line}:{column}");
    }
    assert_eq!(marked("", 1, 1), None);
}

#[test]
fn weak_problems_get_no_mark() {
    let marks = problem_marks(
        "a b".into(),
        vec![
            problem(ProblemSeverity::Weak, 1, 1),
            problem(ProblemSeverity::Warning, 1, 3),
        ],
    );
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].severity, ProblemSeverity::Warning);
    assert_eq!((marks[0].line, marks[0].range.start), (1, 2));
}
