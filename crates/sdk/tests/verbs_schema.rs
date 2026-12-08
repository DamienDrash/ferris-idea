//! SPEC-0366 v2 AK-13: every typed verb names a capability of the registry and sends only
//! properties of its input schema, every required one included.

use ferris_idea_sdk::verbs::*;
use serde_json::{Value, json};

/// The registry as the MCP crate pins it.
fn registry() -> Vec<Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../mcp/capabilities.jsonl");
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// The keys `verb` sends with every field set (`full`) and with its defaults (`least`).
fn keys<V: Verb>(full: &V, least: &V) -> (&'static str, Vec<String>, Vec<String>) {
    let names = |v: Value| v.as_object().unwrap().keys().cloned().collect();
    (
        V::CAPABILITY,
        names(serde_json::to_value(full).unwrap()),
        names(serde_json::to_value(least).unwrap()),
    )
}

#[test]
fn every_verb_matches_its_input_schema() {
    let s = || Some(String::from("x"));
    let list = || Some(vec![String::from("x")]);
    let verbs = [
        keys(&WorkspaceInfo {}, &WorkspaceInfo {}),
        keys(
            &ListFiles {
                language: s(),
                glob: s(),
                limit: Some(1),
                offset: Some(1),
            },
            &ListFiles::default(),
        ),
        keys(
            &ReadFile {
                path: "x".into(),
                start_line: Some(1),
                end_line: Some(1),
            },
            &ReadFile::default(),
        ),
        keys(
            &SearchInFiles {
                pattern: "x".into(),
                regex: Some(true),
                match_case: Some(true),
                whole_words: Some(true),
                file_mask: s(),
                directory: s(),
                max_matches: Some(1),
            },
            &SearchInFiles::default(),
        ),
        keys(
            &ReplaceTextInFile {
                path: "x".into(),
                old_text: "x".into(),
                new_text: "y".into(),
                replace_all: Some(true),
                case_sensitive: Some(true),
                dry_run: Some(true),
            },
            &ReplaceTextInFile::default(),
        ),
        keys(
            &FileDiagnostics {
                path: s(),
                paths: list(),
                min_severity: s(),
                timeout_seconds: Some(1),
            },
            &FileDiagnostics::default(),
        ),
        keys(&GitStatus {}, &GitStatus {}),
        keys(
            &GitLog {
                limit: Some(1),
                branch: s(),
                author: s(),
                paths: list(),
                text: s(),
            },
            &GitLog::default(),
        ),
        keys(
            &GitDiff {
                path: "x".into(),
                revision: s(),
                unified: Some(true),
            },
            &GitDiff::default(),
        ),
    ];
    let registry = registry();
    for (id, full, least) in verbs {
        let capability = registry
            .iter()
            .find(|c| c["id"] == json!(id))
            .unwrap_or_else(|| panic!("{id} is no capability"));
        let properties = capability["input"]["properties"].as_object().unwrap();
        for key in &full {
            assert!(properties.contains_key(key), "{id} has no property {key}");
        }
        for required in capability["input"]["required"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let required = required.as_str().unwrap();
            assert!(
                least.iter().any(|k| k == required),
                "{id} leaves out {required}"
            );
        }
    }
}
