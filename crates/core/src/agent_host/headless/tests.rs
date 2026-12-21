//! Headless CLIs and their network (`SPEC-0348` v9 behaviours 55–57, AK-25).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::*;
use crate::agent_host::adapter::{self, Connection};
use crate::agent_host::{
    AgentHost, AgentSnapshot, AgentState, HostConfig, OUTPUT_ENTRIES, plan, sandbox_ready,
};

fn file(agent: &str, extra: &str) -> Result<HostConfig, String> {
    let text = format!("{extra}\n[[agent]]\nid = \"a\"\ncommand = \"/opt/bin/claude\"\n{agent}");
    toml::from_str::<HostConfig>(&text)
        .map_err(|e| e.to_string())
        .and_then(|c| c.check().map(|()| c))
}

#[test]
fn the_file_checks_a_headless_agent() {
    let ok = file(
        "[agent.adapter.headless]\nhosts = [\"api.anthropic.com\", \"Status.Example.org\"]\n",
        "",
    )
    .unwrap();
    let a = &ok.agent[0];
    let r = adapter::record(a);
    assert_eq!(
        (r.kind, r.connection),
        ("claude-code", Connection::HeadlessCli)
    );
    assert_eq!(r.features, [adapter::Feature::Cancel].into());
    // The plan needs a program that exists.
    let planned = |a: &AgentDef| {
        let mut a = a.clone();
        a.command = PathBuf::from("/bin/sh");
        plan(&a, Path::new("/tmp"), |n| std::env::var_os(n)).unwrap()
    };
    let p = planned(a);
    assert_eq!(p.sandbox.hosts, ["api.anthropic.com", "Status.Example.org"]);
    // Off by default: no hosts at all.
    let off = file("[agent.adapter.headless]\n", "").unwrap();
    let p = planned(&off.agent[0]);
    assert!(p.sandbox.hosts.is_empty());
    let again: HostConfig = toml::from_str(&toml::to_string(&ok).unwrap()).unwrap();
    assert_eq!(again, ok);
    let h = "[agent.adapter.headless]\nhosts = ";
    let refused = [
        (
            format!("{h}[\"*.anthropic.com\"]\n"),
            "",
            "no exact host name",
        ),
        (format!("{h}[\"*\"]\n"), "", "no exact host name"),
        (
            format!("{h}[\"api.anthropic.com:443\"]\n"),
            "",
            "no exact host name",
        ),
        (format!("{h}[\"10.0.0.1\"]\n"), "", "no exact host name"),
        (format!("{h}[\"[::1]\"]\n"), "", "no exact host name"),
        (
            format!("{h}[\"https://api.anthropic.com\"]\n"),
            "",
            "no exact host name",
        ),
        (format!("{h}[\"localhost\"]\n"), "", "no exact host name"),
        (format!("{h}[\"a.example\", \"A.example\"]\n"), "", "twice"),
        (
            "worktree = false\n[agent.adapter.headless]\n".to_owned(),
            "",
            "`worktree = false`",
        ),
        (
            "env_from_vault = { KEY = \"x\" }\n[agent.adapter.headless]\n".to_owned(),
            "",
            "env_from_vault",
        ),
        (
            "[agent.sandbox]\nhosts = [\"api.anthropic.com\"]\n[agent.adapter.headless]\n"
                .to_owned(),
            "",
            "`sandbox.hosts`",
        ),
        (
            "[agent.adapter]\ntool_kinds = [\"read\"]\n[agent.adapter.headless]\n".to_owned(),
            "",
            "may only `deny`",
        ),
        (
            "[agent.adapter.headless]\nports = [80]\n".to_owned(),
            "",
            "unknown field",
        ),
        (
            "[agent.adapter.headless]\n".to_owned(),
            "ide_tools = [\"a\"]",
            "ide_tools",
        ),
    ];
    for (agent, extra, words) in refused {
        let e = file(&agent, extra).unwrap_err();
        assert!(e.contains(words), "{agent}: {e}");
    }
}

#[test]
fn connection_lines_name_every_decision() {
    let d = |dest: &str, allowed, reason: &str| ferris_idea_sandbox::Decision {
        destination: dest.into(),
        allowed,
        reason: reason.into(),
    };
    let lines = connection_lines(
        "cli-1",
        &[
            d("api.anthropic.com:443", true, "in the allowlist"),
            d("other.example:443", false, "not in the allowlist"),
        ],
        7,
    );
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[1],
        json!({"time": 7, "agent": "cli-1", "action": "network",
               "destination": "other.example:443", "allowed": false,
               "reason": "not in the allowlist"})
    );
    assert!(exact_host("api.anthropic.com") && !exact_host("api.-x.com"));
}

/// The fake headless CLI with `hosts`; `None`: the network is off.
fn cli(hosts: Option<&[&str]>) -> AgentDef {
    let text = format!(
        "[[agent]]\nid = \"cli\"\ncommand = \"/bin/sh\"\nargs = [\"{}/tests/fixtures/fake-headless-cli.sh\"]\n[agent.adapter.headless]\n{}",
        env!("CARGO_MANIFEST_DIR"),
        hosts.map_or(String::new(), |h| format!("hosts = {h:?}\n"))
    );
    let c: HostConfig = toml::from_str(&text).unwrap();
    c.check().unwrap();
    c.agent[0].clone()
}

fn setup_git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A repository with one commit as the workspace, since a headless CLI works in its own
/// worktree; `None` without Git.
pub(in crate::agent_host) fn repository() -> Option<PathBuf> {
    let dir = crate::agent_host::test_folder("ferris-idea-headless")
        .canonicalize()
        .unwrap();
    if !setup_git(&dir, &["init", "-q", "-b", "main"]) {
        eprintln!("skipped: no git");
        return None;
    }
    std::fs::write(dir.join("README"), "one\n").unwrap();
    assert!(setup_git(&dir, &["add", "."]) && setup_git(&dir, &["commit", "-q", "-m", "one"]));
    Some(dir)
}

pub(in crate::agent_host) fn host(root: &Path) -> AgentHost {
    let host = AgentHost::new(root);
    if sandbox_ready().is_err() {
        if cfg!(target_os = "macos") {
            panic!("macOS always has a sandbox");
        }
        host.unconfined_where_no_sandbox();
    }
    host
}

fn run(host: &AgentHost, root: &Path, def: &AgentDef, prompt: &str) -> (String, AgentSnapshot) {
    let p = plan(def, root, |n| std::env::var_os(n)).unwrap();
    let id = host.start_headless(def, p, 4, prompt).unwrap();
    let s = host
        .wait(&id, Duration::from_secs(60), |s| s.exited)
        .unwrap();
    (id, s)
}

pub(in crate::agent_host) fn entries(host: &AgentHost, id: &str, kind: &str) -> Vec<String> {
    let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
    entries
        .into_iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.text)
        .collect()
}

#[test]
fn a_headless_cli_runs_its_one_prompt() {
    let Some(root) = repository() else { return };
    let host = host(&root);
    let def = cli(None);
    let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    let e = host.start(&def, p.clone(), 4).unwrap_err();
    assert!(e.contains("starts only with its prompt"), "{e}");
    let mut with_tools = p.clone();
    with_tools.mcp_servers = vec![json!({"name": "ferris-idea"})];
    let e = host.start_headless(&def, with_tools, 4, "x").unwrap_err();
    assert!(e.contains("neither Ferris IDEA's tools"), "{e}");
    let (id, s) = run(&host, &root, &def, "hello there");
    assert_eq!(s.state, AgentState::Done, "{s:?}");
    assert!(s.worktree.is_some(), "it works in its own worktree: {s:?}");
    assert_eq!(entries(&host, &id, "message"), ["prompt: hello there"]);
    assert!(host.prompt(&id, "again").is_err());
    assert!(host.set_mode(&id, "x").is_err());
    let (_, s) = run(&host, &root, &def, "fail");
    assert_eq!(s.state, AgentState::Failed, "{s:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// AK-25 on macOS, where the sandbox and its proxy run: only listed hosts, HTTPS only, every
/// connection logged; with the setting off no network at all.
#[cfg(target_os = "macos")]
#[test]
fn a_headless_cli_reaches_only_listed_hosts_over_https_and_logs_it() {
    use std::net::TcpListener;
    let Some(root) = repository() else { return };
    let host = host(&root);
    let local = TcpListener::bind("127.0.0.1:0").unwrap();
    local.set_nonblocking(true).unwrap();
    let port = local.local_addr().unwrap().port();
    let prompt = format!("net {port}");

    let (id, s) = run(&host, &root, &cli(Some(&["listed.example"])), &prompt);
    assert_eq!(s.state, AgentState::Done, "{s:?}");
    assert_eq!(
        entries(&host, &id, "message").last().unwrap(),
        "proxy=set other=403 port80=403 plain=405 direct=denied"
    );
    let network = entries(&host, &id, "network");
    for words in [
        "other.example:443 refused: not in the allowlist",
        "listed.example:80 refused: not in the allowlist",
        "GET http://listed.example/ HTTP/1.1 refused: only CONNECT is served",
    ] {
        assert!(network.iter().any(|n| n == words), "{words}: {network:?}");
    }
    let log = std::fs::read_to_string(root.join(crate::AGENT_LOG)).unwrap();
    let lines: Vec<Value> = log
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .filter(|l: &Value| l["action"] == "network" && l["agent"] == id.as_str())
        .collect();
    assert_eq!(lines.len(), network.len(), "{log}");
    assert!(lines.iter().all(|l| l["allowed"] == false), "{log}");
    assert!(
        lines
            .iter()
            .any(|l| l["destination"] == "other.example:443"),
        "{log}"
    );

    let (off, s) = run(&host, &root, &cli(None), &prompt);
    assert_eq!(s.state, AgentState::Done, "{s:?}");
    let sb = s.sandbox.unwrap();
    assert!(sb.hosts.is_empty() && sb.proxy_port.is_none(), "{sb:?}");
    assert_eq!(
        entries(&host, &off, "message").last().unwrap(),
        "proxy=none other= port80= plain= direct=denied"
    );
    assert!(entries(&host, &off, "network").is_empty());
    assert!(
        matches!(local.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "nothing reached the local listener"
    );
    let _ = std::fs::remove_dir_all(&root);
}
