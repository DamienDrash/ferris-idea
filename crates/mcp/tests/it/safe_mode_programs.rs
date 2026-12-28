//! SPEC-0278 v11 behaviour 5d, AK-18: in a project that is not trusted no MCP tool starts a
//! program for an agent, whatever rights it has.

use ferris_idea_core::Grant;
use ferris_idea_core::trust::{TrustKind, TrustSettings, add_location};
use serde_json::json;

use super::protocol::{connect_custom, error_message, is_error, json_text};

const RIGHTS: [Grant; 3] = [Grant::Run, Grant::Debug, Grant::Ssh];

#[tokio::test]
async fn no_tool_starts_a_program_in_an_untrusted_project() {
    let folder = std::env::temp_dir().join(format!("ferris-idea-programs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("trusted-projects.toml");
    let settings = TrustSettings::with_file(&file);
    // Settings of its own, never the user's.
    let own = folder.join("ide.toml");
    let no_engine = ferris_idea_containers::DockerHost::Unix(folder.join("none.sock"));
    let (mut client, root) = connect_custom(&RIGHTS, move |s, _| {
        s.with_trust(settings)
            .with_ide_settings_file(own)
            .with_containers(Some(no_engine), None)
    })
    .await;
    // Every host, engine and cluster is one that does not exist: a tool that went on would fail
    // with another message.
    let calls = [
        ("run_command", json!({"command": ["touch", "made.txt"]})),
        ("terminal_command", json!({"command": "touch made.txt"})),
        (
            "docker_exec",
            json!({"container": "none", "command": ["true"]}),
        ),
        (
            "docker_container",
            json!({"container": "none", "action": "start"}),
        ),
        (
            "docker_container",
            json!({"container": "none", "action": "read_file", "path": "/a"}),
        ),
        (
            "kubernetes_exec",
            json!({"kind": "pod", "name": "none", "command": ["true"], "context": "none"}),
        ),
        (
            "kubernetes_debug",
            json!({"pod": "none", "command": ["true"], "context": "none"}),
        ),
        (
            "kubernetes_workload",
            json!({"action": "restart", "kind": "deployment", "name": "none", "context": "none"}),
        ),
        (
            "kubernetes_port_forward",
            json!({"action": "start", "kind": "pod", "name": "none", "remote_port": 80, "context": "none"}),
        ),
        (
            "remote_exec",
            json!({"host": "none.invalid", "command": ["true"]}),
        ),
        ("set_ide_settings", json!({"shell": "/bin/sh"})),
    ];
    for (tool, arguments) in &calls {
        let mut arguments = arguments.clone();
        arguments["dry_run"] = json!(false);
        let said = client.call(tool, arguments).await;
        assert!(is_error(&said), "{tool}: {said}");
        let why = error_message(&said);
        assert!(why.starts_with("Safe mode:"), "{tool}: {why}");
    }
    assert!(!root.join("made.txt").exists());

    let saved = std::fs::read_to_string(folder.join("ide.toml")).unwrap_or_default();
    assert!(!saved.contains("/bin/sh"), "{saved}");

    // What only shows, and settings that start nothing, stay as they were.
    let shown = json_text(
        &client
            .call("terminal_command", json!({"command": "touch made.txt"}))
            .await,
    );
    assert_eq!(shown["dry_run"], true, "{shown}");
    let set = client
        .call(
            "set_ide_settings",
            json!({"font_size": 15, "dry_run": false}),
        )
        .await;
    assert!(!is_error(&set), "{set}");

    // Trusted, the command runs.
    add_location(&file, &root, TrustKind::Project).unwrap();
    let ran = json_text(
        &client
            .call(
                "terminal_command",
                json!({"command": "touch made.txt", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(ran["exit_code"], 0, "{ran}");
    assert!(root.join("made.txt").exists());
    let _ = std::fs::remove_dir_all(&folder);
}
