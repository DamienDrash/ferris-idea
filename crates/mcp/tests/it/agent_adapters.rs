//! SPEC-0348 v8 AK-23: `agent_host_adapters` shows each configured agent's adapter record, its
//! declared and denied features, what is effective, its tool kinds and budget, and the problems
//! of the file.

use ferris_idea_core::agent_host::host_file;
use serde_json::json;

use super::protocol::{connect_exact, json_text};

#[tokio::test]
async fn agent_host_adapters_shows_records_limits_and_problems() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    std::fs::write(
        &file,
        "[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\n[agent.adapter]\ndeclares = [\"usage\"]\ndeny = [\"modes\"]\ntool_kinds = [\"read\", \"search\"]\nbudget_micros = 5000\n\n[[agent]]\nid = \"gemini\"\ncommand = \"/opt/bin/gemini\"\nargs = [\"--acp\"]\n",
    )
    .unwrap();
    let view = json_text(&client.call("agent_host_adapters", json!({})).await);
    assert_eq!(view["problems"], json!([]), "{view}");
    let fake = &view["agents"][0];
    assert_eq!(
        fake["record"],
        json!({"kind": "generic", "connection": "acp"})
    );
    assert_eq!(fake["declares"], json!(["usage"]));
    assert_eq!(fake["deny"], json!(["modes"]));
    let effective = fake["effective"].as_array().unwrap();
    assert!(effective.contains(&json!("usage")) && !effective.contains(&json!("modes")));
    assert!(
        !fake["features"]
            .as_array()
            .unwrap()
            .contains(&json!("usage"))
    );
    assert_eq!(fake["tool_kinds"], json!(["read", "search"]));
    assert_eq!(fake["budget_micros"], 5000);
    assert_eq!(fake["hosted"], json!([]));
    let gemini = &view["agents"][1];
    assert_eq!(
        gemini["record"],
        json!({"kind": "gemini", "connection": "native_acp"})
    );
    assert_eq!(gemini["tool_kinds"], json!(null), "every kind: {view}");
    std::fs::write(
        &file,
        "[[agent]]\nid = \"gemini\"\ncommand = \"/opt/bin/gemini\"\n[agent.adapter]\ndeclares = [\"usage\"]\n",
    )
    .unwrap();
    let view = json_text(&client.call("agent_host_adapters", json!({})).await);
    assert!(
        view["problems"][0]
            .as_str()
            .unwrap()
            .contains("record is fixed"),
        "{view}"
    );
    assert_eq!(view["agents"], json!([]));
}

/// SPEC-0348 v9.2 AK-26: `agent_host_start` starts a headless CLI only with its one prompt. On
/// Linux one with `hosts` is refused, since the sandbox cannot enforce them there yet (SPEC-0347
/// behaviour 10); there the one without network runs (SPEC-0348 behaviour 56).
#[tokio::test]
async fn agent_host_start_runs_a_headless_cli_with_its_prompt() {
    use ferris_idea_core::Grant;

    use super::agent_host::{fixture, hostable};
    use super::protocol::{error_message, is_error};

    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(&root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if !git(&["init", "-q"]) {
        eprintln!("git is not available; skipped");
        return;
    }
    std::fs::write(root.join("README"), "one\n").unwrap();
    assert!(git(&["add", "README"]) && git(&["commit", "-q", "-m", "one"]));
    std::fs::write(
        host_file(&root.with_extension("agent-permissions.toml")),
        format!(
            "[[agent]]\nid = \"cli\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n[agent.adapter.headless]\nhosts = [\"listed.example\"]\n\n[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            fixture("core/tests/fixtures/fake-headless-cli.sh"),
            fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();
    let dry = json_text(
        &client
            .call("agent_host_start", json!({"agent": "cli"}))
            .await,
    );
    assert_eq!(dry["protocol"], "headless_cli", "{dry}");
    assert_eq!(dry["hosts"], json!(["listed.example"]));
    assert_eq!(dry["offered"]["mcp_servers"], json!([]));
    assert_eq!(dry["shared_config"], json!(null));
    for args in [
        json!({"agent": "cli", "dry_run": false}),
        json!({"agent": "cli", "dry_run": false, "prompt": ""}),
        json!({"agent": "cli", "dry_run": false, "prompt": "a\u{7}b"}),
        json!({"agent": "fake", "dry_run": false, "prompt": "hello"}),
    ] {
        let refused = client.call("agent_host_start", args.clone()).await;
        assert!(is_error(&refused), "{args}: {refused}");
    }
    let refused = client
        .call("agent_host_start", json!({"agent": "fake", "prompt": "x"}))
        .await;
    assert!(
        error_message(&refused).contains("agent_host_prompt"),
        "{refused}"
    );
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"], json!([]), "nothing ran: {list}");

    if cfg!(target_os = "linux") {
        let refused = client
            .call(
                "agent_host_start",
                json!({"agent": "cli", "dry_run": false, "prompt": "hello there"}),
            )
            .await;
        assert!(is_error(&refused), "{refused}");
        assert!(
            error_message(&refused).contains(
                "agent `cli` is not started: the sandbox refused it: a policy with hosts cannot \
                 be enforced on Linux in this version (SPEC-0347 behaviour 10)"
            ),
            "{refused}"
        );
        let list = json_text(&client.call("agent_host_list", json!({})).await);
        assert_eq!(list["hosted"], json!([]), "nothing is hosted: {list}");
        // From here on the same headless CLI without `hosts`, so without network.
        std::fs::write(
            host_file(&root.with_extension("agent-permissions.toml")),
            format!(
                "[[agent]]\nid = \"cli\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n[agent.adapter.headless]\n",
                fixture("core/tests/fixtures/fake-headless-cli.sh")
            ),
        )
        .unwrap();
    }
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "cli", "dry_run": false, "prompt": "hello there"}),
            )
            .await,
    );
    let hosted = &started["hosted"];
    assert_eq!(hosted["state"], "done", "{started}");
    assert_eq!(
        hosted["conductor"], "mcp:test",
        "the caller is its conductor"
    );
    let id = hosted["id"].as_str().unwrap();
    let read = json_text(&client.call("agent_host_read", json!({"id": id})).await);
    let texts: Vec<&str> = read["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["text"].as_str())
        .collect();
    assert!(texts.contains(&"prompt: hello there"), "{read}");
}

/// SPEC-0348 v9.6 AK-30: `agent_host_adapters` names the budget across agents and its sums.
#[tokio::test]
async fn agent_host_adapters_names_the_budget_across_agents() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    // With a cap set before the host kept any sums, the lost sums count as the cap (v9.7).
    std::fs::write(&file, "[budget]\ntotal_micros = 9000\n").unwrap();
    let view = json_text(&client.call("agent_host_adapters", json!({})).await);
    assert!(
        view["budget"]["problem"]
            .as_str()
            .is_some_and(|p| p.contains("is missing")),
        "{view}"
    );
    // The person's file without a cap makes the sums file; then the cap counts from 0.
    std::fs::write(&file, "max_agents = 2\n").unwrap();
    json_text(&client.call("agent_host_adapters", json!({})).await);
    std::fs::write(&file, "[budget]\ntotal_micros = 9000\n").unwrap();
    let view = json_text(&client.call("agent_host_adapters", json!({})).await);
    assert_eq!(
        view["budget"],
        json!({"total_micros": 9000, "spent_micros": 0, "conductors": {}}),
        "{view}"
    );
    std::fs::write(&file, "[budget]\ntotal_micros = 0\n").unwrap();
    let view = json_text(&client.call("agent_host_adapters", json!({})).await);
    assert!(
        view["problems"][0]
            .as_str()
            .unwrap()
            .contains("budget.total_micros must be 1 to"),
        "{view}"
    );
    assert_eq!(
        view["budget"]["total_micros"], 9000,
        "a broken file keeps it"
    );
}
