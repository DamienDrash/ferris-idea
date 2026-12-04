//! SPEC-0322 v13 behaviour 19, AK-25: the debug link of a remote project held without a window (an
//! agent's) follows the project's connection. After a break it goes on as soon as the project is
//! connected again to the same backend; when the project is closed it ends with a reason the
//! debugger gets, never a broken pipe. The stand-in adapter `cat` echoes every message, so a
//! request comes back as a reverse request that the client refuses, and that refusal answers the
//! request: a round trip through the host.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_debugger::{DapClient, DapError};
use ferris_idea_remote::host_debug::{HostLink, Reach, start_host_debug};
use ferris_idea_remote::inprocess::{HostSwitch, InProcessProject, Setup};
use ferris_idea_remote::{ConnState, LiveProject, Timing};
use serde_json::json;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-dapheld-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// An in-process host with the stand-in adapter `echo`. The project reconnects by itself, as an
/// agent's `remote_project_reconnect` would.
fn open(dir: &Path) -> (LiveProject, HostSwitch) {
    let setup: Setup = Arc::new(|b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                poll: Duration::from_millis(200),
                extra_adapters: vec![("echo".into(), vec!["/bin/cat".into()])],
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let project = dir.join("project");
    ferris_idea_core::trust::trust_for_process(&project);
    let p = InProcessProject::open_with(
        "heldhost",
        &project,
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let switch = p.switch();
    let timing = Timing {
        delays: [40, 80, 160].map(Duration::from_millis).to_vec(),
        then: Duration::from_millis(200),
        reattach: Duration::from_secs(600),
        heartbeat: Duration::from_millis(200),
        heartbeat_limit: Duration::from_secs(5),
        tick: Duration::from_millis(10),
    };
    let live = LiveProject::start(Box::new(p), timing);
    assert!(wait_until(Duration::from_secs(10), || connected(&live)));
    (live, switch)
}

/// The project as a held one: its connection of the moment, closed once `closed` is set.
fn held(live: &LiveProject, closed: &Arc<AtomicBool>) -> HostLink {
    let (live, closed) = (live.clone(), closed.clone());
    HostLink::Held(Arc::new(move || {
        if closed.load(Ordering::SeqCst) {
            return Reach::Closed;
        }
        live.host_connection().map_or(Reach::Away, Reach::Connected)
    }))
}

fn connected(live: &LiveProject) -> bool {
    matches!(live.state(), ConnState::Connected { .. })
}

fn wait_until(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

/// A request through the echo adapter and back.
fn round_trip(client: &mut DapClient) -> Result<(), DapError> {
    match client.request("echo", json!({}), Duration::from_secs(30)) {
        Err(DapError::Failed { message, .. }) if message.contains("not supported") => Ok(()),
        Err(e) => Err(e),
        Ok(body) => panic!("an echo cannot succeed: {body}"),
    }
}

fn console(client: &mut DapClient) -> String {
    client.drain(Duration::from_millis(200));
    client
        .take_events("output")
        .iter()
        .filter_map(|e| e["body"]["output"].as_str().map(str::to_owned))
        .collect()
}

/// The project is connected again to the same backend: the session goes on, nothing lost.
#[test]
fn a_held_link_goes_on_after_the_project_is_back() {
    let dir = scratch("back");
    let (live, switch) = open(&dir);
    let closed = Arc::new(AtomicBool::new(false));
    let mut debug = start_host_debug(&held(&live, &closed), "echo", json!({}), None).unwrap();
    round_trip(&mut debug.client).unwrap();

    switch.set_reachable(false);
    live.break_connection();
    assert!(wait_until(Duration::from_secs(5), || !connected(&live)));
    std::thread::sleep(Duration::from_millis(300));
    switch.set_reachable(true);
    assert!(wait_until(Duration::from_secs(20), || connected(&live)));
    round_trip(&mut debug.client).expect("the session goes on after the project is back");
    let said = console(&mut debug.client);
    assert!(said.contains("Reconnecting"), "{said}");
    assert!(said.contains("Reconnected."), "{said}");
    assert_eq!(debug.client.ended(), None);
    drop(debug);
    live.disconnect();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The project is closed during the break: the session ends with that reason, and every later
/// request fails with it instead of a broken pipe.
#[test]
fn a_held_link_ends_with_a_reason_when_the_project_is_closed() {
    let dir = scratch("closed");
    let (live, switch) = open(&dir);
    let closed = Arc::new(AtomicBool::new(false));
    let mut debug = start_host_debug(&held(&live, &closed), "echo", json!({}), None).unwrap();
    round_trip(&mut debug.client).unwrap();

    switch.set_reachable(false);
    live.break_connection();
    assert!(wait_until(Duration::from_secs(5), || !connected(&live)));
    closed.store(true, Ordering::SeqCst);
    assert!(
        wait_until(Duration::from_secs(10), || debug.client.ended().is_some()),
        "the link did not end"
    );
    let why = debug.client.ended().unwrap().to_owned();
    assert!(why.contains("connection to the host lost"), "{why}");
    assert!(why.contains("closed"), "{why}");
    for _ in 0..2 {
        match round_trip(&mut debug.client) {
            Err(DapError::Ended(w)) => assert_eq!(w, why),
            other => panic!("not ended: {other:?}"),
        }
    }
    let said = console(&mut debug.client);
    assert!(said.contains("The debug session ended"), "{said}");
    drop(debug);
    live.disconnect();
    let _ = std::fs::remove_dir_all(&dir);
}
