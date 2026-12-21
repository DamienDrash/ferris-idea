//! SPEC-0349 v2.2 AK-1b: `ferris-idea mcp <folder> --hosted`, the server the host offers a hosted
//! agent, refuses `agent_host_start` with the reason of behaviour 3a and logs the refusal, while
//! its other tools still answer; the same configuration starts the agent through a server without
//! the argument. The fake ACP agent of SPEC-0348 (a shell script): no model, no network.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

fn send(stdin: &mut impl Write, message: Value) {
    writeln!(stdin, "{message}").unwrap();
    stdin.flush().unwrap();
}

fn response(lines: &mut impl Iterator<Item = std::io::Result<String>>, id: u64) -> Value {
    for line in lines {
        let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if message["id"] == id {
            return message;
        }
    }
    panic!("no response {id}");
}

/// Starts the fake agent through `ferris-idea mcp <project> [args]`; answers the call's response.
fn start_through(project: &Path, config: &Path, args: &[&str]) -> (Value, Value) {
    let mut mcp = Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .arg("mcp")
        .arg(project)
        .args(args)
        .env("FERRIS_IDEA_CONFIG_DIR", config)
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = mcp.stdin.take().unwrap();
    let mut lines = BufReader::new(mcp.stdout.take().unwrap()).lines();
    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "inner", "version": "0"}}}),
    );
    response(&mut lines, 1);
    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "agent_host_start", "arguments": {"agent": "fake", "dry_run": false}}}),
    );
    let started = response(&mut lines, 2);
    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "agent_host_list", "arguments": {}}}),
    );
    let listed = response(&mut lines, 3);
    drop(stdin);
    let _ = mcp.wait();
    (started, listed)
}

#[cfg(unix)]
#[test]
fn a_server_for_a_hosted_agent_starts_no_agent() {
    let base = std::env::temp_dir().join(format!("idc-hosted-server-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (project, config) = (base.join("project"), base.join("config"));
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let project = project.canonicalize().unwrap();
    let fake = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/fixtures/fake-acp-agent.sh")
        .canonicalize()
        .unwrap();
    std::fs::write(
        config.join("agent-permissions.toml"),
        format!(
            "[[workspace]]\npath = {:?}\nallow = [\"agents\"]\n",
            project.display().to_string()
        ),
    )
    .unwrap();
    // Use AI features is on, so only behaviour 3a can refuse the start (SPEC-0357 v5.4).
    std::fs::write(config.join("settings.toml"), "[ai]\nenabled = true\n").unwrap();
    std::fs::write(
        config.join("agent-host.toml"),
        format!(
            "max_agents = 2\n\n[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [{:?}]\n",
            fake.display().to_string()
        ),
    )
    .unwrap();

    let (refused, listed) = start_through(&project, &config, &["--hosted"]);
    let why = refused["result"]["content"][0]["text"]
        .as_str()
        .or(refused["error"]["message"].as_str())
        .unwrap_or_default()
        .to_owned();
    assert!(
        why.contains("refused:") && why.contains("behaviour 3a"),
        "{refused}"
    );
    // Its other tools still answer.
    assert!(listed["error"].is_null(), "{listed}");
    let log = std::fs::read_to_string(project.join(".ferris-idea/agent-log.jsonl")).unwrap();
    let line = log
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .find(|l| l["tool"] == "agent_host_start")
        .expect("the refused start is logged");
    assert_eq!(line["result"], "refused", "{line}");

    // The same configuration, through a server without the argument, starts the agent (on macOS,
    // which always has the agents' sandbox).
    if cfg!(target_os = "macos") {
        let (started, _) = start_through(&project, &config, &[]);
        let text = started["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(started["error"].is_null(), "{started}");
        assert!(text.contains("\"hosted\""), "{started}");
    }
    let _ = std::fs::remove_dir_all(&base);
}
