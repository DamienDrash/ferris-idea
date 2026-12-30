//! `SPEC-0393` AK-8: Use AI features switched off stops the agents that go on without a window. Its
//! own test binary: the switch holds for every project the process keeps.
#![cfg(unix)]

use std::time::Duration;

use ferris_idea_core::agent_host::{self, AgentDef};
use ferris_idea_core::agent_keeper::{AtClose, kept, set_ai_features, window_closed};

#[test]
fn ai_features_switched_off_stop_a_kept_agent() {
    if let Err(why) = agent_host::sandbox_ready() {
        if cfg!(target_os = "macos") {
            panic!("macOS always has a sandbox: {why}");
        }
        eprintln!("no agent is started here, its sandbox cannot be applied: {why}");
        return;
    }
    let root = std::env::temp_dir().join(format!("ferris-idea-keep-off-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let def = AgentDef {
        id: "fake".into(),
        name: None,
        command: "/bin/sh".into(),
        args: vec![
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/fake-acp-agent.sh"
            )
            .into(),
        ],
        env: vec![],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: false,
        adapter: Default::default(),
    };
    let host = agent_host::shared(&root);
    let start = || {
        let plan = agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        host.start(&def, plan, 4)
    };
    let id = start().unwrap();
    window_closed(&root, AtClose::Keep);
    set_ai_features(true);
    assert_eq!(kept().len(), 1);
    assert!(!host.snapshot(&id).unwrap().exited);

    set_ai_features(false);
    let s = host
        .wait(&id, Duration::from_secs(20), |s| s.exited)
        .unwrap();
    assert!(s.exited, "{s:?}");
    assert!(kept().is_empty());
    assert!(start().unwrap_err().starts_with("ai_off"));
    let _ = std::fs::remove_dir_all(&root);
}
