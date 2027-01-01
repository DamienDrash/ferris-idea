//! `SPEC-0393` AK-1, AK-2, AK-3 and AK-8 without a window: the agents of a project whose window
//! closed. Every test has projects of its own, so they run side by side in one process.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::{AtClose, Kept, kept, set_ai_features, window_closed, window_opened, without_window};
use crate::agent_host::{self, AgentHost, AgentSnapshot, AgentState, Choice};
use crate::ai_sessions::{self, queue::Origin};

const LIMIT: Duration = Duration::from_secs(20);

fn project(name: &str) -> (PathBuf, Arc<AgentHost>) {
    let root = agent_host::test_folder(name).canonicalize().unwrap();
    let host = agent_host::shared(&root);
    host.unconfined_where_no_sandbox();
    (root, host)
}

fn ready(host: &AgentHost, id: &str) -> AgentSnapshot {
    let s = host
        .wait(id, LIMIT, |s| {
            s.session_ready && s.state != AgentState::Working
        })
        .unwrap();
    assert!(!s.exited, "{s:?}");
    s
}

/// A fake agent whose request waits for the person.
fn asking(host: &AgentHost, root: &Path) -> String {
    let def = agent_host::AgentDef {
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
    let plan = agent_host::plan(&def, root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 4).unwrap();
    ready(host, &id);
    host.prompt(&id, "needs-approval").unwrap();
    let s = host
        .wait(&id, LIMIT, |s| !s.pending_approvals.is_empty())
        .unwrap();
    assert_eq!(s.pending_approvals.len(), 1, "{s:?}");
    id
}

fn kept_at(root: &Path) -> Option<Kept> {
    kept().into_iter().find(|k| k.root == root)
}

fn ended(host: &AgentHost, id: &str) {
    let s = host.wait(id, LIMIT, |s| s.exited).unwrap();
    assert!(s.exited, "{s:?}");
}

fn clean(root: &Path) {
    window_closed(root, AtClose::Stop);
    agent_host::ending::end_agents_of(root).join().unwrap();
    let _ = std::fs::remove_dir_all(root);
}

/// AK-1 and AK-3: nobody but the keeper refers to the host; the same process goes on with the same
/// request and the same queue, takes exactly one answer, and what was queued is sent without a
/// window. The project opened again shows it all.
#[test]
fn a_kept_agent_goes_on_and_its_request_waits() {
    let (root, host) = project("ferris-idea-keep");
    let id = asking(&host, &root);
    let before = host.snapshot(&id).unwrap();
    ai_sessions::shared(&root)
        .queue_add(&id, "queued before the close", &[], Origin::Person)
        .unwrap();
    drop(host);
    window_closed(&root, AtClose::Keep);
    // A change of any setting answers nothing.
    set_ai_features(true);
    std::thread::sleep(Duration::from_millis(1500));

    assert!(without_window(&root));
    let k = kept_at(&root).unwrap();
    assert_eq!((k.working(), k.waiting()), (0, 1), "{k:?}");
    assert_eq!(k.agents[0].id, id);
    let host = agent_host::shared(&root);
    let now = host.snapshot(&id).unwrap();
    assert_eq!((now.pid, now.exited), (before.pid, false));
    let request = &before.pending_approvals[0];
    assert_eq!(now.pending_approvals.len(), 1);
    assert_eq!(now.pending_approvals[0].request, request.request);
    let sessions = ai_sessions::shared(&root);
    assert_eq!(sessions.queued_messages(), [(id.clone(), 1)]);

    let reject = || Choice::Option("reject".into());
    host.respond(&id, request.request, reject()).unwrap();
    assert!(host.respond(&id, request.request, reject()).is_err());
    let s = host.wait(&id, LIMIT, |s| s.turns >= 2).unwrap();
    assert!(s.turns >= 2, "the queued message was sent: {s:?}");
    assert!(sessions.queued_messages().is_empty());

    window_opened(&root);
    assert!(kept_at(&root).is_none(), "it has a window");
    let s = ready(&host, &id);
    assert_eq!(s.pid, before.pid);
    let (_, entries, _) = host.read(&id, 0, 500).unwrap();
    assert!(
        entries
            .iter()
            .any(|e| e.kind == "prompt" && e.text == "queued before the close"),
        "{entries:?}"
    );
    clean(&root);
}

/// AK-2: Stop ends them, also those kept at an earlier close, and only in that project; an ended
/// agent is not kept.
#[test]
fn stop_ends_the_agents_of_its_project_only() {
    let (a, host_a) = project("ferris-idea-keep-a");
    let (b, host_b) = project("ferris-idea-keep-b");
    let (in_a, in_b) = (asking(&host_a, &a), asking(&host_b, &b));
    window_closed(&a, AtClose::Keep);
    window_closed(&b, AtClose::Keep);
    assert!(kept_at(&a).is_some() && kept_at(&b).is_some());

    window_opened(&a);
    window_closed(&a, AtClose::Stop);
    ended(&host_a, &in_a);
    assert!(kept_at(&a).is_none());
    assert_eq!(kept_at(&b).unwrap().waiting(), 1);

    // Stopped by the person without a window.
    host_b.stop(&in_b).unwrap();
    ended(&host_b, &in_b);
    assert!(kept_at(&b).is_none(), "nothing runs there any more");
    clean(&a);
    clean(&b);
}

/// AK-8: Stop All Agents reaches a kept agent.
#[test]
fn stop_all_stops_a_kept_agent() {
    let (root, host) = project("ferris-idea-keep-all");
    let settings = agent_host::test_folder("ferris-idea-keep-all-settings");
    let grant = settings.join(crate::GRANT_FILE);
    host.watch_stop(crate::agent_stop::files(&grant).0);
    let id = asking(&host, &root);
    window_closed(&root, AtClose::Keep);
    crate::agent_stop::set(&grant, "window", 1_795_000_000).unwrap();
    ended(&host, &id);
    assert!(kept_at(&root).is_none());
    clean(&root);
    let _ = std::fs::remove_dir_all(&settings);
}
