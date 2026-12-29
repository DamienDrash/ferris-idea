//! The agents of a project end with its window, and only then (`SPEC-0393` AK-2 in part): a fake ACP
//! agent (a shell script, no model, no network) in a real window.

#![cfg(target_os = "macos")]

use std::path::Path;
use std::sync::Arc;

use ferris_idea_core::agent_host::{self, AgentDef, AgentHost, AgentState};
use ferris_idea_workbench::appearance::CurrentIdeSettings;
use gpui::{TestAppContext, VisualTestContext};

use super::agents_window::{own_folders, until, window};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/fake-acp-agent.sh"
);

fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    !state.is_empty() && !state.starts_with('Z')
}

/// Starts the fake agent in `host` and lets it wait for an approval; its id and process.
fn waiting_agent(host: &Arc<AgentHost>, root: &Path, cx: &mut VisualTestContext) -> (String, u32) {
    let def = AgentDef {
        id: "fake".into(),
        name: None,
        command: "/bin/sh".into(),
        args: vec![FAKE.into()],
        env: vec![],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: true,
        adapter: Default::default(),
    };
    let plan = agent_host::plan(&def, root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 4).unwrap();
    until(cx, 20, "the agent is ready", |_| {
        host.snapshot(&id).unwrap().state == AgentState::WaitingForInput
    });
    host.prompt(&id, "needs-approval").unwrap();
    until(cx, 20, "the agent asks", |_| {
        !host.snapshot(&id).unwrap().pending_approvals.is_empty()
    });
    let pid = host.snapshot(&id).unwrap().pid;
    (id, pid)
}

/// The question before closing says that the agent ends: with the window nothing holds its host any
/// more. The agents of another project's window go on.
#[gpui::test]
fn a_window_closes(cx: &mut TestAppContext) {
    let (other_root, other_settings) = own_folders("window-close-other", "");
    let (_other, other_cx) = window(&other_root, &other_settings, cx);
    let other = agent_host::shared(&other_root);
    let (_, other_pid) = waiting_agent(&other, &other_root, other_cx);

    let (root, settings) = own_folders("window-close", "");
    let (bench, cx) = window(&root, &settings, cx);
    let host = agent_host::shared(&root);
    let (_, pid) = waiting_agent(&host, &root, cx);
    let host = {
        let weak = Arc::downgrade(&host);
        drop(host);
        weak
    };
    assert!(host.strong_count() > 0, "the open window holds the host");
    assert!(alive(pid), "the agent runs in the open window");

    let view = bench.downgrade();
    drop(bench);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(view.upgrade().is_none(), "the view is gone");
    assert_eq!(host.strong_count(), 0, "nothing holds the host");
    until_ended(pid);
    assert!(alive(other_pid), "the other project's agent goes on");
    for root in [root, other_root] {
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}

/// An ended process is reaped by a thread of the host, a moment after the host went.
fn until_ended(pid: u32) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while alive(pid) {
        assert!(std::time::Instant::now() < end, "the agent still runs");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// While the window is open its agents still follow *Use AI features* (`SPEC-0357` behaviour 2a).
#[gpui::test]
fn an_open_window_still_stops_its_agents_when_ai_is_switched_off(cx: &mut TestAppContext) {
    let (root, settings) = own_folders("window-open-ai-off", "");
    let (_bench, cx) = window(&root, &settings, cx);
    let host = agent_host::shared(&root);
    let (id, pid) = waiting_agent(&host, &root, cx);
    cx.update(|_, cx| {
        let mut ide = cx.global::<CurrentIdeSettings>().0.clone();
        ide.ai.enabled = false;
        cx.set_global(CurrentIdeSettings(ide));
    });
    until(cx, 20, "the agent ended", |_| {
        host.snapshot(&id).unwrap().exited
    });
    until_ended(pid);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
