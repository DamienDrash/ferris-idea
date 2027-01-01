//! SPEC-0394 AK-14: `preview_file` gives what the preview shows as data in pages, of the text the window
//! shows, and nothing from outside the project.

use std::fs;

use ferris_idea_editor::TextBuffer;
use ferris_idea_editor::documents::DocumentRegistry;
use serde_json::{Value, json};

use super::protocol::{Client, connect_exact, error_message, is_error, json_text};

async fn shown(client: &mut Client, args: Value) -> Value {
    let answer = client.call("preview_file", args).await;
    assert!(!is_error(&answer), "{answer}");
    json_text(&answer)
}

async fn refused(client: &mut Client, args: Value) -> String {
    let answer = client.call("preview_file", args).await;
    assert!(is_error(&answer), "{answer}");
    error_message(&answer)
}

#[tokio::test]
async fn ak14_a_document_a_tree_a_table_and_a_picture_are_data_in_pages() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let write = |name: &str, text: &str| fs::write(root.join(name), text).unwrap();
    write(
        "a.svg",
        "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'/>",
    );
    write(
        "a.md",
        "# T\n\n- [x] see [T](#t), [w](https://example.org)\n\n![p](a.svg)\n",
    );
    write(
        "a.json",
        r#"{"n":1.50,"rows":[{"a":1},{"b":null},[2]],"n":"x"}"#,
    );
    write("a.csv", "a;b\n1;=1+1\n2\n3;x\n");
    fs::write(
        root.join("a.png"),
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x05\0\0\0\x03",
    )
    .unwrap();

    let doc = shown(&mut client, json!({"path": "a.md"})).await;
    assert_eq!(
        (&doc["view"], &doc["total"]),
        (&json!("document"), &json!(3))
    );
    let item = &doc["entries"][1];
    assert_eq!(
        (&item["line"], &item["task_done"]),
        (&json!(3), &json!(true))
    );
    assert_eq!(item["links"][0], json!({"link": "T", "to": {"line": 1}}));
    assert_eq!(item["links"][1]["to"]["address"], "https://example.org");
    assert_eq!(doc["entries"][2]["path"], "a.svg");

    let tree = shown(&mut client, json!({"path": "a.json"})).await;
    assert_eq!(
        (&tree["view"], &tree["strict"]),
        (&json!("tree"), &json!(true))
    );
    assert_eq!(
        tree["entries"][0],
        json!({"key": "n", "type": "number", "value": "1.50", "line": 1})
    );
    assert_eq!(tree["entries"][2]["same_key_again"], true);
    let at = json!({"path": "a.json", "at": "/rows", "offset": 1, "limit": 1});
    let part = shown(&mut client, at).await;
    assert_eq!(
        (&part["total"], &part["next_offset"]),
        (&json!(3), &json!(2))
    );
    assert_eq!(part["entries"].as_array().unwrap().len(), 1);
    assert_eq!(part["entries"][0]["value"], "{1}");

    let table = shown(&mut client, json!({"path": "a.json", "view": "table"})).await;
    assert_eq!(
        (&table["at"], &table["columns"]),
        (&json!("/rows"), &json!(["a", "b"]))
    );
    let rows = json!([["1", null, null], [null, "null", null], [null, null, "[1]"]]);
    assert_eq!(table["entries"], rows);

    let csv = shown(&mut client, json!({"path": "a.csv"})).await;
    assert_eq!(
        (&csv["separator"], &csv["header"]),
        (&json!(";"), &json!(["a", "b"]))
    );
    assert_eq!(csv["entries"], json!([["1", "=1+1"], ["2"], ["3", "x"]]));

    let svg = shown(&mut client, json!({"path": "a.svg"})).await;
    assert_eq!((&svg["kind"], &svg["width"]), (&json!("SVG"), &json!(20.0)));
    let png = shown(&mut client, json!({"path": "a.png"})).await;
    assert_eq!((&png["kind"], &png["height"]), (&json!("PNG"), &json!(3)));
}

#[tokio::test]
async fn ak14_a_page_ends_before_it_is_too_large() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let row = vec!["x".repeat(300); 400].join(",") + "\n";
    fs::write(root.join("wide.csv"), row.repeat(50)).unwrap();
    let page = shown(&mut client, json!({"path": "wide.csv", "limit": 1000})).await;
    let rows = page["entries"].as_array().unwrap();
    assert!((1..20).contains(&rows.len()), "{}", rows.len());
    assert_eq!(rows[0][0].as_str().unwrap().len(), 200);
    assert_eq!(page["next_offset"], rows.len());
}

#[tokio::test]
async fn ak14_what_cannot_be_shown_is_refused_with_the_reason() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    fs::write(root.join("a.json"), "{\n\"a\": }").unwrap();
    fs::write(root.join("b.json"), "[[1]]").unwrap();
    let outside = root.with_extension("outside.json");
    fs::write(&outside, "[\"secret\"]").unwrap();
    let up = format!("../{}", outside.file_name().unwrap().to_str().unwrap());
    let mut cases = vec![
        (json!({"path": up}), "not inside the workspace"),
        (json!({"path": outside}), "not inside the workspace"),
        (json!({"path": "src/app.py"}), "has no preview"),
        (json!({"path": "a.json"}), "line 2: a value is expected"),
        (
            json!({"path": "b.json", "view": "document"}),
            "`tree` or `table`",
        ),
        (json!({"path": "b.json", "at": "/7"}), "nothing is at `/7`"),
        (
            json!({"path": "b.json", "view": "table", "at": "/0/0"}),
            "no array",
        ),
        (json!({"path": "none.json"}), "none.json"),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, root.join("link.json")).unwrap();
        cases.push((json!({"path": "link.json"}), "not inside the workspace"));
    }
    for (args, why) in cases {
        let answer = refused(&mut client, args.clone()).await;
        assert!(answer.contains(why), "{args}: {answer}");
        assert!(!answer.contains("secret"), "{answer}");
    }
    fs::remove_file(outside).unwrap();
}

#[tokio::test]
async fn ak14_the_text_is_the_one_in_the_editor() {
    let documents = DocumentRegistry::default();
    let registry = documents.clone();
    let (mut client, root) = connect_exact(&[], move |s, _| s.with_documents(registry)).await;
    let file = root.join("a.md");
    fs::write(&file, "saved").unwrap();
    let typed = TextBuffer::from_text("typed");
    documents.open(&DocumentRegistry::key(&file), typed.snapshot(), true);
    let doc = shown(&mut client, json!({"path": "a.md"})).await;
    assert_eq!(doc["entries"][0]["text"], "typed");
}
