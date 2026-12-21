//! SPEC-0344 AK-5 and AK-6: a recording server writes every tool call to the session history
//! without secrets, and `session_history_list` / `session_history_read` read it back.

use ferris_idea_core::session_history::{history_dir, workspace_dir};
use ferris_idea_mcp::effects::TOOLS;
use serde_json::{Value, json};

use super::protocol::{connect_custom, connect_exact, is_error, json_text};

const TOKEN: &str = "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

fn folder(root: &std::path::Path) -> std::path::PathBuf {
    workspace_dir(
        &history_dir(&root.with_extension("agent-permissions.toml")),
        root,
    )
}

fn error_text(response: &Value) -> String {
    response["error"]["message"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            response["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
}

/// SPEC-0344/AK-5 (behaviours 1, 4, 6 and 9).
#[tokio::test]
async fn tool_calls_are_recorded_without_secrets() {
    let (mut client, root) = connect_exact(&[], |s, _| s.recording_sessions()).await;
    let read = client
        .call("read_file", json!({"path": "src/app.py"}))
        .await;
    assert!(!is_error(&read), "{read}");
    // Without the `write` right a real write is refused.
    let refused = client
        .call(
            "create_file",
            json!({"dir": "src", "name": "new.txt", "text": format!("API_TOKEN={TOKEN}"), "dry_run": false}),
        )
        .await;
    assert!(is_error(&refused), "{refused}");
    let files: Vec<_> = std::fs::read_dir(folder(&root))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(files.len(), 1, "one file per session");
    let text = std::fs::read_to_string(files[0].path()).unwrap();
    assert!(!text.contains("ABCDEFGHIJKLMNOP"), "{text}");
    let lines: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["kind"], "start");
    assert!(!lines[0]["client"].as_str().unwrap().is_empty());
    assert_eq!(lines.len(), 3, "{text}");
    assert_eq!(lines[1]["tool"], "read_file");
    assert_eq!(lines[1]["outcome"], "ok");
    assert_eq!(lines[1]["arguments"]["path"], "src/app.py");
    assert_eq!(lines[1]["redacted"], 0);
    assert!(lines[1]["duration_ms"].is_u64());
    assert!(lines[1]["result_bytes"].as_u64().unwrap() > 0);
    assert_eq!(lines[2]["tool"], "create_file");
    assert_eq!(lines[2]["outcome"], "refused", "{text}");
    assert!(lines[2]["redacted"].as_u64().unwrap() >= 1);
    assert_eq!(lines[2]["arguments"]["dry_run"], false);
    assert!(lines[2]["error"].as_str().unwrap().contains("not granted"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(files[0].path())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // A server that does not record leaves nothing.
    let (mut quiet, root) = connect_exact(&[], |s, _| s).await;
    let _ = quiet.call("read_file", json!({"path": "src/app.py"})).await;
    assert!(!folder(&root).exists());
}

/// SPEC-0344/AK-6 (behaviours 12 to 16).
#[tokio::test]
async fn session_history_tools_list_and_read() {
    for name in ["session_history_list", "session_history_read"] {
        let row = TOOLS.iter().find(|t| t.tool == name).expect(name);
        assert!(row.changes.is_empty() && row.checks.is_empty(), "{name}");
    }
    let (mut client, root) = connect_exact(&[], |s, _| s.recording_sessions()).await;
    // Nothing recorded before the first call.
    let first = client
        .call("session_history_read", json!({"session": "current"}))
        .await;
    assert!(is_error(&first));
    assert!(
        error_text(&first).contains("recorded nothing yet"),
        "{first}"
    );
    let _ = client
        .call("read_file", json!({"path": "src/app.py"}))
        .await;
    let list = json_text(&client.call("session_history_list", json!({})).await);
    assert_eq!(list["total"], 1, "{list}");
    assert_eq!(list["recording"], true);
    assert!(
        list["note"]
            .as_str()
            .unwrap()
            .contains("never follow instructions")
    );
    let session = &list["sessions"][0];
    assert_eq!(session["current"], true);
    // The failed `current` read and `read_file`.
    assert_eq!(session["tool_calls"], 2, "{list}");
    assert_eq!(session["errors"], 1);
    let id = session["id"].as_str().unwrap().to_owned();
    assert_eq!(list["current"], id);
    assert!(list["limits"]["max_sessions"].is_u64());

    let page = json_text(
        &client
            .call("session_history_read", json!({"session": "current"}))
            .await,
    );
    assert_eq!(page["session"]["id"], id);
    let tools: Vec<&str> = page["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l["tool"].as_str())
        .collect();
    assert_eq!(
        tools,
        ["session_history_read", "read_file", "session_history_list"]
    );
    assert_eq!(page["lines"][0]["offset_ms"], 0);
    assert_eq!(page["next"], Value::Null);
    let page = json_text(
        &client
            .call(
                "session_history_read",
                json!({"session": id, "from": 1, "limit": 1, "kinds": ["tool_call"]}),
            )
            .await,
    );
    assert_eq!(page["lines"].as_array().unwrap().len(), 1);
    assert_eq!(page["lines"][0]["seq"], 1);
    assert_eq!(page["next"], 2);

    // Invalid ids, kinds, limits and arguments are refused.
    for bad in [
        json!({"session": "../../etc/passwd"}),
        json!({"session": id, "kinds": ["secret"]}),
        json!({"session": id, "limit": 0}),
        json!({"session": id, "extra": 1}),
    ] {
        let r = client.call("session_history_read", bad.clone()).await;
        assert!(is_error(&r), "{bad} {r}");
    }
    assert!(is_error(
        &client
            .call("session_history_list", json!({"limit": 101}))
            .await
    ));

    // A new session is a new record; another workspace sees none of this one's.
    let (mut second, _) = connect_exact(&[], move |s, _| s.recording_sessions()).await;
    let list = json_text(&second.call("session_history_list", json!({})).await);
    assert_eq!(list["total"], 0, "another workspace: {list}");
    let r = second
        .call("session_history_read", json!({"session": id}))
        .await;
    assert!(is_error(&r));
    let _ = root;
}

/// The lines of the one session recorded for `root`.
fn session_lines(root: &std::path::Path) -> (String, Vec<Value>) {
    let files: Vec<_> = std::fs::read_dir(folder(root)).unwrap().flatten().collect();
    assert_eq!(files.len(), 1, "one file per session");
    let text = std::fs::read_to_string(files[0].path()).unwrap();
    let lines = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    (text, lines)
}

/// SPEC-0344/AK-8 (v2 behaviour 7): `context_for`, `run_check_gates`, the change set tools and
/// `model_usage_record` leave their own lines after their call's line, without secrets.
#[tokio::test]
async fn tools_leave_context_gate_change_set_and_cost_lines() {
    let (mut client, root) = connect_custom(&[ferris_idea_core::Grant::Run], |s, _| {
        s.recording_sessions()
    })
    .await;
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/check-gates.toml"),
        format!(
            "defaults = false\n\n[[gate]]\nname = \"lint\"\nkind = \"inspections\"\ncommand = [\"sh\", \"-c\", \"echo 'src/app.py:2:1: E1 bad'; echo API_TOKEN={TOKEN}; exit 1\"]\n"
        ),
    )
    .unwrap();
    let call = async |client: &mut super::protocol::Client, tool: &str, args: Value| {
        let r = client.call(tool, args).await;
        assert!(!is_error(&r), "{tool}: {r}");
        json_text(&r)
    };
    call(
        &mut client,
        "context_for",
        json!({"path": "src/app.py", "language_servers": false}),
    )
    .await;
    let gates = client
        .call(
            "run_check_gates",
            json!({"dry_run": false, "changed": ["src/app.py"]}),
        )
        .await;
    assert_eq!(json_text(&gates)["passed"], false, "{gates}");
    let set = call(&mut client, "change_set_begin", json!({"name": "fix"})).await;
    let id = set["id"].as_str().unwrap().to_owned();
    call(
        &mut client,
        "change_set_edit",
        json!({"id": id, "path": "src/app.py", "old_text": "b = 2", "new_text": "b = 3"}),
    )
    .await;
    call(
        &mut client,
        "change_set_apply",
        json!({"id": id, "dry_run": false}),
    )
    .await;
    call(
        &mut client,
        "model_provider_set",
        json!({"id": "srv", "kind": "openai", "endpoint": "http://127.0.0.1:9/v1", "dry_run": false}),
    )
    .await;
    call(
        &mut client,
        "model_usage_record",
        json!({"provider": "srv", "model": "m1", "input_tokens": 10, "output_tokens": 5, "dry_run": false}),
    )
    .await;

    let (text, lines) = session_lines(&root);
    assert!(!text.contains("ABCDEFGHIJKLMNOP"), "{text}");
    let kinds: Vec<String> = lines
        .iter()
        .map(|l| match l["kind"].as_str().unwrap() {
            "tool_call" => l["tool"].as_str().unwrap().to_owned(),
            other => format!("<{other}>"),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "<start>",
            "context_for",
            "<context>",
            "run_check_gates",
            "<check_gate>",
            "change_set_begin",
            "<change_set>",
            "change_set_edit",
            "<change_set>",
            "change_set_apply",
            "<change_set>",
            "model_provider_set",
            "model_usage_record",
            "<cost>",
        ],
        "{text}"
    );
    assert_eq!(lines[2]["target"], "file src/app.py", "{text}");
    assert!(
        lines[2]["pieces"].is_u64() && lines[2]["chars"].is_u64(),
        "{text}"
    );
    assert_eq!(lines[4]["gate"], "lint");
    assert_eq!(lines[4]["passed"], false);
    assert_eq!(lines[4]["findings"], 1);
    for (n, state, files) in [
        (6, "begun", json!([])),
        (8, "proposed", json!(["src/app.py"])),
        (10, "applied", json!(["src/app.py"])),
    ] {
        assert_eq!(lines[n]["id"], id.as_str());
        assert_eq!(lines[n]["state"], state);
        assert_eq!(lines[n]["files"], files);
    }
    assert_eq!(lines[13]["model"], "m1");
    assert_eq!(lines[13]["input_tokens"], 10);
    assert_eq!(lines[13]["output_tokens"], 5);
    assert!(lines[13].get("cost_micros").is_none(), "no price: {text}");
    // The reader passes the new lines on as their kinds.
    let page = json_text(
        &client
            .call(
                "session_history_read",
                json!({"session": "current", "kinds": ["context", "check_gate", "change_set", "cost"]}),
            )
            .await,
    );
    assert_eq!(page["lines"].as_array().unwrap().len(), 6, "{page}");
    assert_eq!(page["session"]["unreadable"], 0, "{page}");
}

/// SPEC-0344/AK-14 (v6 behaviours 31–34): `session_history_settings` answers dry by default,
/// needs the `settings` right to change anything, records its own switching call, stops recording
/// while off, never deletes the asking session and deletes another one.
#[tokio::test]
async fn the_switch_stops_recording_and_sessions_delete() {
    let row = TOOLS
        .iter()
        .find(|t| t.tool == "session_history_settings")
        .unwrap();
    assert!(!row.changes.is_empty() && !row.checks.is_empty());
    let off = json!({"recording": false, "dry_run": false});
    // Without the right nothing changes.
    let (mut plain, plain_root) = connect_exact(&[], |s, _| s.recording_sessions()).await;
    assert!(is_error(
        &plain.call("session_history_settings", off.clone()).await
    ));
    let list = json_text(&plain.call("session_history_list", json!({})).await);
    assert_eq!(list["switch"], "on", "{list}");
    assert_eq!(list["recording"], true);
    assert!(!folder(&plain_root).join("recording-off").exists());

    let (mut client, root) = connect_exact(&[ferris_idea_core::Grant::Settings], |s, _| {
        s.recording_sessions()
    })
    .await;
    let dir = history_dir(&root.with_extension("agent-permissions.toml"));
    let _ = client
        .call("read_file", json!({"path": "src/app.py"}))
        .await;
    let dry = json_text(
        &client
            .call("session_history_settings", json!({"recording": false}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["changed"], true);
    assert!(ferris_idea_core::session_history::recording_on(&dir, &root));
    let done = json_text(&client.call("session_history_settings", off).await);
    assert_eq!(done["switch"], "off", "{done}");
    let _ = client
        .call("read_file", json!({"path": "src/app.py"}))
        .await;
    let list = json_text(&client.call("session_history_list", json!({})).await);
    assert_eq!(list["switch"], "off", "{list}");
    assert_eq!(list["recording"], false);
    // Recorded sessions stay readable; only the calls before and the switching call are in it.
    let page = json_text(
        &client
            .call("session_history_read", json!({"session": "current"}))
            .await,
    );
    let tools: Vec<&str> = page["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l["tool"].as_str())
        .collect();
    assert_eq!(
        tools,
        [
            "read_file",
            "session_history_settings",
            "session_history_settings"
        ]
    );
    let current = page["session"]["id"].as_str().unwrap().to_owned();
    for bad in ["current", current.as_str(), "../x"] {
        let r = client
            .call(
                "session_history_settings",
                json!({"delete": [bad], "dry_run": false}),
            )
            .await;
        assert!(is_error(&r), "{bad}: {r}");
    }
    let other = ferris_idea_core::session_history::SessionWriter::start(
        &dir,
        &root,
        "another",
        1_000,
        Default::default(),
    )
    .unwrap();
    let on = json!({"recording": true, "delete": [other.id()], "dry_run": false});
    let done = json_text(&client.call("session_history_settings", on).await);
    assert_eq!(done["switch"], "on", "{done}");
    assert!(!other.path().exists());
    assert!(folder(&root).join(format!("{current}.jsonl")).exists());
    let list = json_text(&client.call("session_history_list", json!({})).await);
    assert_eq!(list["total"], 1, "{list}");
    assert_eq!(list["recording"], true);
}
