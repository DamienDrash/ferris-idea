//! `SPEC-0386` behaviour 65 on the real inner backend (AK-22, AK-25, AK-28): what people have typed
//! and not saved is in the workspace when a call reads it, also after the backend crashed, and a
//! program inside that writes the file takes no text from them.

use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_session::{ClientSession, Op, Right};
use serde_json::json;

use crate::workspace_served::{serve, session};
use crate::workspace_start::{WAIT, gateway, setup};

/// How often `query` is found in the workspace; while its backend starts again there is no answer.
fn found(s: &ClientSession, query: &str) -> u64 {
    let since = Instant::now();
    loop {
        match s.call("search.text", json!({ "query": query })) {
            Ok(v) => return v["matches"].as_u64().unwrap(),
            Err(e) => assert!(since.elapsed() < WAIT, "{e}"),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn type_in(s: &mut ClientSession, text: &str) {
    let op = Op {
        at: 0,
        delete: 0,
        insert: text.into(),
    };
    s.edit("a.c", &[op]).unwrap();
    assert!(s.settle(WAIT));
}

#[test]
fn unsaved_text_is_in_the_workspace_also_after_a_crash() {
    let s = setup(&gateway(), None);
    let data = s.dir.path().canonicalize().unwrap().join("data");
    let folder = data.join("projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    let set = serve(&s, &folder);
    let mut ada = session(&set, &folder, "a", Role::Runner);
    let mut ben = session(&set, &folder, "b", Role::Runner);
    ada.open_doc("a.c").unwrap();
    ben.open_doc("a.c").unwrap();
    type_in(&mut ada, "int before;\n");

    s.ask(&[Right::View, Right::Run]);
    s.until("running", |s| *s == State::Running);
    // `run.list` answers only from inside: from here on it is the workspace that searches.
    assert!(ada.call("run.list", json!({})).is_ok());
    assert_eq!(found(&ada, "before"), 1);
    type_in(&mut ben, "int during;\n");
    assert_eq!(found(&ada, "during"), 1, "what somebody else typed");

    let old = s.backend_pids();
    for pid in &old {
        assert!(
            Command::new("kill")
                .args(["-9", pid])
                .status()
                .unwrap()
                .success()
        );
    }
    type_in(&mut ada, "int after;\n");
    let since = Instant::now();
    while s.backend_pids().iter().any(|p| old.contains(p)) || s.backend_pids().is_empty() {
        assert!(since.elapsed() < WAIT, "the backend does not come back");
        std::thread::sleep(Duration::from_millis(50));
    }
    for typed in ["before", "during", "after"] {
        assert_eq!(found(&ben, typed), 1, "{typed}");
    }

    // A program inside writes the file under the open document: their text stays.
    std::fs::write(folder.join("a.c"), "int written;\n").unwrap();
    std::thread::sleep(Duration::from_secs(1));
    ada.pump(Duration::from_millis(100));
    let text = ada.doc("a.c").unwrap().text();
    assert!(text.contains("after") && text.contains("during"), "{text}");
    assert_eq!(found(&ada, "during"), 1);

    assert!(s.project.stop_for("device:a", &[Right::Run]).unwrap());
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
}

/// Behaviour 65: an agent's tool inside changes the text as it is typed, on the server and in the name
/// of the person whose call it is; the file keeps what was saved. Agents have the right to write only
/// once somebody gave it to them in the workspace's own home (`SPEC-0053`, `SPEC-0318` behaviour 29).
#[cfg(feature = "mcp")]
#[test]
fn a_tool_inside_changes_the_unsaved_text_on_the_server() {
    use ferris_idea_core::{GRANT_FILE, Grant, add_grant};
    use ferris_idea_session::ErrorCode;
    let s = setup(&gateway(), None);
    let root = s.dir.path().canonicalize().unwrap();
    let (data, home) = (root.join("data"), root.join("home"));
    let inside = ferris_idea_containers::devcontainer::session::HOME;
    s.engine.run_locally(inside, &home.display().to_string());
    let folder = data.join("projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    let set = serve(&s, &folder);
    let mut ada = session(&set, &folder, "a", Role::Runner);
    let mut ben = session(&set, &folder, "b", Role::Runner);
    ada.open_doc("a.c").unwrap();
    ben.open_doc("a.c").unwrap();
    type_in(&mut ben, "int typed;\n");
    s.ask(&[Right::View, Right::Run]);
    s.until("running", |s| *s == State::Running);
    let replace = |old: &str, new: &str| {
        let arguments = json!({
            "path": "a.c", "old_text": old, "new_text": new, "dry_run": false,
        });
        ada.call(
            "mcp.call",
            json!({"tool": "replace_text_in_file", "arguments": arguments}),
        )
    };
    let e = replace("int typed", "int changed").unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied, "{e}");
    assert!(
        e.message.contains("does not grant agents the `write`"),
        "{e}"
    );
    ben.pump(Duration::from_millis(100));
    assert_eq!(ben.doc("a.c").unwrap().text(), "int typed;\nint one;\n");
    let settings = home.join(".config/ferris-idea");
    std::fs::create_dir_all(&settings).unwrap();
    add_grant(&settings.join(GRANT_FILE), &folder, Grant::Write).unwrap();
    let done = replace("int typed", "int changed").unwrap();
    assert_eq!(done["result"]["applied"], true, "{done}");
    replace("int one", "int two").unwrap();
    let since = Instant::now();
    while ben.doc("a.c").unwrap().text() != "int changed;\nint two;\n" {
        assert!(since.elapsed() < WAIT, "{}", ben.doc("a.c").unwrap().text());
        ben.pump(Duration::from_millis(20));
    }
    let disk = std::fs::read_to_string(folder.join("a.c")).unwrap();
    assert_eq!(disk, "int one;\n");
    assert!(s.project.stop_for("device:a", &[Right::Run]).unwrap());
    s.until("stopped", |s| *s == State::Stopped);
}
