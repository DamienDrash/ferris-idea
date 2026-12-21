//! Adapter records, features and limits per agent (`SPEC-0348` v8 behaviours 49–52, AK-22,
//! AK-23).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use super::*;
use crate::agent_host::{
    AgentHost, AgentSnapshot, AgentState, HostConfig, OUTPUT_ENTRIES, plan, sandbox_ready,
};

fn def(id: &str, command: &str, args: &[&str]) -> AgentDef {
    AgentDef {
        id: id.into(),
        name: None,
        command: PathBuf::from(command),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        env: vec![],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: false,
        adapter: Default::default(),
    }
}

/// The fake ACP agent of the host's tests with `settings` as its `[agent.adapter]` table.
pub(in crate::agent_host) fn fake(settings: AdapterSettings) -> AgentDef {
    let script = format!(
        "{}/tests/fixtures/fake-acp-agent.sh",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut d = def("fake", "/bin/sh", &[&script]);
    d.adapter = settings;
    d
}

fn workspace() -> PathBuf {
    crate::agent_host::test_folder("ferris-idea-agent-adapter")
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

pub(in crate::agent_host) fn settled(host: &AgentHost, id: &str) -> AgentSnapshot {
    host.wait(id, Duration::from_secs(30), |s| {
        s.state != AgentState::Working && s.session_ready
    })
    .unwrap()
}

fn start(host: &AgentHost, root: &Path, d: &AgentDef) -> String {
    let id = host
        .start(d, plan(d, root, |n| std::env::var_os(n)).unwrap(), 2)
        .unwrap();
    assert_eq!(settled(host, &id).state, AgentState::WaitingForInput);
    id
}

pub(in crate::agent_host) fn turn(host: &AgentHost, id: &str, text: &str) -> AgentSnapshot {
    host.prompt(id, text).unwrap();
    host.wait(id, Duration::from_secs(30), |s| {
        s.turns > 0 && s.state != AgentState::Working
    })
    .unwrap();
    settled(host, id)
}

fn entries(host: &AgentHost, id: &str, kind: &str) -> Vec<String> {
    let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
    entries
        .into_iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.text)
        .collect()
}

#[test]
fn records_follow_the_program() {
    let cases = [
        ("/opt/bin/gemini", "x", "", "gemini", Connection::NativeAcp),
        (
            "/opt/bin/agy",
            "x",
            "",
            "antigravity",
            Connection::NativeAcp,
        ),
        (
            "/opt/bin/claude-agent-acp",
            "x",
            "",
            "claude-code",
            Connection::AcpAdapter,
        ),
        (
            "/opt/bin/claude-code-acp",
            "x",
            "",
            "claude-code",
            Connection::AcpAdapter,
        ),
        (
            "/opt/bin/codex-acp",
            "x",
            "",
            "codex",
            Connection::AcpAdapter,
        ),
        (
            "/Applications/Ferris IDEA.app/ferris-idea",
            PLAN_AGENT,
            "claude-acp",
            "claude-agent",
            Connection::BuiltIn,
        ),
        (
            "/opt/bin/ferris-idea",
            PLAN_AGENT,
            "mcp",
            "generic",
            Connection::Acp,
        ),
        ("/bin/sh", "x", "", "generic", Connection::Acp),
    ];
    for (command, id, arg, kind, connection) in cases {
        let args: Vec<&str> = [arg].into_iter().filter(|a| !a.is_empty()).collect();
        let r = record(&def(id, command, &args));
        assert_eq!((r.kind, r.connection), (kind, connection), "{command}");
        assert_eq!(r.features.contains(&Feature::Usage), kind == "claude-agent");
        assert!(Feature::ACP.iter().all(|f| r.features.contains(f)));
    }
    assert_eq!(Feature::LoadSession.to_string(), "load_session");
}

#[test]
fn the_file_checks_the_adapter_table() {
    let file = |agent: &str, extra: &str| {
        let text = format!("{extra}\n[[agent]]\nid = \"a\"\n{agent}");
        toml::from_str::<HostConfig>(&text)
            .map_err(|e| e.to_string())
            .and_then(|c| c.check().map(|()| c))
    };
    let generic = "command = \"/bin/sh\"\n[agent.adapter]\n";
    let ok = file(
        &format!(
            "{generic}declares = [\"usage\"]\ndeny = [\"modes\", \"ide_tools\"]\ntool_kinds = [\"read\", \"search\"]\nbudget_micros = 5000\n"
        ),
        "",
    )
    .unwrap();
    let e = Effective::of(&ok.agent[0]);
    assert!(e.allows(Feature::Usage) && !e.allows(Feature::Modes));
    assert!(e.kind_allowed("read") && !e.kind_allowed("edit") && !e.kind_allowed(""));
    assert_eq!(e.budget_micros, Some(5000));
    let again: HostConfig = toml::from_str(&toml::to_string(&ok).unwrap()).unwrap();
    assert_eq!(again, ok);
    let plain = file("command = \"/bin/sh\"\n", "").unwrap();
    assert!(!toml::to_string(&plain).unwrap().contains("adapter"));
    assert!(Effective::of(&plain.agent[0]).kind_allowed("execute"));
    let refused = [
        (
            "command = \"/opt/gemini\"\n[agent.adapter]\ndeclares = [\"usage\"]\n".to_owned(),
            "",
            "record is fixed",
        ),
        (
            format!("{generic}declares = [\"modes\"]\n"),
            "",
            "only `usage`",
        ),
        (
            format!("{generic}deny = [\"cancel\"]\n"),
            "",
            "cannot be denied",
        ),
        (
            format!("{generic}tool_kinds = [\"run\"]\n"),
            "",
            "no tool kind",
        ),
        (
            format!("{generic}tool_kinds = [\"read\", \"read\"]\n"),
            "",
            "twice",
        ),
        (
            format!("{generic}budget_micros = 5\n"),
            "",
            "needs the feature `usage`",
        ),
        (
            format!("{generic}declares = [\"usage\"]\nbudget_micros = 0\n"),
            "",
            "must be 1 to",
        ),
        (
            format!("{generic}deny = [\"ide_tools\"]\n"),
            "ide_tools = [\"a\"]",
            "does not allow `ide_tools`",
        ),
        (format!("{generic}spend = 1\n"), "", "unknown field"),
    ];
    for (agent, extra, words) in refused {
        let e = file(&agent, extra).unwrap_err();
        assert!(e.contains(words), "{agent}: {e}");
    }
}

#[test]
fn charge_counts_only_known_use() {
    let usd = json!([{"cost_micros": 3000, "currency": "USD"}]);
    let mut spent = 0;
    assert_eq!(charge(5000, &mut spent, Some(&usd)), None);
    assert!(
        charge(5000, &mut spent, Some(&usd))
            .unwrap()
            .contains("6000 of 5000")
    );
    for unknown in [
        json!(null),
        json!([]),
        json!([{"cost_micros": 1, "currency": "EUR"}]),
        json!([7]),
    ] {
        assert!(
            charge(5000, &mut 0, Some(&unknown))
                .unwrap()
                .contains("cannot be checked")
        );
    }
    assert!(charge(5000, &mut 0, None).unwrap().contains("no use"));
}

#[test]
fn denied_features_are_refused_by_the_host() {
    let root = workspace();
    let host = host(&root);
    let d = fake(AdapterSettings {
        deny: vec![
            Feature::Modes,
            Feature::Models,
            Feature::SignIn,
            Feature::LoadSession,
        ],
        ..Default::default()
    });
    let id = start(&host, &root, &d);
    let e = host.set_mode(&id, "ask").unwrap_err();
    assert!(e.contains("does not allow `modes`"), "{e}");
    assert!(host.set_model(&id, "m").unwrap_err().contains("`models`"));
    assert!(host.sign_in(&id, "x").unwrap_err().contains("`sign_in`"));
    assert_eq!(host.resumable(&id), None);
    host.stop(&id).unwrap();
    let p = plan(&d, &root, |n| std::env::var_os(n)).unwrap();
    let e = host.resume(&d, p, 2, &id, "s1").unwrap_err();
    assert!(e.contains("`load_session`"), "{e}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_tool_call_of_another_kind_is_refused_and_ends_the_turn() {
    let root = workspace();
    let host = host(&root);
    let d = fake(AdapterSettings {
        tool_kinds: Some(vec!["read".into()]),
        ..Default::default()
    });
    let id = start(&host, &root, &d);
    let s = turn(&host, &id, "needs-approval");
    assert_eq!(s.state, AgentState::Idle, "{s:?}");
    assert!(
        s.pending_approvals.is_empty()
            && s.notices
                .iter()
                .all(|n| n.state != AgentState::WaitingForApproval),
        "{s:?}"
    );
    let refused = entries(&host, &id, "refused");
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(refused[0].contains("`edit` tool call") && refused[0].contains("turn was stopped"));
    assert!(
        refused[1].contains("request for a `edit` tool call refused")
            && refused[1].contains("allows read")
    );
    assert!(
        entries(&host, &id, "message")
            .iter()
            .any(|m| m.contains("rejected"))
    );
    assert!(entries(&host, &id, "permission").is_empty());
    host.stop(&id).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_budget_refuses_prompts_once_reached_or_unknown() {
    let root = workspace();
    let host = host(&root);
    let d = fake(AdapterSettings {
        declares: vec![Feature::Usage],
        budget_micros: Some(5000),
        ..Default::default()
    });
    let id = start(&host, &root, &d);
    assert_eq!(turn(&host, &id, "usage-usd").state, AgentState::Idle);
    host.prompt(&id, "usage-usd").unwrap();
    host.wait(&id, Duration::from_secs(30), |s| {
        s.turns == 2 && s.state != AgentState::Working
    })
    .unwrap();
    let e = host.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("reached its budget: 9000 of 5000"), "{e}");
    let spent = host.spent();
    assert_eq!(spent[0].spent_micros, 9000);
    assert!(spent[0].blocked.is_some());
    host.stop(&id).unwrap();
    let other = start(&host, &root, &d);
    assert_eq!(turn(&host, &other, "usage").state, AgentState::Idle);
    let e = host.prompt(&other, "hello").unwrap_err();
    assert!(e.contains("without a price in USD"), "{e}");
    host.stop(&other).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn meet_keeps_the_narrower_limits() {
    let wide = Effective {
        features: Feature::ACP.into_iter().chain([Feature::Usage]).collect(),
        tool_kinds: None,
        budget_micros: None,
    };
    let narrow = Effective {
        features: Feature::KEPT.into_iter().chain([Feature::Usage]).collect(),
        tool_kinds: Some(["read".to_owned(), "edit".to_owned()].into()),
        budget_micros: Some(5000),
    };
    for (a, b) in [(&wide, &narrow), (&narrow, &wide)] {
        let m = a.clone().meet(b);
        assert_eq!(m.features, narrow.features);
        assert_eq!(m.tool_kinds, narrow.tool_kinds);
        assert_eq!(m.budget_micros, Some(5000));
    }
    let other = Effective {
        tool_kinds: Some(["read".to_owned(), "search".to_owned()].into()),
        budget_micros: Some(9000),
        ..narrow.clone()
    };
    let m = narrow.clone().meet(&other);
    assert_eq!(m.tool_kinds, Some(["read".to_owned()].into()));
    assert_eq!(m.budget_micros, Some(5000));
    assert_eq!(carried(None, None), (0, None));
    assert_eq!(carried(Some(5000), Some((4500, None))), (4500, None));
    assert!(
        carried(Some(4000), Some((4500, None)))
            .1
            .unwrap()
            .contains("4500 of 4000")
    );
    assert_eq!(
        carried(None, Some((7, Some("x".into())))),
        (7, Some("x".into()))
    );
    assert_eq!(
        carried(Some(1), None),
        (0, Some(UNKNOWN_BEFORE_RESUME.into()))
    );
}

/// The fake ACP agent that advertises `loadSession`, with `settings` as its `[agent.adapter]`.
fn resumable(settings: AdapterSettings) -> AgentDef {
    let mut d = fake(settings);
    d.args = vec![format!(
        "{}/tests/fixtures/fake-acp-agent-resume.sh",
        env!("CARGO_MANIFEST_DIR")
    )];
    d
}

#[test]
fn a_resume_keeps_the_limits_and_the_use_before_it() {
    let root = workspace();
    let host = host(&root);
    let d = resumable(AdapterSettings {
        declares: vec![Feature::Usage],
        deny: vec![Feature::IdeTools],
        tool_kinds: Some(vec!["read".into(), "edit".into()]),
        budget_micros: Some(5000),
        ..Default::default()
    });
    let id = start(&host, &root, &d);
    assert_eq!(turn(&host, &id, "usage-usd").state, AgentState::Idle);
    host.stop(&id).unwrap();
    // The person widens the file before the resume: the resume keeps the narrower limits.
    let wider = resumable(AdapterSettings {
        declares: vec![Feature::Usage],
        budget_micros: Some(100_000),
        ..Default::default()
    });
    let p = plan(&wider, &root, |n| std::env::var_os(n)).unwrap();
    assert_eq!(host.resume(&wider, p, 2, &id, "r1").unwrap(), id);
    settled(&host, &id);
    let kept = host.find(&id).unwrap().adapter.clone();
    assert_eq!(kept.budget_micros, Some(5000));
    assert_eq!(kept.kinds_words(), "edit, read");
    assert!(!kept.allows(Feature::IdeTools));
    assert_eq!(host.spent()[0].spent_micros, 4500);
    assert!(
        entries(&host, &id, "host")
            .iter()
            .any(|e| e.contains("kept from before the resume: 4500 of 5000"))
    );
    host.prompt(&id, "usage-usd").unwrap();
    host.wait(&id, Duration::from_secs(30), |s| {
        s.turns == 1 && s.state != AgentState::Working
    })
    .unwrap();
    let e = host.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("reached its budget: 9000 of 5000"), "{e}");
    host.stop(&id).unwrap();
    // A refused agent stays refused through a resume.
    let p = plan(&d, &root, |n| std::env::var_os(n)).unwrap();
    host.resume(&d, p, 2, &id, "r1").unwrap();
    settled(&host, &id);
    let e = host.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("9000 of 5000"), "{e}");
    host.stop(&id).unwrap();
    // Another host (Ferris IDEA started again) does not know the use before: refused at once.
    let again = self::host(&root);
    let p = plan(&d, &root, |n| std::env::var_os(n)).unwrap();
    again.resume(&d, p, 2, &id, "r1").unwrap();
    settled(&again, &id);
    let e = again.prompt(&id, "hello").unwrap_err();
    assert!(e.contains("not known to this host"), "{e}");
    again.stop(&id).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}
