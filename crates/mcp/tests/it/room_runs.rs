//! SPEC-0323 v11 AK-45 (tool part): `room_runs` against a real session: listing reads without any
//! right, stopping needs the user-granted `run` right and names it.

use serde_json::json;

use super::protocol::{connect_exact, error_message, is_error, json_text};

#[tokio::test(flavor = "multi_thread")]
async fn room_runs_lists_freely_and_stop_needs_run() {
    use ferris_idea_remote::{LiveProject, Timing, inprocess::InProcessProject};
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-mcp-room-runs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let folder = dir.join("project").display().to_string();
    let setup: ferris_idea_remote::inprocess::Setup = std::sync::Arc::new(|b| {
        ferris_idea_session::room::bind(b, ferris_idea_session::room::RoomConfig::default());
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                shell: Some("/bin/sh".into()),
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let project = InProcessProject::open_with(
        "room-runs-host",
        &dir.join("project"),
        &dir.join("state"),
        std::time::Duration::from_secs(600),
        None,
        std::time::Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(project), Timing::default());
    live.publish();
    live.call("room.create", json!({"name": "demo"})).unwrap();
    let term = live.call("term.open", json!({})).unwrap();
    let id = term["term"].as_str().unwrap().to_owned();
    live.call("term.share", json!({"term": id, "mode": "read"}))
        .unwrap();
    let args = json!({"host": "room-runs-host", "folder": folder});

    let (mut reader, _r) = connect_exact(&[], |s, _| s).await;
    let list = json_text(&reader.call("room_runs", args.clone()).await);
    assert_eq!(list["runs"], json!([]), "{list}");
    assert_eq!(list["terminals"][0]["term"], id.as_str(), "{list}");
    assert_eq!(list["terminals"][0]["mode"], "read", "{list}");
    let mut stop = args.clone();
    stop["action"] = json!("stop");
    stop["run"] = json!("r1");
    let refused = reader.call("room_runs", stop.clone()).await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("run"), "{refused}");
    let mut odd = args.clone();
    odd["action"] = json!("start");
    assert!(is_error(&reader.call("room_runs", odd).await));

    // With `run`: the session answers; there is no run r1.
    let (mut runner, _w) = connect_exact(&[ferris_idea_core::Grant::Run], |s, _| s).await;
    let missing = runner.call("room_runs", stop).await;
    assert!(is_error(&missing), "{missing}");
    assert!(error_message(&missing).contains("r1"), "{missing}");
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    let _ = std::fs::remove_dir_all(&dir);
}
