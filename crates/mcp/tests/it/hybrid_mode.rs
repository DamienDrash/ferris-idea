//! SPEC-0340 v6 AK-13 and AK-15: hybrid mode holds an agent's writes for the person's review,
//! refuses what it cannot hold, and every agent line keeps its author.

use serde_json::{Value, json};

use super::protocol::{connect_custom, error_message, is_error, json_text};

const APP: &str = "a = 1\nb = 2\nc = 3\n";

fn read(root: &std::path::Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

fn grant_file(root: &std::path::Path) -> std::path::PathBuf {
    root.with_extension("agent-permissions.toml")
}

/// The window's call of a change-set tool, as the person at the window.
async fn window(root: &std::path::Path, tool: &'static str, args: Value) -> Result<Value, String> {
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        ferris_idea_mcp::change_sets_for_window(&root, None, tool, args)
    })
    .await
    .unwrap()
}

/// AK-13: held writes stay off the disk in the client's held set, other changes are refused,
/// and the window accepts one hunk.
#[tokio::test]
async fn hybrid_mode_holds_writes_until_the_person_accepts() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    let on = json_text(&client.call("hybrid_mode_set", json!({"on": true})).await);
    assert_eq!(on["on"], true, "{on}");
    assert_eq!(on["by"], "mcp:test 0");
    assert_eq!(on["allow_runs"], false);
    // Two replacements, the second on top of the first, and a patch of another file.
    for (old, new) in [("a = 1", "a = 10"), ("a = 10", "a = 100")] {
        let r = client
            .call(
                "replace_text_in_file",
                json!({"path": "src/app.py", "old_text": old, "new_text": new, "dry_run": false}),
            )
            .await;
        assert!(!is_error(&r), "{r}");
        assert!(
            r["result"]["_meta"]["ferris-idea/held"]["change_set"].is_string(),
            "{r}"
        );
    }
    std::fs::write(root.join("notes.txt"), "one\ntwo\n").unwrap();
    let patch = "--- a/notes.txt\n+++ b/notes.txt\n@@ -1,2 +1,2 @@\n one\n-two\n+three\n";
    let r = client
        .call("apply_patch", json!({"patch": patch, "dry_run": false}))
        .await;
    assert!(!is_error(&r), "{r}");
    let held = &r["result"]["_meta"]["ferris-idea/held"];
    let id = held["change_set"].as_str().unwrap().to_owned();
    assert_eq!(held["files"], json!(["notes.txt"]), "{r}");
    // Nothing reached the disk.
    assert_eq!(read(&root, "src/app.py"), APP);
    assert_eq!(read(&root, "notes.txt"), "one\ntwo\n");
    // The held set holds both files pending; the first file carries both replacements.
    let diff = json_text(&client.call("change_set_diff", json!({"id": id})).await);
    let files = diff["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{diff}");
    assert!(files.iter().all(|f| f["status"] == "pending"), "{diff}");
    let app = files.iter().find(|f| f["path"] == "src/app.py").unwrap();
    assert_eq!(app["hunks"][0]["new_lines"], json!(["a = 100"]), "{diff}");
    let status = json_text(&client.call("change_set_status", json!({"id": id})).await);
    assert_eq!(status["name"], "Held for review");
    assert_eq!(status["meta"]["agent"], "test 0");
    assert!(
        status["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["action"] == "hold apply_patch"),
        "{status}"
    );
    // What cannot be held is refused; proposing and dry runs still work.
    for (tool, args) in [
        (
            "copy_file",
            json!({"path": "src/app.py", "target_dir": "", "dry_run": false}),
        ),
        ("change_set_apply", json!({"id": id, "dry_run": false})),
        ("build_project", json!({"dry_run": false})),
    ] {
        let r = client.call(tool, args).await;
        assert!(is_error(&r), "{tool}: {r}");
        assert!(
            error_message(&r).starts_with("refused: hybrid_mode:"),
            "{tool}: {r}"
        );
    }
    assert!(!root.join("app.py").exists());
    let dry = client.call("change_set_apply", json!({"id": id})).await;
    assert!(!is_error(&dry), "{dry}");
    let proposed = client
        .call(
            "change_set_edit",
            json!({"id": id, "path": "new.txt", "text": "n\n"}),
        )
        .await;
    assert!(!is_error(&proposed), "{proposed}");
    // A secret-like file is never copied into a set: the call is refused.
    std::fs::write(root.join(".env"), "KEY=1\n").unwrap();
    let secret = client
        .call(
            "replace_text_in_file",
            json!({"path": ".env", "old_text": "KEY=1", "new_text": "KEY=2", "dry_run": false}),
        )
        .await;
    assert!(is_error(&secret), "{secret}");
    assert_eq!(read(&root, ".env"), "KEY=1\n");
    // The person accepts one file in the window; the rest stays pending.
    let applied = window(
        &root,
        "change_set_apply",
        json!({"id": id, "files": ["src/app.py"], "dry_run": false}),
    )
    .await
    .unwrap();
    assert_eq!(applied["applied"], json!(["src/app.py"]), "{applied}");
    assert_eq!(read(&root, "src/app.py"), "a = 100\nb = 2\nc = 3\n");
    assert_eq!(read(&root, "notes.txt"), "one\ntwo\n");
    // AK-15: the accepted lines name the set's agent and the set.
    let who = json_text(
        &client
            .call("change_attribution", json!({"path": "src/app.py"}))
            .await,
    );
    assert_eq!(who["attributed"], 1, "{who}");
    assert_eq!(who["spans"][0]["start"], 1);
    assert_eq!(who["spans"][0]["agent"], "test 0");
    assert_eq!(who["spans"][0]["change_set"], id.as_str());
    // Turning it off is the person's: without a window it is refused.
    let off = client.call("hybrid_mode_set", json!({"on": false})).await;
    assert!(is_error(&off), "{off}");
    assert!(error_message(&off).starts_with("refused:"), "{off}");
    let mode = json_text(&client.call("hybrid_mode", json!({})).await);
    assert_eq!(mode["on"], true, "{mode}");
    assert_eq!(mode["held_tools"], json!(ferris_idea_mcp::HELD_TOOLS));
    ferris_idea_core::hybrid_mode::turn_off(&grant_file(&root), "window", 1).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-15: a direct write names its client; the person's later edit takes the line back.
#[tokio::test]
async fn direct_writes_are_attributed_to_their_client() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    let r = client
        .call(
            "replace_text_in_file",
            json!({"path": "src/app.py", "old_text": "b = 2", "new_text": "b = 20\nb2 = 21", "dry_run": false}),
        )
        .await;
    assert!(!is_error(&r), "{r}");
    assert!(r["result"]["_meta"]["ferris-idea/held"].is_null(), "{r}");
    let who = json_text(
        &client
            .call("change_attribution", json!({"path": "src/app.py"}))
            .await,
    );
    assert_eq!(who["lines"], 4, "{who}");
    assert_eq!(who["spans"].as_array().unwrap().len(), 1, "{who}");
    assert_eq!(who["spans"][0]["start"], 2);
    assert_eq!(who["spans"][0]["end"], 3);
    assert_eq!(who["spans"][0]["agent"], "test 0");
    assert!(who["spans"][0]["change_set"].is_null());
    // The person changes one of those lines; saving keeps the other's author.
    std::fs::write(root.join("src/app.py"), "a = 1\nb = 22\nb2 = 21\nc = 3\n").unwrap();
    let who = json_text(
        &client
            .call("change_attribution", json!({"path": "src/app.py"}))
            .await,
    );
    assert_eq!(who["attributed"], 1, "{who}");
    assert_eq!(who["spans"][0]["start"], 3);
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-16 (v7): new, renamed and deleted files are held, not written; what a set cannot hold is
/// refused.
#[tokio::test]
async fn file_tools_are_held_too() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    client.call("hybrid_mode_set", json!({"on": true})).await;
    std::fs::write(root.join("old.txt"), "old\n").unwrap();
    std::fs::write(root.join("gone.txt"), "gone\n").unwrap();
    std::fs::create_dir_all(root.join("folder")).unwrap();
    let ok = |r: &Value| assert!(!is_error(r), "{r}");
    ok(&client
        .call(
            "create_file",
            json!({"dir": "", "name": "new.txt", "text": "one\n", "dry_run": false}),
        )
        .await);
    ok(&client
        .call(
            "replace_text_in_file",
            json!({"path": "new.txt", "old_text": "one", "new_text": "two", "dry_run": false}),
        )
        .await);
    ok(&client
        .call(
            "rename_file",
            json!({"path": "old.txt", "new_name": "renamed.txt"}),
        )
        .await);
    let r = client
        .call("delete_file", json!({"path": "gone.txt", "dry_run": false}))
        .await;
    ok(&r);
    let id = r["result"]["_meta"]["ferris-idea/held"]["change_set"]
        .as_str()
        .unwrap()
        .to_owned();
    // Nothing on disk changed.
    assert!(!root.join("new.txt").exists());
    assert!(!root.join("renamed.txt").exists());
    assert_eq!(read(&root, "old.txt"), "old\n");
    assert_eq!(read(&root, "gone.txt"), "gone\n");
    let diff = json_text(&client.call("change_set_diff", json!({"id": id})).await);
    let file = |p: &str| {
        diff["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == p)
            .cloned()
    };
    assert_eq!(
        file("new.txt").unwrap()["hunks"][0]["new_lines"],
        json!(["two"]),
        "{diff}"
    );
    assert_eq!(file("old.txt").unwrap()["delete"], true, "{diff}");
    assert_eq!(file("renamed.txt").unwrap()["new_file"], true, "{diff}");
    assert_eq!(file("gone.txt").unwrap()["delete"], true, "{diff}");
    // Deleting the file the set would create drops it.
    ok(&client
        .call("delete_file", json!({"path": "new.txt", "dry_run": false}))
        .await);
    let diff = json_text(&client.call("change_set_diff", json!({"id": id})).await);
    assert!(
        diff["files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["path"] != "new.txt"),
        "{diff}"
    );
    // A new folder and renaming a folder cannot be held.
    for (tool, args) in [
        (
            "create_file",
            json!({"dir": "", "name": "dir2", "kind": "directory", "dry_run": false}),
        ),
        (
            "rename_file",
            json!({"path": "folder", "new_name": "folder2"}),
        ),
    ] {
        let r = client.call(tool, args).await;
        assert!(is_error(&r), "{tool}: {r}");
        assert!(error_message(&r).contains("cannot be held"), "{tool}: {r}");
    }
    assert!(!root.join("dir2").exists() && root.join("folder").is_dir());
    ferris_idea_core::hybrid_mode::turn_off(&grant_file(&root), "window", 1).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// The writers that check first whether the call is held, and hold or refuse then (`SPEC-0340`
/// v7 behaviour 63). A held call's writes go through one of them.
const GUARDED: &[&str] = &[
    "write_document",
    "write_documents_saving",
    "write_shown",
    "apply_refactoring_moving",
    "keep_finding",
    "create_file",
    "delete_file",
    "rename_file",
];

/// What writes a file, as in the ratchet of `effects.rs`, and this crate's writers that write
/// past the shared paths.
const WRITES: &[&str] = &[
    "fs::write(",
    "fs::remove_file(",
    "fs::remove_dir_all(",
    "fs::rename(",
    "fs::create_dir_all(",
    "fs::copy(",
    "write_atomic(",
    "write_unchanged(",
    "move_files(",
    "record_history",
    "OpenOptions",
    "file_ops::create(",
    "file_ops::delete",
    "file_ops::rename(",
    "gi::add(",
    "profile::save(",
    "h.restore(",
];

/// The methods `body` calls on the server: `self.name(` (also across a line break) and
/// `Self::name(`.
fn calls(body: &str) -> Vec<String> {
    let name_at = |text: &str| -> Option<String> {
        let end = text
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(text.len());
        (end > 0 && text[end..].starts_with('(')).then(|| text[..end].to_owned())
    };
    let mut out = Vec::new();
    for (at, _) in body.match_indices("self") {
        if let Some(rest) = body[at + 4..].trim_start().strip_prefix('.')
            && let Some(name) = name_at(rest.trim_start())
        {
            out.push(name);
        }
    }
    for (at, _) in body.match_indices("Self::") {
        out.extend(name_at(&body[at + 6..]));
    }
    out
}

/// AK-17 (v7): every held tool writes only through a writer that checks whether the call is
/// held; nothing it calls on the way writes past them.
#[test]
fn held_tools_write_only_through_the_hold() {
    let functions = super::effects::functions();
    let mut problems = Vec::new();
    for writer in GUARDED {
        let checks = functions
            .get(*writer)
            .is_some_and(|bodies| bodies.iter().all(|b| b.contains("hybrid::holding()")));
        if !checks {
            problems.push(format!(
                "{writer}: does not check first whether the call is held"
            ));
        }
    }
    for tool in ferris_idea_mcp::HELD_TOOLS {
        let mut seen = std::collections::BTreeSet::new();
        let mut todo = vec![(tool.to_string(), 0)];
        while let Some((name, depth)) = todo.pop() {
            if GUARDED.contains(&name.as_str()) || !seen.insert(name.clone()) {
                continue;
            }
            for body in functions.get(&name).into_iter().flatten() {
                for w in WRITES.iter().filter(|w| body.contains(*w)) {
                    problems.push(format!("{tool}: {name} calls `{w}` past the hold"));
                }
                if depth < 6 {
                    todo.extend(calls(body).into_iter().map(|c| (c, depth + 1)));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
