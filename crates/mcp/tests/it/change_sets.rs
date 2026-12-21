//! SPEC-0340 AK-2 to AK-6: the change-set tools over MCP — proposing needs no right, applying and
//! undoing need `write`, keep the secret-file rule and the base hash, write through the local
//! history and leave lines in the agent log.

use serde_json::{Value, json};

use super::protocol::{connect_custom, connect_exact, error_message, is_error, json_text};

const APP: &str = "a = 1\nb = 2\nc = 3\n";

fn read(root: &std::path::Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path)).unwrap()
}

async fn begin(client: &mut super::protocol::Client, extra: Value) -> String {
    let mut args = json!({"name": "Tidy the app"});
    if let (Some(a), Some(e)) = (args.as_object_mut(), extra.as_object()) {
        a.extend(e.clone());
    }
    let begun = json_text(&client.call("change_set_begin", args).await);
    begun["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn proposing_needs_no_write_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let begun = json_text(
        &client
            .call(
                "change_set_begin",
                json!({
                    "name": "Tidy the app",
                    "task": "T-7 API_KEY=sk-live-0123456789abcdef",
                    "agent": "test-agent",
                    "model": "local-7b",
                    "cost": {"input_tokens": 1200, "output_tokens": 300, "amount": 0.02, "currency": "USD"},
                }),
            )
            .await,
    );
    let id = begun["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("cs-"), "{begun}");
    assert_eq!(begun["meta"]["agent"], "test-agent");
    assert_eq!(begun["meta"]["cost"]["input_tokens"], 1200);
    let task = begun["meta"]["task"].as_str().unwrap();
    assert!(task.starts_with("T-7"), "{begun}");
    assert!(!task.contains("sk-live-0123456789abcdef"), "{begun}");
    let stored = read(&root, &format!(".ferris-idea/change-sets/{id}.json"));
    assert!(!stored.contains("sk-live-0123456789abcdef"));
    // Three proposals: a replacement, a new file, a deletion.
    let edit = json_text(
        &client
            .call(
                "change_set_edit",
                json!({"id": id, "path": "src/app.py", "old_text": "b = 2", "new_text": "b = 20"}),
            )
            .await,
    );
    assert_eq!(edit["status"], "pending", "{edit}");
    assert_eq!(edit["hunks"], 1);
    let new = client
        .call(
            "change_set_edit",
            json!({"id": id, "path": "src/new.py", "text": "x = 1\n"}),
        )
        .await;
    assert!(!is_error(&new), "{new}");
    let gone = client
        .call(
            "change_set_edit",
            json!({"id": id, "path": "README.md", "delete": true}),
        )
        .await;
    assert!(!is_error(&gone), "{gone}");
    let cost = json_text(
        &client
            .call(
                "change_set_edit",
                json!({"id": id, "cost": {"input_tokens": 5000}}),
            )
            .await,
    );
    assert_eq!(cost["meta"]["cost"]["input_tokens"], 5000, "{cost}");
    assert_eq!(cost["meta"]["model"], "local-7b");
    // Status and diff read the set.
    let status = json_text(&client.call("change_set_status", json!({"id": id})).await);
    assert_eq!(status["counts"]["pending"], 3, "{status}");
    assert!(
        status["files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["matches_base"] == true),
        "{status}"
    );
    let list = json_text(&client.call("change_set_status", json!({})).await);
    assert_eq!(list["sets"][0]["id"], id.as_str());
    let diff = json_text(
        &client
            .call("change_set_diff", json!({"id": id, "path": "src/app.py"}))
            .await,
    );
    let hunk = &diff["files"][0]["hunks"][0];
    assert_eq!(hunk["kind"], "modified", "{diff}");
    assert_eq!(hunk["old_lines"], json!(["b = 2"]));
    assert_eq!(hunk["new_lines"], json!(["b = 20"]));
    assert!(
        diff["files"][0]["unified"]
            .as_str()
            .unwrap()
            .contains("+b = 20")
    );
    // The dry run works, the real apply needs `write`; nothing changed.
    let dry = json_text(&client.call("change_set_apply", json!({"id": id})).await);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["conflicts"], json!([]), "{dry}");
    assert_eq!(dry["files"].as_array().unwrap().len(), 3);
    let refused = client
        .call("change_set_apply", json!({"id": id, "dry_run": false}))
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("`write`"), "{refused}");
    assert_eq!(read(&root, "src/app.py"), APP);
    assert!(!root.join("src/new.py").exists());
    assert!(root.join("README.md").exists());
    // The edits are in the agent log, as calls that changed Ferris IDEA's own records.
    let log = read(&root, ".ferris-idea/agent-log.jsonl");
    assert!(log.contains("change_set_edit"), "{log}");
}

#[tokio::test]
async fn apply_reject_undo_round_trip() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    let id = begin(&mut client, json!({})).await;
    for args in [
        json!({"id": id, "path": "src/app.py", "text": "a = 10\nb = 2\nc = 30\n"}),
        json!({"id": id, "path": "src/new.py", "text": "x = 1\n"}),
        json!({"id": id, "path": "README.md", "delete": true}),
    ] {
        let r = client.call("change_set_edit", args).await;
        assert!(!is_error(&r), "{r}");
    }
    let reject = json_text(
        &client
            .call(
                "change_set_reject",
                json!({"id": id, "hunks": {"src/app.py": [2]}}),
            )
            .await,
    );
    assert_eq!(reject["files"][0]["rejected_hunks"], json!([2]), "{reject}");
    let refused = client
        .call(
            "change_set_apply",
            json!({"id": id, "hunks": {"src/app.py": [2]}}),
        )
        .await;
    assert!(is_error(&refused), "a rejected hunk is never applied");
    let applied = json_text(
        &client
            .call("change_set_apply", json!({"id": id, "dry_run": false}))
            .await,
    );
    assert_eq!(applied["applied"].as_array().unwrap().len(), 3, "{applied}");
    assert_eq!(read(&root, "src/app.py"), "a = 10\nb = 2\nc = 3\n");
    assert_eq!(read(&root, "src/new.py"), "x = 1\n");
    assert!(!root.join("README.md").exists());
    // The local history holds the state before and the labelled state after.
    let history = json_text(
        &client
            .call("local_history", json!({"path": "src/app.py"}))
            .await,
    );
    let label = format!("Change set {id}: Tidy the app");
    assert!(
        history["revisions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["label"] == label.as_str()),
        "{history}"
    );
    let log = read(&root, ".ferris-idea/agent-log.jsonl");
    assert!(
        log.lines()
            .any(|l| l.contains("\"change_set_apply\"") && l.contains("\"written\"")),
        "{log}"
    );
    let status = json_text(&client.call("change_set_status", json!({"id": id})).await);
    assert_eq!(status["counts"]["applied"], 3, "{status}");
    assert!(
        status["files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["matches_written"] == true),
        "{status}"
    );
    let again = client
        .call(
            "change_set_edit",
            json!({"id": id, "path": "src/app.py", "text": "z\n"}),
        )
        .await;
    assert!(is_error(&again), "an applied file takes no more edits");
    // Undo needs each file to hold what the set wrote.
    std::fs::write(root.join("src/new.py"), "x = 2\n").unwrap();
    let dry = json_text(&client.call("change_set_undo", json!({"id": id})).await);
    assert_eq!(dry["conflicts"].as_array().unwrap().len(), 1, "{dry}");
    let refused = client
        .call("change_set_undo", json!({"id": id, "dry_run": false}))
        .await;
    assert!(
        error_message(&refused).starts_with("conflict:"),
        "{refused}"
    );
    assert_eq!(read(&root, "src/app.py"), "a = 10\nb = 2\nc = 3\n");
    std::fs::write(root.join("src/new.py"), "x = 1\n").unwrap();
    let undone = json_text(
        &client
            .call("change_set_undo", json!({"id": id, "dry_run": false}))
            .await,
    );
    assert_eq!(undone["undone"].as_array().unwrap().len(), 3, "{undone}");
    assert_eq!(read(&root, "src/app.py"), APP);
    assert!(!root.join("src/new.py").exists());
    assert_eq!(read(&root, "README.md"), "#");
    let log = read(&root, ".ferris-idea/agent-log.jsonl");
    assert!(log.contains("\"change_set_undo\""), "{log}");
}

#[tokio::test]
async fn conflicts_and_guards() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    let id = begin(&mut client, json!({})).await;
    for args in [
        json!({"id": id, "path": "src/app.py", "old_text": "c = 3", "new_text": "c = 4"}),
        json!({"id": id, "path": "src/other.py", "text": "y = 1\n"}),
    ] {
        let r = client.call("change_set_edit", args).await;
        assert!(!is_error(&r), "{r}");
    }
    // The file changed after the edit was proposed: a conflict, no file of the set written.
    std::fs::write(root.join("src/app.py"), "a = 1\nb = 2\nc = 3\nd = 4\n").unwrap();
    let dry = json_text(&client.call("change_set_apply", json!({"id": id})).await);
    assert_eq!(dry["conflicts"].as_array().unwrap().len(), 1, "{dry}");
    let refused = client
        .call("change_set_apply", json!({"id": id, "dry_run": false}))
        .await;
    assert!(
        error_message(&refused).starts_with("conflict:"),
        "{refused}"
    );
    assert!(error_message(&refused).contains("src/app.py"));
    assert!(!root.join("src/other.py").exists());
    assert_eq!(read(&root, "src/app.py"), "a = 1\nb = 2\nc = 3\nd = 4\n");
    // Paths that leave the workspace or reach Ferris IDEA's or Git's folders are refused.
    for bad in [
        "../outside.py",
        "/etc/hosts",
        ".ferris-idea/agent-log.jsonl",
        ".git/config",
    ] {
        let r = client
            .call(
                "change_set_edit",
                json!({"id": id, "path": bad, "text": "x"}),
            )
            .await;
        assert!(is_error(&r), "{bad}: {r}");
    }
    #[cfg(unix)]
    {
        let outside = root.with_extension("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let r = client
            .call(
                "change_set_edit",
                json!({"id": id, "path": "link/x.py", "text": "x"}),
            )
            .await;
        assert!(is_error(&r), "a link out of the workspace: {r}");
        let _ = std::fs::remove_dir_all(&outside);
    }
    let r = client
        .call("change_set_status", json!({"id": "../../etc/passwd"}))
        .await;
    assert!(is_error(&r));
    // A file whose name commonly holds secrets: proposing needs `secret-read`.
    std::fs::write(root.join(".env"), "TOKEN=1\n").unwrap();
    let refused = client
        .call(
            "change_set_edit",
            json!({"id": id, "path": ".env", "text": "TOKEN=2\n"}),
        )
        .await;
    assert!(
        error_message(&refused).starts_with("withheld:"),
        "{refused}"
    );
    // A set that holds one anyway (proposed by an agent with the right): its diff is withheld
    // and applying it needs `secret-read`.
    let store = ferris_idea_vcs::change_set::Store::of(&root);
    let mut set = store.load(&id).unwrap();
    set.propose(
        ".env",
        Some("TOKEN=1\n".into()),
        ferris_idea_vcs::change_set::Edit::Text("TOKEN=2\n".into()),
    )
    .unwrap();
    store.save(&set).unwrap();
    let diff = json_text(&client.call("change_set_diff", json!({"id": id})).await);
    assert_eq!(diff["withheld"], json!([".env"]), "{diff}");
    assert!(!diff.to_string().contains("TOKEN=2"));
    let refused = client
        .call(
            "change_set_apply",
            json!({"id": id, "hunks": {".env": [1]}, "dry_run": false}),
        )
        .await;
    assert!(
        error_message(&refused).starts_with("withheld:"),
        "{refused}"
    );
    assert_eq!(read(&root, ".env"), "TOKEN=1\n");
}

#[tokio::test]
async fn records_the_worktree() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    let init = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status();
    if !init.is_ok_and(|s| s.success()) {
        eprintln!("git is not available; skipped");
        return;
    }
    let begun = json_text(
        &client
            .call("change_set_begin", json!({"name": "In the main tree"}))
            .await,
    );
    let worktree = &begun["worktree"];
    assert_eq!(worktree["linked"], false, "{begun}");
    assert_eq!(
        worktree["root"].as_str().unwrap(),
        root.canonicalize().unwrap().to_string_lossy()
    );
    assert!(
        begun["notice"]
            .as_str()
            .unwrap()
            .contains("own linked worktree"),
        "{begun}"
    );
    let id = begun["id"].as_str().unwrap();
    let status = json_text(&client.call("change_set_status", json!({"id": id})).await);
    assert_eq!(status["worktree"], *worktree);
}

/// Calls `tool` as an agent without any right.
fn agent_call(root: &std::path::Path, tool: &str, args: Value) -> ferris_idea_mcp::call::Answer {
    let ws = ferris_idea_core::Workspace::open(root).unwrap();
    let server = ferris_idea_mcp::IdeServer::with_permissions(ws, Default::default());
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(ferris_idea_mcp::call::call_once(server, tool, args))
        .unwrap()
}

fn agent_ok(root: &std::path::Path, tool: &str, args: Value) -> Value {
    match agent_call(root, tool, args) {
        ferris_idea_mcp::call::Answer::Ok(v) => v,
        ferris_idea_mcp::call::Answer::ToolError(e) => panic!("{tool}: {e}"),
    }
}

/// SPEC-0340 v3 AK-9: the Change Sets window applies, rejects and undoes through the same tools,
/// as the person at the window.
#[test]
fn the_window_reviews_through_the_same_tools() {
    use ferris_idea_mcp::change_sets_for_window as window;
    let root = std::env::temp_dir().join(format!("ferris-idea-cs-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    let root = root.canonicalize().unwrap();
    let base = "a = 1\nb = 2\nc = 3\nd = 4\ne = 5\n";
    std::fs::write(root.join("src/app.py"), base).unwrap();
    std::fs::write(root.join("notes.txt"), "keep\n").unwrap();
    let begun = agent_ok(
        &root,
        "change_set_begin",
        json!({"name": "Tidy", "agent": "bot"}),
    );
    let id = begun["id"].as_str().unwrap().to_owned();
    agent_ok(
        &root,
        "change_set_edit",
        json!({"id": id, "path": "src/app.py", "text": "a = 10\nb = 2\nc = 3\nd = 4\ne = 50\n"}),
    );
    agent_ok(
        &root,
        "change_set_edit",
        json!({"id": id, "path": "notes.txt", "text": "drop\n"}),
    );
    // The agent itself may not apply: it lacks `write`.
    let refused = agent_call(
        &root,
        "change_set_apply",
        json!({"id": id, "dry_run": false}),
    );
    assert!(
        matches!(&refused, ferris_idea_mcp::call::Answer::ToolError(e) if e.contains("write")),
        "{refused:?}"
    );
    // The window reads the set and its diff.
    let diff = window(&root, None, "change_set_diff", json!({"id": id})).unwrap();
    assert_eq!(
        diff["files"][0]["hunks"].as_array().unwrap().len(),
        2,
        "{diff}"
    );
    // Rejects one file and applies hunk 2 of the other.
    let rejected = window(
        &root,
        None,
        "change_set_reject",
        json!({"id": id, "files": ["notes.txt"]}),
    )
    .unwrap();
    assert_eq!(rejected["files"][0]["status"], "rejected", "{rejected}");
    let applied = window(
        &root,
        None,
        "change_set_apply",
        json!({"id": id, "hunks": {"src/app.py": [2]}, "dry_run": false}),
    )
    .unwrap();
    assert_eq!(applied["applied"], json!(["src/app.py"]), "{applied}");
    assert_eq!(
        read(&root, "src/app.py"),
        "a = 1\nb = 2\nc = 3\nd = 4\ne = 50\n"
    );
    assert_eq!(read(&root, "notes.txt"), "keep\n");
    // The set's events and the agent log name the window.
    let status = window(&root, None, "change_set_status", json!({"id": id})).unwrap();
    let events = status["events"].as_array().unwrap();
    assert!(
        events
            .iter()
            .any(|e| e["action"] == "apply" && e["agent"] == ferris_idea_mcp::WINDOW_CLIENT),
        "{status}"
    );
    let log = read(&root, ".ferris-idea/agent-log.jsonl");
    assert!(log.contains("change_set_apply"), "{log}");
    // Undo restores the base.
    let undone = window(
        &root,
        None,
        "change_set_undo",
        json!({"id": id, "dry_run": false}),
    )
    .unwrap();
    assert_eq!(undone["undone"], json!(["src/app.py"]), "{undone}");
    assert_eq!(read(&root, "src/app.py"), base);
    // Proposing, and every other tool, is not the window's.
    for tool in ["change_set_begin", "change_set_edit", "write_file"] {
        let e = window(&root, None, tool, json!({})).unwrap_err();
        assert!(e.contains("not a tool of the Change Sets window"), "{e}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The files of set `id` by path, from `change_set_status`.
async fn set_files(client: &mut super::protocol::Client, id: &str) -> Value {
    let status = json_text(&client.call("change_set_status", json!({"id": id})).await);
    let mut by_path = serde_json::Map::new();
    for f in status["files"].as_array().unwrap() {
        by_path.insert(f["path"].as_str().unwrap().to_owned(), f.clone());
    }
    Value::Object(by_path)
}

/// SPEC-0340 v5 AK-10: a session that collects records what the text tools write (one file
/// through `write_document`, several through `write_documents`) as applied files of its set,
/// whose diff is against the text before the first write and which undo takes back.
#[tokio::test]
async fn text_tools_are_collected_into_the_session_set() {
    let (mut client, root) = connect_custom(&[], |s, _| s).await;
    // Without collecting, a write leaves no set behind.
    let r = client
        .call(
            "replace_text_in_file",
            json!({"path": "src/app.py", "old_text": "a = 1", "new_text": "a = 0", "dry_run": false}),
        )
        .await;
    assert!(!is_error(&r), "{r}");
    std::fs::write(root.join("src/app.py"), APP).unwrap();
    let list = json_text(&client.call("change_set_status", json!({})).await);
    assert_eq!(list["sets"], json!([]), "{list}");
    assert_eq!(list["collecting"], Value::Null);
    let id = begin(&mut client, json!({"collect": true})).await;
    let list = json_text(&client.call("change_set_status", json!({})).await);
    assert_eq!(list["collecting"], id.as_str(), "{list}");
    // Two writes of one file: one entry, its base the text before the first.
    for (old, new) in [("b = 2", "b = 20"), ("c = 3", "c = 30")] {
        let r = client
            .call(
                "replace_text_in_file",
                json!({"path": "src/app.py", "old_text": old, "new_text": new, "dry_run": false}),
            )
            .await;
        assert!(!is_error(&r), "{r}");
    }
    // A patch of two files goes through `write_documents`.
    std::fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(root.join("b.txt"), "x\ny\n").unwrap();
    let patch = "--- a/a.txt\n+++ b/a.txt\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n--- a/b.txt\n+++ b/b.txt\n@@ -1,2 +1,2 @@\n x\n-y\n+Y\n";
    let r = client
        .call("apply_patch", json!({"patch": patch, "dry_run": false}))
        .await;
    assert!(!is_error(&r), "{r}");
    let files = set_files(&mut client, &id).await;
    assert_eq!(files.as_object().unwrap().len(), 3, "{files}");
    for path in ["src/app.py", "a.txt", "b.txt"] {
        assert_eq!(files[path]["status"], "applied", "{files}");
        assert_eq!(files[path]["matches_written"], true, "{files}");
    }
    assert_eq!(files["src/app.py"]["hunks"], 1, "{files}");
    let diff = json_text(
        &client
            .call("change_set_diff", json!({"id": id, "path": "src/app.py"}))
            .await,
    );
    let hunk = &diff["files"][0]["hunks"][0];
    assert_eq!(hunk["old_lines"], json!(["b = 2", "c = 3"]), "{diff}");
    assert_eq!(hunk["new_lines"], json!(["b = 20", "c = 30"]), "{diff}");
    let status = json_text(&client.call("change_set_status", json!({"id": id})).await);
    let events: Vec<&str> = status["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert!(
        events.contains(&"collect replace_text_in_file"),
        "{events:?}"
    );
    assert!(events.contains(&"collect apply_patch"), "{events:?}");
    // Undo takes every collected file back; the undo itself is not collected.
    let undone = json_text(
        &client
            .call("change_set_undo", json!({"id": id, "dry_run": false}))
            .await,
    );
    assert_eq!(undone["undone"].as_array().unwrap().len(), 3, "{undone}");
    assert_eq!(read(&root, "src/app.py"), APP);
    assert_eq!(read(&root, "a.txt"), "one\ntwo\nthree\n");
    assert_eq!(read(&root, "b.txt"), "x\ny\n");
    let files = set_files(&mut client, &id).await;
    assert!(
        files
            .as_object()
            .unwrap()
            .values()
            .all(|f| f["status"] == "undone"),
        "{files}"
    );
    // Stopped, the session collects no more.
    let stop = json_text(
        &client
            .call("change_set_edit", json!({"id": id, "collect": false}))
            .await,
    );
    assert_eq!(stop["collecting"], Value::Null, "{stop}");
    let r = client
        .call(
            "replace_text_in_file",
            json!({"path": "src/app.py", "old_text": "a = 1", "new_text": "a = 5", "dry_run": false}),
        )
        .await;
    assert!(!is_error(&r), "{r}");
    assert_eq!(
        set_files(&mut client, &id).await["src/app.py"]["status"],
        "undone"
    );
}

/// SPEC-0340 v5 AK-11: creating, renaming and deleting files is collected as new and deleted
/// files and undone; a file whose name commonly holds secrets is never copied into the set.
#[tokio::test]
async fn file_tools_are_collected_and_secret_files_are_not() {
    let (mut client, root) = connect_custom(&[ferris_idea_core::Grant::SecretRead], |s, _| s).await;
    std::fs::write(root.join(".env"), "TOKEN=a\n").unwrap();
    let id = begin(&mut client, json!({"collect": true})).await;
    for (tool, args) in [
        (
            "create_file",
            json!({"dir": "src", "name": "new.py", "text": "x = 1\n", "dry_run": false}),
        ),
        (
            "rename_file",
            json!({"path": "src/app.py", "new_name": "main.py"}),
        ),
        (
            "delete_file",
            json!({"path": "README.md", "dry_run": false}),
        ),
        (
            "replace_text_in_file",
            json!({"path": ".env", "old_text": "a", "new_text": "b", "dry_run": false}),
        ),
    ] {
        let r = client.call(tool, args).await;
        assert!(!is_error(&r), "{tool}: {r}");
    }
    let files = set_files(&mut client, &id).await;
    assert_eq!(files["src/new.py"]["new_file"], true, "{files}");
    assert_eq!(files["src/app.py"]["delete"], true, "{files}");
    assert_eq!(files["src/main.py"]["new_file"], true, "{files}");
    assert_eq!(files["README.md"]["delete"], true, "{files}");
    assert!(files.get(".env").is_none(), "{files}");
    let stored = read(&root, &format!(".ferris-idea/change-sets/{id}.json"));
    assert!(
        !stored.contains("TOKEN="),
        "a secret file's text stays out of the set"
    );
    assert!(
        stored.contains("not collected replace_text_in_file"),
        "{stored}"
    );
    let undone = json_text(
        &client
            .call("change_set_undo", json!({"id": id, "dry_run": false}))
            .await,
    );
    assert_eq!(undone["undone"].as_array().unwrap().len(), 4, "{undone}");
    assert!(!root.join("src/new.py").exists());
    assert!(!root.join("src/main.py").exists());
    assert_eq!(read(&root, "src/app.py"), APP);
    assert_eq!(read(&root, "README.md"), "#");
}
