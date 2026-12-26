//! SPEC-0324 v8 AK-20, AK-21, v9 AK-22, v10 AK-25: a paired device reaches the host's MCP tools
//! only within its own grants, as itself, and hears when an agent it started ends; the `ui` family
//! is bound only in the window's process and goes through the same gate. Real sessions in the process (the owner's and devices' through `serve_as`), the real
//! `mcp.*` and `capabilities.*` handlers and a bridge that records what it runs.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_host::{HostOptions, McpBridge};
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, ErrorCode, Peer, Right, in_process,
};
use serde_json::{Value, json};

/// A bridge with three tools: one that reads, one that writes files, one that needs a right no
/// device has; `unlisted` has no contract.
#[derive(Default)]
struct Recording(Mutex<Vec<String>>, Mutex<Vec<String>>);

impl Recording {
    fn ran(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
    /// Who each call went as, in order: `owner` or the device's peer name.
    fn callers(&self) -> Vec<String> {
        self.1.lock().unwrap().clone()
    }
}

fn contract_of(name: &str) -> Option<Value> {
    let (id, rights, changes) = match name {
        "read_file" | "workspace.read_file" => ("workspace.read_file", json!([]), json!([])),
        "create_file" | "workspace.create_file" => {
            ("workspace.create_file", json!(["write"]), json!(["files"]))
        }
        "git_pull" => (
            "git.pull",
            json!(["remote", "vcs-history", "vcs-write"]),
            json!(["repository"]),
        ),
        "ssh_exec" | "remote.ssh_exec" => ("remote.ssh_exec", json!(["ssh"]), json!([])),
        "settings_set" => ("ui.settings_set", json!([]), json!(["settings"])),
        "agent_host_start" => (
            "ui.agent_host_start",
            json!(["agents"]),
            json!(["processes"]),
        ),
        "agent_wait" => ("ui.agent_wait", json!(["agents"]), json!([])),
        "debug_start" => (
            "debug.start",
            json!(["debug", "trusted-project"]),
            json!(["ide", "processes"]),
        ),
        _ => return None,
    };
    Some(json!({"id": id, "rights": rights, "changes": changes}))
}

struct Bridge(Arc<Recording>, bool);

impl McpBridge for Bridge {
    fn tools(&self, _root: &Path) -> Result<Value, String> {
        Ok(json!([]))
    }
    fn call(&self, root: &Path, tool: &str, arguments: Value) -> Result<Value, String> {
        self.call_as(root, "owner", tool, arguments)
    }
    fn call_as(
        &self,
        _root: &Path,
        caller: &str,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, String> {
        self.0.0.lock().unwrap().push(match tool {
            "agent_host_changes" => format!("{tool} {arguments}"),
            _ => tool.to_owned(),
        });
        self.0.1.lock().unwrap().push(caller.to_owned());
        Ok(match tool {
            "agent_host_start" => {
                json!({"hosted": {"id": "a1", "agent": "fake", "state": "working"}})
            }
            "agent_wait" => json!({"reached": true, "state": "done"}),
            _ => json!({"ok": true}),
        })
    }
    fn capability(&self, name: &str) -> Option<Value> {
        let c = contract_of(name)?;
        name.contains('.')
            .then(|| json!({"id": c["id"], "tool": name, "version": "1.0.0"}))
    }
    fn refuses_history(&self) -> bool {
        self.1
    }
    fn contract(&self, name: &str) -> Option<Value> {
        contract_of(name)
    }
    fn answer_agent(
        &self,
        _root: &Path,
        caller: &str,
        id: &str,
        request: u64,
        seen: &str,
        approve: bool,
    ) -> Result<Value, String> {
        let line = format!("answer {id} {request} {seen} {approve}");
        self.0.0.lock().unwrap().push(line);
        self.0.1.lock().unwrap().push(caller.to_owned());
        Ok(json!({"answered": "ok"}))
    }
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-device-mcp-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn backend(dir: &Path, ran: &Arc<Recording>) -> Backend {
    backend_with(dir, Bridge(Arc::clone(ran), false))
}

fn backend_with(dir: &Path, bridge: Bridge) -> Backend {
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("state")),
        peer: "ssh:owner@10.0.0.9".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    ferris_idea_host::bind(
        &b,
        HostOptions {
            language_servers: false,
            mcp: Some(Arc::new(bridge)),
            ..HostOptions::default()
        },
    );
    b
}

/// A session of the owner (`None`) or of a device with `rights`.
fn open(b: &Backend, dir: &Path, device: Option<(&str, Vec<Right>)>) -> ClientSession {
    let (window, server) = in_process();
    let bb = b.clone();
    let peer = device.map(|(n, rights)| Peer {
        name: format!("device:{n}:{n}"),
        rights,
    });
    std::thread::spawn(move || match peer {
        Some(p) => bb.serve_as(server, p),
        None => bb.serve(server),
    });
    ClientSession::open(window, &dir.join("p").display().to_string(), "t", "h", None).unwrap()
}

fn tool(s: &ClientSession, name: &str) -> Result<Value, ErrorCode> {
    s.call_within(
        "mcp.call",
        json!({"tool": name, "arguments": {}}),
        Duration::from_secs(30),
    )
    .map_err(|e| e.code)
}

fn audit(dir: &Path) -> Vec<Value> {
    std::fs::read_to_string(dir.join("state/remote/audit.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// AK-20: `view` and `agents` read but cannot write through a tool; `edit` adds writing; a right or
/// change no device is granted, and a tool without a contract, are refused even with every grant;
/// nothing refused reaches the bridge. The backend's own user is not limited.
#[test]
fn a_device_reaches_tools_only_within_its_grants() {
    let dir = scratch("grants");
    let ran = Arc::new(Recording::default());
    let b = backend(&dir, &ran);
    let reader = open(&b, &dir, Some(("aa11", vec![Right::View, Right::Agents])));
    assert!(tool(&reader, "read_file").is_ok());
    assert_eq!(tool(&reader, "create_file"), Err(ErrorCode::NotGranted));
    assert_eq!(tool(&reader, "debug_start"), Err(ErrorCode::NotGranted));
    let editor = open(
        &b,
        &dir,
        Some(("bb22", vec![Right::View, Right::Edit, Right::Agents])),
    );
    assert!(tool(&editor, "create_file").is_ok());
    // `debug_start` needs `debug`, and `edit` and `run` for what it changes.
    assert_eq!(tool(&editor, "debug_start"), Err(ErrorCode::NotGranted));
    let all = open(&b, &dir, Some(("cc33", Right::ALL.to_vec())));
    assert!(tool(&all, "debug_start").is_ok());
    for name in ["ssh_exec", "settings_set", "unlisted"] {
        assert_eq!(tool(&all, name), Err(ErrorCode::NotGranted), "{name}");
    }
    assert_eq!(ran.ran(), ["read_file", "create_file", "debug_start"]);
    // The owner's session is the user themself: unchanged.
    let owner = open(&b, &dir, None);
    for name in ["ssh_exec", "unlisted", "create_file"] {
        assert!(tool(&owner, name).is_ok(), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-21: `capabilities.call` is checked the same way, and the audit line of a device's call names
/// the capability, refused or run.
#[test]
fn capability_calls_are_checked_and_the_audit_names_the_capability() {
    let dir = scratch("audit");
    let ran = Arc::new(Recording::default());
    let b = backend(&dir, &ran);
    let reader = open(&b, &dir, Some(("dd44", vec![Right::View, Right::Agents])));
    let call = |id: &str| {
        reader
            .call_within(
                "capabilities.call",
                json!({"id": id, "arguments": {}}),
                Duration::from_secs(30),
            )
            .map_err(|e| e.code)
    };
    assert_eq!(call("workspace.create_file"), Err(ErrorCode::NotGranted));
    assert!(call("workspace.read_file").is_ok());
    assert!(tool(&reader, "create_file").is_err());
    assert_eq!(ran.ran(), ["workspace.read_file"]);
    let lines = audit(&dir);
    let of = |method: &str, outcome: &str| {
        lines
            .iter()
            .filter(|l| l["method"] == method && l["outcome"] == outcome)
            .map(|l| l["capability"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        of("capabilities.call", "not_granted"),
        [json!("workspace.create_file")]
    );
    assert_eq!(
        of("capabilities.call", "ok"),
        [json!("workspace.read_file")]
    );
    assert_eq!(
        of("mcp.call", "not_granted"),
        [json!("workspace.create_file")]
    );
    assert!(
        lines
            .iter()
            .all(|l| l["peer"] == "device:dd44:dd44" || l["peer"] == "ssh:owner@10.0.0.9")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-22: a device's tool calls go as the device, the owner's as before; an agent a device starts
/// is waited for as that device, and its end is a notice in `notice.list`.
#[test]
fn a_device_calls_as_itself_and_hears_when_its_agent_ends() {
    let dir = scratch("agents");
    let ran = Arc::new(Recording::default());
    let b = backend(&dir, &ran);
    let device = open(
        &b,
        &dir,
        Some(("ee55", vec![Right::View, Right::Run, Right::Agents])),
    );
    assert!(tool(&device, "read_file").is_ok());
    assert!(tool(&device, "agent_host_start").is_ok());
    let t0 = std::time::Instant::now();
    let notices = loop {
        let list = device
            .call_within("notice.list", json!({}), Duration::from_secs(10))
            .unwrap();
        let agents: Vec<Value> = list["notices"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == "agent")
            .cloned()
            .collect();
        if !agents.is_empty() || t0.elapsed() > Duration::from_secs(10) {
            break agents;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0]["title"], "Agent fake finished");
    let owner = open(&b, &dir, None);
    assert!(tool(&owner, "read_file").is_ok());
    assert_eq!(
        ran.ran(),
        ["read_file", "agent_host_start", "agent_wait", "read_file"]
    );
    assert_eq!(
        ran.callers(),
        [
            "device:ee55:ee55",
            "device:ee55:ee55",
            "device:ee55:ee55",
            "owner"
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The window's side of the `ui` family: records each device call with the grants it carried.
#[derive(Default)]
struct WindowUi(Mutex<Vec<(String, String, Vec<Right>)>>);

impl McpBridge for WindowUi {
    fn tools(&self, _root: &Path) -> Result<Value, String> {
        Err("none".into())
    }
    fn call(&self, _root: &Path, _tool: &str, _arguments: Value) -> Result<Value, String> {
        Err("not for the owner".into())
    }
    fn contract(&self, name: &str) -> Option<Value> {
        let rights = match name {
            "ui_act" | "ui_find" | "ui_snapshot" | "ui_expect" => json!(["ui"]),
            _ => return None,
        };
        let changes = if name == "ui_act" {
            json!(["ide"])
        } else {
            json!([])
        };
        Some(json!({"id": format!("ui.{}", &name[3..]), "rights": rights, "changes": changes}))
    }
    fn call_for_device(
        &self,
        _root: &Path,
        caller: &str,
        grants: &[Right],
        tool: &str,
        _arguments: Value,
    ) -> Result<Value, String> {
        self.0
            .lock()
            .unwrap()
            .push((caller.to_owned(), tool.to_owned(), grants.to_vec()));
        Ok(json!({"acted": true}))
    }
}

fn window_backend(dir: &Path, window_ui: bool, ui: &Arc<WindowUi>) -> Backend {
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("state")),
        peer: "local:window".into(),
        rights: Right::ALL.to_vec(),
        window_ui,
        ..BackendConfig::default()
    });
    let bridge: Arc<dyn McpBridge> = ui.clone();
    ferris_idea_host::bind(
        &b,
        HostOptions {
            language_servers: false,
            window_ui: Some(bridge),
            ..HostOptions::default()
        },
    );
    b
}

fn act(s: &ClientSession) -> Result<Value, ErrorCode> {
    s.call_within(
        "ui.act",
        json!({"locator": "id=file-menu", "action": "click"}),
        Duration::from_secs(30),
    )
    .map_err(|e| e.code)
}

/// AK-25 (v10): the `ui` family is bound only by a backend in the window's process; there a device
/// needs `ui`, `ui` alone passes the gate of `mcp.call` for `ui.act` (its effects are checked per
/// action in the window), the window gets the device's own grants, the owner's session is refused,
/// and every call is in the audit log.
#[test]
fn the_ui_family_is_bound_only_in_the_window_and_checked_like_mcp_call() {
    let dir = scratch("ui-family");
    let ui = Arc::new(WindowUi::default());
    // A host's backend: nothing bound, `denied` as before.
    let host = window_backend(&dir, false, &ui);
    let s = open(&host, &dir, Some(("ab12", vec![Right::View, Right::Ui])));
    assert_eq!(act(&s), Err(ErrorCode::Denied));
    drop(s);
    let b = window_backend(&dir, true, &ui);
    // Without `ui`: refused before the window sees anything, `edit` does not stand in for it.
    let s = open(&b, &dir, Some(("cd34", vec![Right::View, Right::Edit])));
    assert_eq!(act(&s), Err(ErrorCode::NotGranted));
    assert!(ui.0.lock().unwrap().is_empty());
    drop(s);
    // With `view` and `ui`: it reaches the window with exactly those grants.
    let s = open(&b, &dir, Some(("ab12", vec![Right::View, Right::Ui])));
    assert_eq!(act(&s).unwrap()["acted"], true);
    let calls = ui.0.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![(
            "device:ab12:ab12".to_owned(),
            "ui_act".to_owned(),
            vec![Right::View, Right::Ui]
        )]
    );
    drop(s);
    // The window's own session does not drive itself through the family.
    let owner = open(&b, &dir, None);
    assert_eq!(act(&owner), Err(ErrorCode::Denied));
    assert_eq!(ui.0.lock().unwrap().len(), 1);
    let lines: Vec<Value> = audit(&dir)
        .into_iter()
        .filter(|l| l["method"] == "ui.act")
        .collect();
    assert!(lines.len() >= 3, "{lines:?}");
}

/// v10: the agent rights a device's grants give inside the window, and nothing beyond them.
#[test]
fn a_device_grants_give_only_their_own_agent_rights() {
    assert!(ferris_idea_host::agent_rights_of(&[Right::View]).is_empty());
    assert_eq!(
        ferris_idea_host::agent_rights_of(&[Right::View, Right::Ui]),
        vec!["ui"]
    );
    assert_eq!(
        ferris_idea_host::agent_rights_of(&[Right::Edit, Right::Ui, Right::Push]),
        vec!["remote", "ui", "write"]
    );
    let all = ferris_idea_host::agent_rights_of(&Right::ALL);
    for never in [
        "ssh",
        "http",
        "settings",
        "trust",
        "quit",
        "vault",
        "secret-read",
    ] {
        assert!(!all.contains(&never), "{never}");
    }
}

/// SPEC-0324 v11 AK-26: refusing needs `agents`, approving also `edit` and `run`; the window's own
/// session is refused; the changes need no `edit` and never undo.
#[test]
fn v11_a_device_answers_only_within_its_grants() {
    let dir = scratch("answer");
    let ran = Arc::new(Recording::default());
    let b = backend(&dir, &ran);
    let answer = |s: &ClientSession, approve: bool| {
        let p = json!({"id": "a1", "request": 1, "seen": "m", "approve": approve});
        s.call("agent.answer", p)
    };
    use Right::{Agents, Edit, Run, View};
    for (n, rights, missing) in [
        ("a1", vec![View, Agents], "`edit`"),
        ("a2", vec![View, Agents, Edit], "`run`"),
        ("a3", vec![View, Agents, Run], "`edit`"),
    ] {
        let device = open(&b, &dir, Some((n, rights)));
        let e = answer(&device, true).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotGranted);
        assert!(e.message.contains(missing), "{e:?}");
        assert!(ran.ran().is_empty());
    }
    let reader = open(&b, &dir, Some(("b1", vec![View, Agents])));
    answer(&reader, false).unwrap();
    let undo = json!({"id": "a1", "undo": true, "dry_run": false});
    reader.call("agent.changes", undo).unwrap();
    let full = open(&b, &dir, Some(("b2", vec![View, Agents, Edit, Run])));
    answer(&full, true).unwrap();
    let without = open(&b, &dir, Some(("b3", vec![View, Edit, Run])));
    assert_eq!(
        answer(&without, false).unwrap_err().code,
        ErrorCode::NotGranted
    );
    let owner = open(&b, &dir, None);
    assert_eq!(answer(&owner, true).unwrap_err().code, ErrorCode::Denied);
    let ran = ran.ran();
    assert_eq!(ran.len(), 3, "{ran:?}");
    assert_eq!(ran[0], "answer a1 1 m false");
    assert!(ran[1].contains("\"diff\":true") && !ran[1].contains("undo"));
    assert_eq!(ran[2], "answer a1 1 m true");
}

/// SPEC-0324 v11 AK-28: one key runs once and answers the same; a key asked for before it arrived
/// is burned; another device's key is its own.
#[test]
fn v11_an_order_runs_at_most_once() {
    let dir = scratch("once");
    let ran = Arc::new(Recording::default());
    let b = backend(&dir, &ran);
    let rights = vec![Right::View, Right::Run, Right::Agents];
    let one = open(&b, &dir, Some(("c1", rights.clone())));
    let two = open(&b, &dir, Some(("c2", rights)));
    let read = |s: &ClientSession, key: &str| {
        let p = json!({"tool": "read_file", "arguments": {}, "once": key});
        s.call("mcp.call", p)
    };
    let fate = |s: &ClientSession, key: &str| {
        s.call("agent.order", json!({"once": key})).unwrap()["state"].clone()
    };
    assert_eq!(read(&one, "k").unwrap(), read(&one, "k").unwrap());
    assert_eq!(ran.ran().len(), 1);
    assert_eq!(fate(&one, "k"), "done");
    read(&two, "k").unwrap();
    assert_eq!(ran.ran().len(), 2);
    assert_eq!(fate(&one, "late"), "never_arrived");
    assert_eq!(read(&one, "late").unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(ran.ran().len(), 2, "a burned key runs nothing");
    let bad = json!({"tool": "read_file", "once": 7});
    assert_eq!(
        one.call("mcp.call", bad).unwrap_err().code,
        ErrorCode::Invalid
    );
}

/// AK-31: a tool that names `vcs-history` is refused to every device, unless the bridge refuses the
/// rewriting itself; then the device still needs its other grants.
#[test]
fn a_tool_that_can_rewrite_history_needs_a_bridge_that_refuses_it() {
    for refuses in [false, true] {
        let dir = scratch(if refuses { "history-kept" } else { "history" });
        let ran = Arc::new(Recording::default());
        let b = backend_with(&dir, Bridge(Arc::clone(&ran), refuses));
        let all = open(&b, &dir, Some(("dd44", Right::ALL.to_vec())));
        assert_eq!(tool(&all, "git_pull").is_ok(), refuses);
        let few = vec![Right::View, Right::Agents, Right::VcsWrite];
        let few = open(&b, &dir, Some(("ee55", few)));
        assert_eq!(tool(&few, "git_pull"), Err(ErrorCode::NotGranted));
        assert_eq!(ran.ran().len(), usize::from(refuses));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// SPEC-0053 v17: `git.commit` with `amend` replaces a device's own newest commit, not the person's.
#[test]
fn a_device_amends_only_its_own_commit() {
    let dir = scratch("amend");
    let p = dir.join("p");
    let git = |args: &[&str]| {
        let mut cmd = std::process::Command::new("git");
        let out = cmd.args(args).current_dir(&p).output().unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    std::fs::write(p.join("a.txt"), "1\n").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "first"]);
    let b = backend(&dir, &Arc::new(Recording::default()));
    let device = open(&b, &dir, Some(("ff66", vec![Right::View, Right::VcsWrite])));
    let commit = |s: &ClientSession, v: Value| {
        let done = s.call_within("git.commit", v, Duration::from_secs(30));
        done.map(drop).map_err(|e| e.code)
    };
    let amend = json!({"message": "better", "amend": true});
    assert_eq!(commit(&device, amend.clone()), Err(ErrorCode::NotGranted));
    assert_eq!(git(&["log", "-1", "--format=%s"]), "first\n");
    std::fs::write(p.join("a.txt"), "2\n").unwrap();
    commit(&device, json!({"message": "mine", "paths": ["a.txt"]})).unwrap();
    commit(&device, amend.clone()).unwrap();
    assert_eq!(git(&["log", "--format=%s"]), "better\nfirst\n");
    let owner = open(&b, &dir, None);
    commit(&owner, amend).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
