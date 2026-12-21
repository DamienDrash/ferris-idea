//! SPEC-0367 AK-3 and AK-4: the person's emergency stop and the rate limit at the MCP server —
//! while the stop holds, a call that would change something is refused before it runs and its
//! line in the agent log says `refused`, dry runs and reading still answer, and after the person
//! lifts it the change is made; a client over its limit of changing calls is refused and logged,
//! another client is not.

use std::time::Duration;

use ferris_idea_core::Grant;
use ferris_idea_core::agent_stop;
use serde_json::{Value, json};

use super::protocol::{connect_exact, error_message, is_error, json_text};

fn create(name: &str, dry_run: bool) -> Value {
    json!({"dir": "", "name": name, "text": "x\n", "dry_run": dry_run})
}

/// The agent log's lines of `tool`.
fn logged(root: &std::path::Path, tool: &str) -> Vec<Value> {
    std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["tool"] == tool)
        .collect()
}

#[tokio::test]
async fn the_emergency_stop_refuses_changes_until_the_person_lifts_it() {
    let (mut client, root) = connect_exact(&[Grant::Write], |s, _| s).await;
    let grant = root.with_extension("agent-permissions.toml");
    std::fs::write(root.join("r.txt"), "read me\n").unwrap();
    agent_stop::set(&grant, "window", 1_795_000_000).unwrap();

    let r = client.call("create_file", create("a.txt", false)).await;
    assert!(is_error(&r), "{r}");
    assert!(
        error_message(&r).starts_with("refused: emergency_stop: the person stopped all agents"),
        "{r}"
    );
    assert!(!root.join("a.txt").exists());
    let dry = json_text(&client.call("create_file", create("a.txt", true)).await);
    assert_eq!(dry["dry_run"], true, "a dry run still answers: {dry}");
    let r = client.call("read_file", json!({"path": "r.txt"})).await;
    assert!(!is_error(&r), "reading still answers: {r}");
    let lines = logged(&root, "create_file");
    assert_eq!(lines[0]["result"], "refused", "{lines:?}");

    agent_stop::lift(&grant, "window", 1_795_000_060).unwrap();
    let r = client.call("create_file", create("a.txt", false)).await;
    assert!(!is_error(&r), "{r}");
    assert!(root.join("a.txt").exists());
}

#[tokio::test]
async fn a_client_over_its_limit_of_changes_is_refused() {
    let (mut client, root) = connect_exact(&[Grant::Write], |s, _| {
        s.with_change_rate(2, Duration::from_secs(60))
    })
    .await;
    for name in ["a.txt", "b.txt"] {
        let r = client.call("create_file", create(name, false)).await;
        assert!(!is_error(&r), "{r}");
    }
    // Dry runs do not count and are not refused.
    let r = client.call("create_file", create("c.txt", true)).await;
    assert!(!is_error(&r), "{r}");
    let r = client.call("create_file", create("c.txt", false)).await;
    assert!(
        error_message(&r).contains("refused: rate_limit: ")
            && error_message(&r).contains("made 2 calls that change something in the last 60 s"),
        "{r}"
    );
    assert!(!root.join("c.txt").exists());
    let lines = logged(&root, "create_file");
    assert_eq!(
        lines
            .iter()
            .map(|l| l["result"].clone())
            .collect::<Vec<_>>(),
        [json!("ok"), json!("ok"), json!("ok"), json!("refused")],
        "{lines:?}"
    );
}

/// SPEC-0367 v2 AK-8: the person's `[control] changes_per_minute` limits each client, and
/// `agent_limits` shows it with the clients near it, the stop and the budget, also while the stop
/// holds; it needs no right.
#[tokio::test]
async fn the_persons_limit_holds_and_agent_limits_shows_every_limit() {
    let (mut client, root) = connect_exact(&[Grant::Write], |s, _| s).await;
    let grant = root.with_extension("agent-permissions.toml");
    std::fs::write(
        ferris_idea_core::agent_host::host_file(&grant),
        "[control]\nchanges_per_minute = 1\n[budget]\nsession_files = 7\n",
    )
    .unwrap();
    let r = client.call("create_file", create("a.txt", false)).await;
    assert!(!is_error(&r), "{r}");
    let r = client.call("create_file", create("b.txt", false)).await;
    assert!(error_message(&r).contains("refused: rate_limit: "), "{r}");
    assert!(!root.join("b.txt").exists());

    agent_stop::set(&grant, "window", 1_795_000_000).unwrap();
    let v = json_text(&client.call("agent_limits", json!({})).await);
    assert_eq!(v["emergency_stop"]["holds"], true, "{v}");
    assert_eq!(v["rate_limit"]["changes_per_minute"], 1, "{v}");
    assert_eq!(
        v["rate_limit"]["clients_near_limit"][0]["changes_last_minute"], 1,
        "{v}"
    );
    assert_eq!(v["budget"]["session_files"], 7, "{v}");
}
