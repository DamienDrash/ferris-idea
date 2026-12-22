//! Highlighting of the open file in the mobile core (`SPEC-0382` behaviours 11 and 15).

use ferris_idea_mobile::{HIGHLIGHT_MAX_BYTES, HighlightKind, HighlightRun, Highlighter};

/// The text of each run with its role.
fn shown(text: &str, runs: &[HighlightRun]) -> Vec<(String, HighlightKind)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    runs.iter()
        .map(|r| {
            let part = &units[r.start as usize..(r.start + r.length) as usize];
            (String::from_utf16(part).unwrap(), r.kind)
        })
        .collect()
}

fn all(h: &Highlighter, text: &str) -> Vec<(String, HighlightKind)> {
    shown(text, &h.runs(0, text.encode_utf16().count() as u32))
}

#[test]
fn python_has_the_desktop_roles() {
    let h = Highlighter::new("src/app.py".into());
    let text = "@cache\ndef area(r):\n    return \"pi\\n\" * 3.14  # rough\n";
    assert!(h.update(text.into()));
    let runs = all(&h, text);
    for want in [
        ("def", HighlightKind::Keyword),
        ("area", HighlightKind::Function),
        ("\\n", HighlightKind::Escape),
        ("3.14", HighlightKind::Number),
        ("# rough", HighlightKind::Comment),
        ("return", HighlightKind::Keyword),
    ] {
        assert!(
            runs.iter().any(|(t, k)| t == want.0 && *k == want.1),
            "{want:?} not in {runs:?}"
        );
    }
    assert!(
        runs.iter()
            .any(|(t, k)| t.starts_with('"') && *k == HighlightKind::String)
    );
    // A decorator through the Python key `PY.DECORATOR`, which falls back to `DEFAULT_METADATA`.
    assert!(
        runs.iter()
            .any(|(t, k)| t.contains("cache") && *k == HighlightKind::Metadata),
        "{runs:?}"
    );
}

#[test]
fn each_language_of_the_acceptance_criterion_has_keywords() {
    for (path, text, keyword) in [
        ("main.rs", "fn main() { let x = 1; }", "fn"),
        ("A.java", "class A { int f() { return 1; } }", "class"),
        ("a.js", "const a = () => 1;", "const"),
        ("a.ts", "interface P { x: number }", "interface"),
        ("v.tsx", "const v = <div/>;", "const"),
    ] {
        let h = Highlighter::new(path.into());
        assert!(h.update(text.into()), "{path}");
        let runs = all(&h, text);
        assert!(
            runs.contains(&(keyword.into(), HighlightKind::Keyword)),
            "{path}: {runs:?}"
        );
    }
}

#[test]
fn offsets_count_utf16_units() {
    let h = Highlighter::new("a.py".into());
    let text = "s = \"😀é\"\nx = 42\n";
    assert!(h.update(text.into()));
    let runs = all(&h, text);
    assert!(
        runs.contains(&("42".into(), HighlightKind::Number)),
        "{runs:?}"
    );
    assert!(
        runs.contains(&("\"😀é\"".into(), HighlightKind::String)),
        "{runs:?}"
    );
    // A range on the second line only gives its runs.
    let second = text
        .encode_utf16()
        .position(|u| u == u16::from(b'x'))
        .unwrap() as u32;
    let end = text.encode_utf16().count() as u32;
    assert_eq!(
        shown(text, &h.runs(second, end)),
        vec![("42".into(), HighlightKind::Number)]
    );
}

#[test]
fn an_edit_is_highlighted_like_a_fresh_parse() {
    let h = Highlighter::new("a.rs".into());
    assert!(h.update("let a = 1;".into()));
    let edited = "let a = \"x\"; // done";
    assert!(h.update(edited.into()));
    let fresh = Highlighter::new("a.rs".into());
    assert!(fresh.update(edited.into()));
    assert_eq!(all(&h, edited), all(&fresh, edited));
    assert!(all(&h, edited).contains(&("// done".into(), HighlightKind::Comment)));
}

#[test]
fn unknown_and_large_files_stay_plain() {
    let plain = Highlighter::new("notes.unknownext".into());
    assert!(!plain.update("fn main() {}".into()));
    assert!(plain.runs(0, 12).is_empty());

    let h = Highlighter::new("big.py".into());
    assert!(h.update("x = 1".into()));
    let big = "x = 1\n".repeat(HIGHLIGHT_MAX_BYTES as usize / 6 + 1);
    assert!(!h.update(big));
    assert!(h.runs(0, 5).is_empty());
}
