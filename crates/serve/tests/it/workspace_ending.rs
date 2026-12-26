//! `SPEC-0386` AK-28 and AK-20 (behaviour 69a, v3.8): a server that is asked to end takes its
//! workspaces along, on the fake engine.

use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use ferris_idea_operations::workspace::State;

use crate::workspace_start::{PEER, RUNNER, WAIT, gateway, setup};

/// `TERM` stops what runs and removes it, says so in the records, and nothing starts any more; only
/// then the process ends.
#[test]
fn a_server_told_to_end_stops_its_workspaces_first() {
    let s = setup(&gateway(), None);
    s.run();
    let (tx, ended) = mpsc::channel();
    s.server
        .end_on_signal(move |all| tx.send(all).unwrap())
        .unwrap();
    assert!(ended.recv_timeout(Duration::from_millis(300)).is_err());
    assert_eq!(s.project.state(), State::Running);

    let me = std::process::id().to_string();
    let sent = Command::new("kill").args(["-TERM", &me]).status().unwrap();
    assert!(sent.success());
    assert_eq!(ended.recv_timeout(WAIT), Ok(true));
    // At this moment the process would end: everything is done and recorded.
    assert_eq!(s.project.state(), State::Stopped);
    s.nothing_left();
    assert!(s.said("container.stop | shop: "));
    assert!(s.said("the server shuts down"));
    let e = s.project.start_for(PEER, &RUNNER).unwrap_err();
    assert!(e.message.contains("the server ends"), "{e}");
    s.nothing_left();
}

/// A start under way ends too, and an engine that is gone does not hold the server for ever.
#[test]
fn a_start_under_way_ends_and_a_silent_engine_does_not_hold_the_server() {
    let s = setup(&gateway(), None);
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    assert!(s.server.end(WAIT));
    s.nothing_left();

    let s = setup(&gateway(), None);
    s.run();
    s.engine.go_away();
    assert!(!s.server.end(Duration::from_secs(2)));
    // It stays listed, so the next start removes and charges it.
    assert!(s.list().contains("shop"));
}
