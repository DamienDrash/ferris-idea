//! SPEC-0361 v2 AK-12: `capabilities.*` on the real `ferris-idea-serve --stdio` process: the
//! registry listed and called by capability id, an old id with its notice, a tool name and an
//! unknown id refused.

use std::process::{Command, Stdio};
use std::sync::Arc;

use ferris_idea_session::{ClientSession, ErrorCode, Transport};
use serde_json::json;

#[test]
fn serve_lists_and_calls_capabilities_by_id() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    let state = dir.path().join("state");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    let project = project.canonicalize().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .args(["serve", "--stdio", "--state-dir"])
        .arg(&state)
        .arg(&project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("ferris-idea-serve starts");
    let transport = Transport {
        reader: Box::new(child.stdout.take().unwrap()),
        writer: Box::new(child.stdin.take().unwrap()),
        closer: Arc::new(|| {}),
    };
    let session = ClientSession::open(transport, &project.display().to_string(), "t", "h", None)
        .expect("session opens");

    let git = session
        .call("capabilities.list", json!({"domain": "git"}))
        .unwrap();
    let ids: Vec<&str> = git["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    assert!(ids.contains(&"git.status"), "{ids:?}");
    assert!(ids.iter().all(|id| id.starts_with("git.")), "{ids:?}");
    assert!(
        session
            .call("capabilities.list", json!({"domain": "nowhere"}))
            .is_err()
    );

    let info = session
        .call("capabilities.call", json!({"id": "workspace.info"}))
        .unwrap();
    assert_eq!(info["id"], "workspace.info");
    assert_eq!(info["tool"], "workspace_info");
    assert!(info["version"].is_string());
    assert!(info.get("deprecated").is_none());
    assert_eq!(info["result"]["files"], 1, "{info}");

    let old = session
        .call(
            "capabilities.call",
            json!({"id": "workspace.workspace_info", "arguments": {}}),
        )
        .unwrap();
    assert_eq!(old["id"], "workspace.info");
    assert_eq!(old["result"], info["result"]);
    assert_eq!(old["deprecated"]["id"], "workspace.workspace_info");
    assert_eq!(old["deprecated"]["use"], "workspace.info");

    for name in ["workspace_info", "no.such"] {
        let refused = session
            .call("capabilities.call", json!({"id": name}))
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::NotFound, "{name}: {refused:?}");
    }
    let _ = child.kill();
    let _ = child.wait();
}
