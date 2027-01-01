use super::*;

fn table(text: &str) -> CsvTable {
    CsvTable::read(text, None, false).unwrap()
}

fn rows(t: &CsvTable) -> Vec<Vec<String>> {
    let row = |i| t.row(i).into_iter().map(Cow::into_owned).collect();
    (0..t.len()).map(row).collect()
}

// SPEC-0394/AK-5
#[test]
fn quotes_line_breaks_and_a_byte_order_mark_are_read() {
    let t = table("\u{feff}name,note\r\n\"a, b\",\"he said \"\"no\"\"\"\r\n\"two\r\nlines\",\r\n");
    assert_eq!(t.header().unwrap(), ["name", "note"]);
    assert_eq!(rows(&t), [["a, b", "he said \"no\""], ["two\r\nlines", ""]]);
    assert_eq!((t.line(0), t.line(1)), (Some(2), Some(3)));
    assert_eq!(t.open_quote(), None);
    // Other than RFC 4180 has it, yet nothing is lost.
    assert_eq!(rows(&table("a,b\n\"x\"y,z\"z\n")), [["xy", "z\"z"]]);
}

// SPEC-0394/AK-5
#[test]
fn the_separator_is_found() {
    let found = |text| table(text).separator();
    assert_eq!(found("a;b\n1,5;2\n1,7;3\n"), CsvSeparator::Semicolon);
    assert_eq!(found("a\tb\nx, y\t2\n"), CsvSeparator::Tab);
    assert_eq!(found("a|b|c\n1|2|3\n"), CsvSeparator::Bar);
    assert_eq!(
        found("a,b\n\"x;y;z\",2\n\"p;q;r\",3\n"),
        CsvSeparator::Comma
    );
    assert_eq!(found("alone\nrows\n"), CsvSeparator::Comma);
    assert_eq!(found(""), CsvSeparator::Comma);
    let tabs = |text| CsvTable::read(text, None, true).unwrap().separator();
    assert_eq!(tabs("alone\n"), CsvSeparator::Tab);
    assert_eq!(tabs("a\tb,c\n1\t2,3\n"), CsvSeparator::Tab);
    let chosen = CsvTable::read("a,b\n1,2\n", Some(CsvSeparator::Bar), false).unwrap();
    assert_eq!(rows(&chosen), [["1,2"]]);
    // The sample ends in the middle of a row, which counts for nothing.
    let long = "aa;bb;cc\n".repeat(SAMPLE_BYTES / 9 + 10);
    assert_eq!(found(&long), CsvSeparator::Semicolon);
}

// SPEC-0394/AK-5
#[test]
fn uneven_rows_are_whole_and_marked() {
    let t = table("a,b\n1\n1,2\n1,2,3\n\n");
    assert_eq!(
        rows(&t),
        [vec!["1"], vec!["1", "2"], vec!["1", "2", "3"], vec![""]]
    );
    let marked: Vec<_> = (0..t.len()).map(|i| t.is_uneven(t.row(i).len())).collect();
    assert_eq!(marked, [true, false, true, true]);
    assert_eq!(t.columns(), 3);
}

// SPEC-0394/AK-5
#[test]
fn a_quote_that_is_not_closed_names_its_line() {
    let t = table("a,b\n1,2\n3,\"x\ny\nz");
    assert_eq!(t.open_quote(), Some(3));
    assert_eq!(rows(&t)[1], ["3", "x\ny\nz"]);
    assert_eq!(table("\"").open_quote(), Some(1));
    // The cell began two lines below the row.
    assert_eq!(table("\"a\nb\nc\",\"d").open_quote(), Some(3));
}

#[test]
fn a_text_cut_off_anywhere_has_every_row() {
    let text = "ä,\"b\"\"\n\",c\r\n1,\"é\",\r2,,\n";
    for (at, _) in text.char_indices() {
        let t = table(&text[..at]);
        for i in 0..t.len() {
            assert!(!t.row(i).is_empty());
        }
    }
}

#[test]
fn the_first_row_is_the_header_unless_it_cannot_be() {
    for no in ["a,\n1,2\n", "a,3\n1,2\n", "a,a\n1,2\n", "a,b\n", ""] {
        assert!(!table(no).has_header(), "{no:?}");
    }
    let mut t = table("a,b\n1,x\n");
    assert!(t.has_header());
    assert_eq!((t.is_numeric(0), t.is_numeric(1)), (true, false));
    assert_eq!(
        (t.at_line(1), t.at_line(2), t.at_line(9)),
        (None, Some(0), Some(0))
    );
    t.set_header(false);
    assert_eq!((t.len(), t.header(), t.line(0)), (2, None, Some(1)));
    assert_eq!((t.is_numeric(0), t.at_line(1)), (false, Some(0)));
    t.set_header(true);
    assert_eq!(rows(&t), [["1", "x"]]);
}

#[test]
fn numbers_are_known_as_people_write_them() {
    for yes in [
        "1",
        "-1.5",
        "+3",
        "1,234.50",
        "1.234,50",
        "1 234",
        "1'000",
        "2e-3",
        "50 %",
        " 7 ",
        ".5",
        "\u{2212}4",
    ] {
        assert!(is_number(yes), "{yes}");
    }
    for no in [
        "",
        "-",
        "a",
        "1a",
        "1e",
        "e5",
        "1.",
        "1..2",
        "=1+1",
        "2026-12-30",
        ".",
    ] {
        assert!(!is_number(no), "{no}");
    }
    let t = table("n,empty,mixed\n1,,1\n,,x\n");
    let numeric: Vec<_> = (0..4).map(|c| t.is_numeric(c)).collect();
    assert_eq!(numeric, [true, false, false, false]);
}

// SPEC-0394/AK-6
#[test]
fn a_million_rows_hold_only_where_they_begin() {
    let text = "1,2\n".repeat(CSV_MAX_ROWS + 1);
    let t = table(&text);
    assert_eq!((t.len(), t.more_rows()), (CSV_MAX_ROWS, true));
    assert_eq!(t.row(CSV_MAX_ROWS - 1), ["1", "2"]);
    assert!(matches!(t.row(0)[0], Cow::Borrowed(_)));
    assert_eq!(std::mem::size_of::<Row>(), 8);
    assert_eq!(t.line(CSV_MAX_ROWS - 1), Some(CSV_MAX_ROWS as u32));
    assert!(!table(&"1\n".repeat(CSV_MAX_ROWS)).more_rows());
}

#[test]
fn columns_and_size_have_limits() {
    let t = table(&format!("{}x\n", "x,".repeat(CSV_MAX_COLUMNS + 4)));
    assert_eq!((t.columns(), t.more_columns()), (CSV_MAX_COLUMNS, 5));
    assert_eq!(t.row(0).len(), CSV_MAX_COLUMNS);
    let large = " ".repeat(CSV_MAX_BYTES + 1);
    assert_eq!(
        CsvTable::read(large, None, false).unwrap_err(),
        CsvError::TooLarge
    );
}
