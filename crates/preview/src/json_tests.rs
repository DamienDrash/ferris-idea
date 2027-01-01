use super::*;
use crate::json_table::{JSON_MAX_COLUMNS, JsonTable};

fn doc(text: &str) -> JsonDoc {
    JsonDoc::read(text, false).unwrap()
}

fn fault(text: &str) -> (u32, JsonFault) {
    let e = JsonDoc::read(text, false).unwrap_err();
    (e.line, e.fault)
}

fn keys(doc: &JsonDoc, id: JsonId) -> Vec<String> {
    doc.entries(id)
        .map(|e| doc.key(e).unwrap().into_owned())
        .collect()
}

// SPEC-0394/AK-2
#[test]
fn keys_keep_their_order_and_numbers_their_digits() {
    let d = doc(r#"{"b":1,"a":12345678901234567890,"b":2.50}"#);
    assert!(d.strict());
    assert_eq!(keys(&d, JsonDoc::ROOT), ["b", "a", "b"]);
    let entries: Vec<_> = d.entries(JsonDoc::ROOT).collect();
    let texts: Vec<_> = entries.iter().map(|e| d.row_text(*e).0).collect();
    assert_eq!(texts, ["1", "12345678901234567890", "2.50"]);
    let again: Vec<_> = entries.iter().map(|e| d.key_again(*e)).collect();
    assert_eq!(again, [false, false, true]);
    assert_eq!(d.entry(JsonDoc::ROOT, "b"), Some(entries[2]));
}

#[test]
fn a_key_is_the_same_however_it_is_written() {
    let d = doc(r#"{"a":1,"\u0061":2}"#);
    assert!(d.key_again(2));
}

// SPEC-0394/AK-2
#[test]
fn comments_and_a_last_comma_are_read_and_said() {
    let d = doc("// a\n{\"a\": [1, 2,], /* b */ \"c\": {},}\n// end");
    assert!(!d.strict());
    assert_eq!(keys(&d, JsonDoc::ROOT), ["a", "c"]);
    assert_eq!(d.len(1), 2);
    assert_eq!(d.line(1), 2);
    assert!(!doc("[1,]").strict());
    assert!(doc("[[],{}]").strict());
    assert!(!doc("\"a\tb\"").strict());
}

#[test]
fn a_value_per_line_is_one_array() {
    let d = JsonDoc::read("{\"a\":1}\n\n{\"a\":2}\n3\n", true).unwrap();
    assert_eq!((d.kind(0), d.len(0)), (JsonKind::Array, 3));
    let lines: Vec<_> = d.entries(0).map(|e| d.line(e)).collect();
    assert_eq!(lines, [1, 3, 4]);
    assert_eq!(JsonDoc::read("", true).unwrap().len(0), 0);
    let e = JsonDoc::read("{\"a\":1}\n{\"a\":}\n", true).unwrap_err();
    assert_eq!((e.line, e.fault), (2, JsonFault::Value));
}

#[test]
fn a_fault_is_named_with_its_line() {
    assert_eq!(fault(" \n"), (2, JsonFault::Empty));
    assert_eq!(fault("{\n\"a\" 1}"), (2, JsonFault::Colon));
    assert_eq!(fault("{\n\na: 1}"), (3, JsonFault::Key));
    assert_eq!(fault("[1\n2]"), (2, JsonFault::Comma));
    assert_eq!(fault("[1,\n[2,\n"), (2, JsonFault::Open));
    assert_eq!(fault("[\n\"a\n\"]"), (2, JsonFault::Open));
    assert_eq!(fault("[1}"), (1, JsonFault::Comma));
    assert_eq!(fault("1\n2"), (2, JsonFault::After));
    assert_eq!(fault("[1]\n/* x"), (2, JsonFault::Open));
    assert_eq!(fault(r#""\x""#), (1, JsonFault::Escape));
    assert_eq!(fault(r#""\u00g0""#), (1, JsonFault::Escape));
    for text in [
        "[,]", "01", "1.", ".5", "+1", "-", "1e", "1x", "NaN", "nul", "truex", "{\"a\":}", "ä", "/",
    ] {
        assert_eq!(fault(text), (1, JsonFault::Value), "{text}");
    }
}

// SPEC-0394/AK-3
#[test]
fn a_text_cut_off_anywhere_is_read_or_refused_in_a_line_of_it() {
    let text =
        "{\n \"ä\\u00e4\\n\": [1.5e-3, true, null, {\"b\": \"\\ud83d\\ude00\"}], // é\n \"c\": -0}";
    doc(text);
    let mut refused = 0;
    for (at, _) in text.char_indices() {
        let part = &text[..at];
        for per_line in [false, true] {
            if let Err(e) = JsonDoc::read(part, per_line) {
                refused += 1;
                assert!((1..=1 + part.matches('\n').count() as u32).contains(&e.line));
            }
        }
    }
    assert!(refused > 100, "{refused}");
}

// SPEC-0394/AK-3
#[test]
fn nesting_size_and_number_of_values_have_limits() {
    assert_eq!(fault(&"[".repeat(100_000)).1, JsonFault::TooDeep);
    assert_eq!(fault(&"{\"a\":".repeat(100_000)).1, JsonFault::TooDeep);
    let deep = |n: usize| "[".repeat(n) + &"]".repeat(n);
    doc(&deep(JSON_MAX_DEPTH));
    assert_eq!(fault(&deep(JSON_MAX_DEPTH + 1)).1, JsonFault::TooDeep);
    assert_eq!(
        fault(&" ".repeat(JSON_MAX_BYTES + 1)).1,
        JsonFault::TooLarge
    );
    let many = |n: usize| format!("[{}0]", "0,".repeat(n - 2));
    assert_eq!(doc(&many(JSON_MAX_VALUES)).values(), JSON_MAX_VALUES);
    assert_eq!(fault(&many(JSON_MAX_VALUES + 1)).1, JsonFault::TooMany);
}

#[test]
fn escapes_are_resolved_in_keys_and_cells_and_kept_in_rows() {
    let d = doc(r#"{"\ud83d\ude00\/\"":"a\nb\u202e","x":"\ud83d!","y":"\\u0041"}"#);
    assert_eq!(keys(&d, 0), ["😀/\"", "x", "y"]);
    assert_eq!(d.row_text(1).0, r#""a\nb\u202e""#);
    assert_eq!(d.cell_text(1).0, r"a\nb\u{202e}");
    assert_eq!(d.cell_text(2).0, "\u{fffd}!");
    assert_eq!(d.cell_text(3).0, r"\u0041");
}

#[test]
fn a_long_value_and_what_is_invisible_do_not_deceive() {
    let d = doc(&format!("[\"{}\",\"a\u{202e}b\"]", "é".repeat(500)));
    let (text, cut) = d.row_text(1);
    assert_eq!((text.chars().count(), cut), (JSON_ROW_CHARS, true));
    assert_eq!(d.row_text(2), ("\"a\\u{202e}b\"".to_owned(), false));
    assert_eq!(d.row_text(0).0, "[2]");
}

#[test]
fn only_what_is_open_has_rows() {
    let d = doc(r#"{"a":[1,{"b":2}],"c":{},"d":3}"#);
    assert_eq!(d.rows(&HashSet::new()), [(0, 0)]);
    assert_eq!(
        d.rows(&HashSet::from([0])),
        [(0, 0), (1, 1), (5, 1), (6, 1)]
    );
    // What is open inside a folded value stays out of sight.
    assert_eq!(
        d.rows(&HashSet::from([0, 3, 5])),
        d.rows(&HashSet::from([0]))
    );
    let all = d.rows(&(0..d.values() as u32).collect());
    let expected = [(0, 0), (1, 1), (2, 2), (3, 2), (4, 3), (5, 1), (6, 1)];
    assert_eq!(all, expected);
}

#[test]
fn what_is_open_stays_open_when_the_text_changes() {
    let old = doc(r#"{"a":[1,{"b":2}],"c":{"x":1},"d":{"y":1}}"#);
    let open = HashSet::from([0, 1, 3, 5]);
    let new = doc(r#"{"new":[0],"c":{"x":1},"a":[1,{"b":2,"z":3},4],"d":[1]}"#);
    let carried = old.carry_open(&open, &new);
    let mut places: Vec<_> = carried.iter().map(|id| new.pointer(*id)).collect();
    places.sort();
    assert_eq!(places, ["", "/a", "/a/1", "/c"]);
}

// SPEC-0394/AK-12
#[test]
fn a_line_finds_its_value_and_back() {
    let d = doc("{\n  \"a\": [\n    1,\n    2\n  ],\n  \"b\":\n    3\n}\n");
    let at = |line| d.pointer(d.at_line(line));
    let lines: Vec<_> = (1..=9).map(at).collect();
    assert_eq!(lines, ["", "/a", "/a/0", "/a/1", "/a", "/b", "/b", "", ""]);
    let b = d.at_pointer("/b").unwrap();
    assert_eq!((d.line(b), d.source(b)), (6, "3"));
    assert_eq!(d.at_line(0), JsonDoc::ROOT);
    assert_eq!(d.at_line(u32::MAX), JsonDoc::ROOT);
}

#[test]
fn pointers_name_values() {
    let d = doc(r#"{"a/b":{"~":[10,20]},"":1}"#);
    for id in 0..d.values() as u32 {
        assert_eq!(d.at_pointer(&d.pointer(id)), Some(id));
    }
    assert_eq!(d.source(d.at_pointer("/a~1b/~0/1").unwrap()), "20");
    for none in [
        "a",
        "/x",
        "/a~1b/~0/2",
        "/a~1b/~0/01",
        "/a~1b/~0/-",
        "/a~1b/~0/0/0",
    ] {
        assert_eq!(d.at_pointer(none), None, "{none}");
    }
}

// SPEC-0394/AK-4
#[test]
fn an_array_is_a_table_with_a_column_per_key() {
    let d = doc(r#"[{"a":1,"b":null},7,{"c":[1,2],"a":"x","a":{"q":1}},{}]"#);
    let t = JsonTable::new(&d, JsonTable::array(&d, None).unwrap());
    assert_eq!(
        (t.columns.join(" ").as_str(), t.value_column),
        ("a b c", true)
    );
    let row = |i| -> Vec<_> {
        let cells = t.cells(&d, i).into_iter();
        cells.map(|c| c.map(|id| d.cell_text(id).0)).collect()
    };
    let is = |s: &str| Some(s.to_owned());
    assert_eq!(row(0), [is("1"), is("null"), None, None]);
    assert_eq!(row(1), [None, None, None, is("7")]);
    assert_eq!(row(2), [is("{1}"), None, is("[2]"), None]);
    assert_eq!(row(3), [None, None, None, None]);
    assert_eq!(row(4), [None, None, None, None]);
}

// SPEC-0394/AK-4
#[test]
fn a_table_begins_with_the_only_array() {
    let first = |text: &str| {
        let d = doc(text);
        JsonTable::array(&d, None).map(|id| d.pointer(id))
    };
    assert_eq!(first("[1]").as_deref(), Some(""));
    assert_eq!(
        first(r#"{"n":1,"e":[],"rows":[1]}"#).as_deref(),
        Some("/rows")
    );
    assert_eq!(first(r#"{"a":[1],"b":[2]}"#), None);
    assert_eq!(first("[]"), None);
    assert_eq!(first("1"), None);
    let d = doc(r#"{"a":[1],"b":[2]}"#);
    let b = d.at_pointer("/b");
    assert_eq!(JsonTable::array(&d, b), b);
}

#[test]
fn columns_have_a_limit_and_the_rest_is_counted() {
    let keys: Vec<_> = (0..JSON_MAX_COLUMNS + 5)
        .map(|i| format!("\"k{i}\":{i}"))
        .collect();
    let d = doc(&format!("[{{{}}}]", keys.join(",")));
    let t = JsonTable::new(&d, 0);
    assert_eq!((t.width(), t.more_columns), (JSON_MAX_COLUMNS, 5));
    assert_eq!(t.cells(&d, 0).len(), JSON_MAX_COLUMNS);
}

// SPEC-0394/AK-21
#[test]
fn a_missing_comma_between_two_entries_has_one_repair() {
    for (text, repaired) in [
        ("[1, 2\n 3]", "[1, 2,\n 3]"),
        ("[{\"a\": 1} // one\n {}]", "[{\"a\": 1}, // one\n {}]"),
        ("{\"a\": \"é\"\n \"b\": 2}", "{\"a\": \"é\",\n \"b\": 2}"),
    ] {
        let broken = JsonDoc::read_before_fault(text, false).unwrap_err();
        assert_eq!(broken.error.fault, JsonFault::Comma, "{text}");
        let mut now = text.to_owned();
        now.insert(broken.comma_at.expect(text), ',');
        assert_eq!(now, repaired);
        doc(&now);
    }
    for text in [
        "[1, 2",
        "{\"a\": 1, 2: 3}",
        "{\"a\" 1}",
        "{\"a\": }",
        // A quote inside a string, a bracket of the other kind, a second comma that is missing.
        "[\"it\"s\"]",
        "[1, 2}",
        "[1 2 3]",
        "[1] [2]",
    ] {
        let broken = JsonDoc::read_before_fault(text, false).unwrap_err();
        assert_eq!(broken.comma_at, None, "{text}");
    }
}

// SPEC-0394/AK-21
#[test]
fn what_stands_before_a_fault_is_a_part() {
    let text = "{\"shop\": \"Lantern\", \"days\": [\"Friday\", {\"from\": 10 \"to\": x}]}";
    let part = JsonDoc::read_before_fault(text, false).unwrap_err().part;
    let part = part.expect("there is something before it");
    assert_eq!(keys(&part, JsonDoc::ROOT), ["shop", "days"]);
    let open = (0..part.values() as JsonId).collect();
    let rows: Vec<_> = part.rows(&open).iter().map(|r| r.1).collect();
    assert_eq!(rows, [0, 1, 1, 2, 2, 3]);
    assert!(part.range(JsonDoc::ROOT).end <= text.len());

    let none = |text: &str| {
        JsonDoc::read_before_fault(text, false)
            .unwrap_err()
            .part
            .is_none()
    };
    assert!(none("") && none("x"));
    let deep = "[".repeat(JSON_MAX_DEPTH + 1);
    assert!(none(&deep), "a limit is no part");
    assert!(JsonDoc::read_before_fault("[1]", false).is_ok());
}
