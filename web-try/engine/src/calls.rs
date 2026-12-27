//! The engine through the same calls the page makes (SPEC-0390).

use serde_json::{Value, json};

use crate::Project;

fn project(files: Value) -> Project {
    let mut project = Project::default();
    project
        .call("project.load", &json!({ "files": files }))
        .unwrap();
    project
}

#[test]
fn offsets_are_utf16_units() {
    let mut p = project(json!({ "a.py": "# 😀 ü\nx = 1\n" }));
    let view = p.call("doc.open", &json!({ "path": "a.py" })).unwrap();
    assert_eq!(view["spans"][0], json!([0, 6, "DEFAULT_LINE_COMMENT"]));
    let view = p
        .call(
            "doc.type",
            &json!({ "path": "a.py", "text": "y", "anchor": 4, "head": 4 }),
        )
        .unwrap();
    assert_eq!(view["text"], "# 😀y ü\nx = 1\n");
    assert_eq!(view["head"], 5);
}

#[test]
fn a_change_can_be_undone_and_keeps_the_selection_asked_for() {
    let mut p = project(json!({ "a.java": "class A {}\n" }));
    p.call("doc.open", &json!({ "path": "a.java" })).unwrap();
    let change =
        json!({ "path": "a.java", "start": 6, "end": 7, "text": "Bee", "anchor": 9, "head": 9 });
    let view = p.call("doc.replace", &change).unwrap();
    assert_eq!(
        (&view["text"], &view["head"], &view["modified"]),
        (&json!("class Bee {}\n"), &json!(9), &json!(true))
    );
    let undo = json!({ "path": "a.java", "action": "$Undo", "anchor": 9, "head": 9 });
    let view = p.call("doc.command", &undo).unwrap();
    assert_eq!(
        (&view["text"], &view["modified"]),
        (&json!("class A {}\n"), &json!(false))
    );
}

#[test]
fn colours_after_edits_equal_those_of_a_fresh_document() {
    let start = "class A {\n    int x = 1; // one\n}\n";
    let mut p = project(json!({ "a.java": start }));
    let mut view = p.call("doc.open", &json!({ "path": "a.java" })).unwrap();
    for text in ["\n", "/", "*", " ", "ü", "*", "/", "\"", "s"] {
        let call =
            json!({ "path": "a.java", "text": text, "anchor": view["head"], "head": view["head"] });
        view = p.call("doc.type", &call).unwrap();
    }
    let fresh = project(json!({ "a.java": view["text"] }))
        .call("doc.open", &json!({ "path": "a.java" }))
        .unwrap();
    assert_eq!(view["spans"], fresh["spans"]);
}

#[test]
fn what_the_page_does_not_have_is_refused() {
    let mut p = project(json!({ "a.java": "" }));
    p.call("doc.open", &json!({ "path": "a.java" })).unwrap();
    for (method, params) in [
        ("term.open", json!({})),
        ("run.start", json!({})),
        ("doc.open", json!({ "path": "../secret" })),
        (
            "doc.command",
            json!({ "path": "a.java", "action": "Run", "anchor": 0, "head": 0 }),
        ),
        ("doc.type", json!({ "path": "a.java" })),
    ] {
        assert!(p.call(method, &params).is_err(), "{method}");
    }
}

#[test]
fn folders_come_first_and_search_reads_unsaved_text() {
    let mut p = project(json!({ "b.txt": "", "src/A.java": "class A {}\n" }));
    let list = p.call("fs.list", &json!({ "path": "." })).unwrap();
    assert_eq!(list["entries"][0]["path"], "src");
    assert_eq!(list["entries"][1]["path"], "b.txt");
    p.call("doc.open", &json!({ "path": "b.txt" })).unwrap();
    for text in ["q", "x"] {
        let at = usize::from(text == "x");
        p.call(
            "doc.type",
            &json!({ "path": "b.txt", "text": text, "anchor": at, "head": at }),
        )
        .unwrap();
    }
    let found = p
        .call("search.everywhere", &json!({ "query": "QX" }))
        .unwrap();
    assert_eq!(found["text"][0]["path"], "b.txt");
}

#[test]
fn the_statement_at_the_caret_or_the_selected_ones_run() {
    let script = "-- ü😀\nSELECT 1;\n\nSELECT 2;\n";
    let mut p = project(json!({ "a.sql": script }));
    p.call("doc.open", &json!({ "path": "a.sql" })).unwrap();
    let mut at = |anchor: usize, head: usize| {
        let place = json!({ "path": "a.sql", "anchor": anchor, "head": head });
        p.call("sql.statements", &place).unwrap()["statements"].clone()
    };
    let one = json!([{ "start": 7, "end": 15, "text": "SELECT 1" }]);
    for caret in [0, 7, 16] {
        assert_eq!(at(caret, caret), one, "{caret}");
    }
    assert_eq!(at(17, 17), json!([]));
    assert_eq!(at(28, 0).as_array().unwrap().len(), 2);
}

/// One request as the page sends it, with `len` for its length.
fn sent(request: &[u8], len: usize) -> Value {
    let room = crate::reserve(request.len());
    if !room.is_null() {
        // SAFETY: `reserve` gave room for that many bytes.
        unsafe { room.copy_from_nonoverlapping(request.as_ptr(), request.len()) };
    }
    answer(crate::call(len))
}

fn answer(at: *const u8) -> Value {
    // SAFETY: `at` is the start of an answer: its length, then as many bytes.
    unsafe {
        let length = u32::from_le_bytes(at.cast::<[u8; 4]>().read());
        serde_json::from_slice(std::slice::from_raw_parts(at.add(4), length as usize)).unwrap()
    }
}

#[test]
fn a_length_of_the_page_is_never_trusted() {
    let good = br#"{"method":"project.load","params":{"files":{"a.py":"x = 1"}}}"#;
    assert_eq!(sent(good, good.len())["result"]["files"], 1);
    for wrong in [0, 1, good.len() - 1, good.len() + 1, usize::MAX] {
        assert!(sent(good, wrong)["error"].is_string(), "{wrong}");
    }
    for size in [0, crate::MOST + 1, usize::MAX] {
        assert!(crate::reserve(size).is_null(), "{size}");
        assert!(answer(crate::call(size))["error"].is_string(), "{size}");
    }
    assert!(!crate::reserve(crate::MOST).is_null());
    assert!(sent(b"{", 1)["error"].is_string());
    assert!(sent(good, good.len())["result"].is_object());
    assert!(
        answer(crate::call(good.len()))["error"].is_string(),
        "a request is carried out once"
    );
    let list = br#"{"method":"fs.list","params":{"path":"."}}"#;
    assert_eq!(
        sent(list, list.len())["result"]["entries"][0]["name"],
        "a.py"
    );
    assert_eq!(answer(crate::fault()), Value::Null);
}

#[test]
fn places_beyond_the_text_are_refused_or_moved_to_its_end() {
    let mut p = project(json!({ "a.py": "ü" }));
    p.call("doc.open", &json!({ "path": "a.py" })).unwrap();
    let far = json!({ "path": "a.py", "text": "x", "anchor": u64::MAX, "head": 99 });
    assert_eq!(p.call("doc.type", &far).unwrap()["text"], "üx");
    let backwards =
        json!({ "path": "a.py", "start": 2, "end": 0, "text": "", "anchor": 0, "head": 0 });
    assert!(p.call("doc.replace", &backwards).is_err());
    assert_eq!(
        p.call("doc.open", &json!({ "path": "a.py" })).unwrap()["text"],
        "üx"
    );
}

include!("../taken.rs");

#[test]
fn the_readme_names_every_file_taken_from_the_desktop() {
    let readme = include_str!("../../README.md");
    for (file, used) in TAKEN {
        let row = format!("| `crates/{file}` | {used} |");
        assert!(
            readme.contains(&row),
            "web-try/README.md has no row `{row}`"
        );
    }
}
