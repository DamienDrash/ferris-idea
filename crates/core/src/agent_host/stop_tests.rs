//! `SPEC-0367` AK-2: the emergency stop in the agent host — a running agent is stopped and told
//! why, no agent starts or takes a prompt while the stop holds, and once the person lifts it an
//! agent starts again.

use std::sync::Arc;
use std::time::Duration;

use super::adapter::AdapterSettings;
use super::adapter::tests::{fake, host, settled};
use super::{AgentState, EMERGENCY_STOPPED, OUTPUT_ENTRIES, plan, test_folder};
use crate::agent_stop;

#[test]
fn the_emergency_stop_stops_running_agents_and_refuses_new_ones() {
    let root = test_folder("ferris-idea-stop");
    let settings = test_folder("ferris-idea-stop-settings");
    let grant = settings.join(crate::GRANT_FILE);
    let host = Arc::new(host(&root));
    host.watch_stop(agent_stop::files(&grant).0);
    let d = fake(AdapterSettings::default());
    let start =
        |h: &super::AgentHost| h.start(&d, plan(&d, &root, |n| std::env::var_os(n)).unwrap(), 4);

    let id = start(&host).unwrap();
    assert_eq!(settled(&host, &id).state, AgentState::WaitingForInput);
    agent_stop::set(&grant, "window", 1_795_000_000).unwrap();
    let e = host.prompt(&id, "hello").unwrap_err();
    assert!(
        e.starts_with("emergency_stop: the person stopped all agents"),
        "{e}"
    );
    // The watcher stops it without any call.
    let s = host
        .wait(&id, Duration::from_secs(20), |s| s.exited)
        .unwrap();
    assert!(s.exited);
    let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
    assert!(
        entries.iter().any(|e| e.text == EMERGENCY_STOPPED),
        "the transcript says why: {entries:?}"
    );
    let e = start(&host).unwrap_err();
    assert!(e.starts_with("emergency_stop: "), "{e}");

    agent_stop::lift(&grant, "window", 1_795_000_060).unwrap();
    let again = start(&host).unwrap();
    assert_eq!(settled(&host, &again).state, AgentState::WaitingForInput);
    host.stop(&again).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}
