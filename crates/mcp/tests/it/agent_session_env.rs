//! SPEC-0365 AK-9 (v3): `agent_session_env` lists a running hosted agent's runtime folder and
//! throwaway test database, and puts the database back to its seed only with the `agents` right.

use ferris_idea_core::Grant;
use ferris_idea_core::agent_host::host_file;
use serde_json::json;

use super::agent_host::{fixture, hostable};
use super::protocol::{connect_exact, error_message, json_text};

const SEED: &[u8] = b"SQLite format 3\0seed-over-mcp";

/// Writes `agent-host.toml` beside the test's grant file, outside the workspace, and the seed.
fn configure(root: &std::path::Path) {
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    std::fs::write(
        file,
        format!(
            "[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\nworktree = false\n",
            fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(root.join(".ferris-idea/test-database.sqlite"), SEED).unwrap();
}

#[tokio::test]
async fn agent_session_env_lists_and_resets_the_test_database() {
    // Without the `agents` right a real reset is refused, naming the right.
    let (mut reader, _) = connect_exact(&[], |s, _| s).await;
    let listed = json_text(&reader.call("agent_session_env", json!({})).await);
    assert_eq!(listed["sessions"], json!([]), "{listed}");
    let refused = reader
        .call(
            "agent_session_env",
            json!({"id": "fake-1", "reset_database": true, "dry_run": false}),
        )
        .await;
    assert!(
        error_message(&refused).starts_with("not granted:"),
        "{refused}"
    );
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    configure(&root);
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let wrote = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "db-write", "wait_seconds": 10}),
            )
            .await,
    );
    assert_eq!(wrote["hosted"]["state"], "idle", "{wrote}");

    let listed = json_text(&client.call("agent_session_env", json!({})).await);
    let session = &listed["sessions"][0];
    assert_eq!(session["id"], id.as_str(), "{listed}");
    assert_eq!(session["env"]["seed"], ".ferris-idea/test-database.sqlite");
    let changed = SEED.len() + "changed".len();
    assert_eq!(session["database_bytes"], changed, "{listed}");
    let runtime = session["env"]["runtime"].as_str().unwrap();
    let database = session["env"]["database"].as_str().unwrap().to_owned();
    assert!(database.starts_with(runtime), "{listed}");
    assert_eq!(
        session["env"]["target"],
        format!("{runtime}/target"),
        "{listed}"
    );

    // A dry run changes nothing; the real reset puts the seed back.
    let dry = json_text(
        &client
            .call(
                "agent_session_env",
                json!({"id": id, "reset_database": true}),
            )
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(std::fs::metadata(&database).unwrap().len(), changed as u64);
    let reset = json_text(
        &client
            .call(
                "agent_session_env",
                json!({"id": id, "reset_database": true, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(reset["reset"]["database_bytes"], SEED.len(), "{reset}");
    assert_eq!(std::fs::read(&database).unwrap(), SEED);
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(log.contains("\"reset_database\""), "{log}");

    let unknown = client
        .call("agent_session_env", json!({"id": "nobody-9"}))
        .await;
    assert!(
        error_message(&unknown).contains("no hosted agent"),
        "{unknown}"
    );
    client.call("agent_host_stop", json!({"id": id})).await;
}
