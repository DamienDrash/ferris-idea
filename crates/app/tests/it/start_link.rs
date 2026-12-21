//! SPEC-0349 v3 AK-1e: a hosted agent starts agents only through its one-time link to the host
//! that started it, and that host decides with the agent's hosted id as the caller: depth, agents
//! per conductor and budget shares hold. The fake ACP agent of SPEC-0348 runs the Ferris IDEA
//! server it was offered, with the link, and sends it the calls of `link-calls.jsonl`. A second
//! server of the same agent finds no socket. No model, no network. macOS only: the agents run in
//! the Seatbelt sandbox there, which gives them exactly the one connect path.

#![cfg(target_os = "macos")]

use std::io::{BufRead, BufReader, Lines, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// The host: `ferris-idea mcp <project>` driven over stdio.
struct Host {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next: u64,
}

impl Host {
    fn start(project: &Path, config: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
            .arg("mcp")
            .arg(project)
            .env("FERRIS_IDEA_CONFIG_DIR", config)
            .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut host = Self {
            child,
            stdin,
            lines,
            next: 0,
        };
        host.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "outer", "version": "0"}}),
        );
        writeln!(
            host.stdin,
            "{}",
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        )
        .unwrap();
        host
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        writeln!(
            self.stdin,
            "{}",
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
        )
        .unwrap();
        self.stdin.flush().unwrap();
        for line in self.lines.by_ref() {
            let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
            if message["id"] == id {
                return message;
            }
        }
        panic!("no response {id}");
    }

    /// The tool's answer as JSON; panics on an error.
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let r = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let text = r["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            r["error"].is_null() && r["result"]["isError"] != true,
            "{tool}: {r}"
        );
        serde_json::from_str(text).unwrap()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The text of a tools/call response line: the result's text or the error's message.
fn text_of(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .or(response["error"]["message"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// Writes the host's configuration: the fake agent with the IDE's tools, and `extra` (control and
/// budget tables).
fn configure(config: &Path, fake: &Path, extra: &str) {
    std::fs::write(
        config.join("agent-host.toml"),
        format!(
            "max_agents = 8\nide_tools = [\"fake\"]\n{extra}\n[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [{:?}]\n[agent.adapter]\ndeclares = [\"usage\"]\n",
            fake.display().to_string()
        ),
    )
    .unwrap();
}

/// Starts a top agent from the outer client, lets it send `calls` through the server it was
/// offered and answers that server's responses to them, in order, with the agent's id.
fn delegate(host: &mut Host, project: &Path, calls: &[Value]) -> (String, Vec<Value>) {
    let started = host.call(
        "agent_host_start",
        json!({"agent": "fake", "dry_run": false, "wait_seconds": 30}),
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    (id.clone(), run_calls(host, project, &id, calls))
}

/// Lets agent `id` send `calls` through a new server of its own; the server's responses.
fn run_calls(host: &mut Host, project: &Path, id: &str, calls: &[Value]) -> Vec<Value> {
    let lines: Vec<String> = calls.iter().map(Value::to_string).collect();
    std::fs::write(project.join("link-calls.jsonl"), lines.join("\n") + "\n").unwrap();
    host.call(
        "agent_host_prompt",
        json!({"id": id, "text": "link-calls", "wait_seconds": 120}),
    );
    let out = std::fs::read_to_string(project.join("link-out.jsonl")).unwrap();
    (2..2 + calls.len() as u64)
        .map(|n| {
            out.lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .find(|m| m["id"] == n)
                .unwrap_or_else(|| panic!("no response {n} in {out}"))
        })
        .collect()
}

fn start_fake() -> Value {
    json!({"name": "agent_host_start", "arguments": {"agent": "fake", "dry_run": false, "wait_seconds": 30}})
}

#[test]
fn a_hosted_agent_starts_agents_only_through_its_link_within_its_conductors_limits() {
    let base = PathBuf::from(format!("/tmp/fi-link-it-{}", std::process::id()));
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
    std::fs::write(config.join("settings.toml"), "[ai]\nenabled = true\n").unwrap();
    let mut host = Host::start(&project, &config);

    // Depth: by default agents start none; the host refuses the linked start by the agent's depth.
    configure(&config, &fake, "");
    let (first, answers) = delegate(&mut host, &project, &[start_fake()]);
    let why = text_of(&answers[0]);
    assert!(
        why.contains("refused:") && why.contains("control.max_depth") && why.contains(&first),
        "{why}"
    );
    // A second server of the same agent finds no socket: the link was taken once.
    let replay = run_calls(&mut host, &project, &first, &[start_fake()]);
    let why = text_of(&replay[0]);
    assert!(
        why.contains("cannot delegate for the rest of its session") && why.contains("3e"),
        "{why}"
    );
    host.call("agent_host_stop", json!({"id": first}));

    // Agents per conductor: the agent may conduct one; its second start is refused.
    configure(
        &config,
        &fake,
        "[control]\nmax_depth = 2\nmax_per_conductor = 1\n",
    );
    let (second, answers) = delegate(&mut host, &project, &[start_fake(), start_fake()]);
    let started: Value = serde_json::from_str(&text_of(&answers[0])).unwrap();
    let child = started["hosted"]["id"].as_str().unwrap().to_owned();
    assert_eq!(started["hosted"]["conductor"], second.as_str());
    assert_eq!(started["hosted"]["depth"], 2);
    let why = text_of(&answers[1]);
    assert!(why.contains("max_per_conductor"), "{why}");
    let listed = host.call("agent_host_list", json!({}));
    let entry = listed["hosted"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["id"] == child.as_str())
        .cloned()
        .expect("the delegate runs on the conductor's host");
    assert_eq!(entry["conductor"], second.as_str(), "{entry}");
    assert_eq!(entry["depth"], 2, "{entry}");
    host.call("agent_host_stop", json!({"id": second}));

    // Budget shares: the delegate takes the agent's whole share, so its next start finds none.
    configure(
        &config,
        &fake,
        "[control]\nmax_depth = 2\nmax_per_conductor = 2\n[budget]\nper_conductor_micros = 10000\nshare_percent = 100\n",
    );
    let (third, answers) = delegate(&mut host, &project, &[start_fake(), start_fake()]);
    assert!(
        text_of(&answers[0]).contains("\"hosted\""),
        "{}",
        answers[0]
    );
    let why = text_of(&answers[1]);
    assert!(
        why.contains(&format!(
            "the budget of the agents `{third}` started is held in full"
        )),
        "{why}"
    );

    // Every linked call is in the host's log under the agent's id; no socket path in any log.
    let log = std::fs::read_to_string(project.join(".ferris-idea/agent-log.jsonl")).unwrap();
    let linked: Vec<Value> = log
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|l| l["through"] == "link")
        .collect();
    for (caller, result) in [
        (&first, "refused"),
        (&second, "ok"),
        (&second, "refused"),
        (&third, "ok"),
        // A budget refusal is logged as a direct call logs it (its text has no `refused:`).
        (&third, "error"),
    ] {
        assert!(
            linked
                .iter()
                .any(|l| l["caller"] == caller.as_str() && l["result"] == result),
            "{caller} {result}: {linked:?}"
        );
    }
    assert!(!log.contains("fi-l-"), "{log}");
    drop(host);
    let _ = std::fs::remove_dir_all(&base);
}
