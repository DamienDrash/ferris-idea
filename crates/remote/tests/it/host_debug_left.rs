//! SPEC-0322 v9 behaviour 8, AK-22: a debug adapter on the host does not outlive a link that
//! cannot come back (window check of 2026-11-26, finding 7). A stand-in adapter writes its process
//! id and waits; the tests break the session in the ways the window check did.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_remote::host_debug::{HostLink, start_host_debug};
use ferris_idea_remote::inprocess::{HostSwitch, InProcessProject, Setup};
use ferris_idea_remote::{ConnState, LiveProject, Timing};
use serde_json::json;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-dapleft-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// A window on an in-process host whose stand-in adapter `waiter` records its process id in
/// `pid`; adapters outlive a lost connection by `hold`.
fn open(dir: &Path, hold: Duration) -> (LiveProject, HostSwitch, PathBuf) {
    let pid = dir.join("adapter.pid");
    let script = format!("echo $$ > '{}'; exec cat", pid.display());
    let setup: Setup = Arc::new(move |b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                poll: Duration::from_millis(200),
                extra_adapters: vec![(
                    "waiter".into(),
                    vec!["/bin/sh".into(), "-c".into(), script.clone()],
                )],
                debug_hold: hold,
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let project = dir.join("project");
    ferris_idea_core::trust::trust_for_process(&project);
    let p = InProcessProject::open_with(
        "testhost",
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
    (live, switch, pid)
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

/// The stand-in adapter's process id, once it has written it.
fn adapter_pid(file: &Path) -> u32 {
    let mut pid = None;
    assert!(wait_until(Duration::from_secs(10), || {
        pid = std::fs::read_to_string(file)
            .ok()
            .and_then(|t| t.trim().parse().ok());
        pid.is_some()
    }));
    pid.unwrap()
}

fn running(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The session's connection is gone and stays gone: the adapter ends after the hold, although
/// the backend keeps the session for its 10-minute reattach period.
#[test]
fn an_adapter_ends_after_the_hold_when_nobody_comes_back() {
    let dir = scratch("hold");
    let (live, switch, file) = open(&dir, Duration::from_millis(800));
    let link = HostLink::Live(live.clone());
    let debug = start_host_debug(&link, "waiter", json!({}), None).unwrap();
    let pid = adapter_pid(&file);
    assert!(running(pid));

    switch.set_reachable(false);
    live.break_connection();
    assert!(wait_until(Duration::from_secs(5), || !connected(&live)));
    assert!(
        running(pid),
        "the adapter waits for the session to come back"
    );
    assert!(
        wait_until(Duration::from_secs(10), || !running(pid)),
        "the adapter outlived the hold"
    );
    drop(debug);
    live.disconnect();
}

/// The window comes back on a new backend (the host restarted, or the old backend could not be
/// resumed): the old backend's adapter ends after the hold, and the debugger is told.
#[test]
fn an_adapter_on_a_backend_the_window_left_ends() {
    let dir = scratch("new");
    let (live, switch, file) = open(&dir, Duration::from_millis(800));
    let link = HostLink::Live(live.clone());
    let debug = start_host_debug(&link, "waiter", json!({}), None).unwrap();
    let pid = adapter_pid(&file);

    switch.restart();
    live.break_connection();
    assert!(wait_until(Duration::from_secs(20), || connected(&live)));
    assert!(
        wait_until(Duration::from_secs(10), || !running(pid)),
        "the adapter on the left backend kept running"
    );
    drop(debug);
    live.disconnect();
}

/// The debugger is stopped during the break (`debug_stop`): once the session is back on the same
/// backend the adapter is stopped at once, not after the (here long) hold.
#[test]
fn a_debugger_stopped_during_a_break_stops_its_adapter_on_return() {
    let dir = scratch("stop");
    let (live, switch, file) = open(&dir, Duration::from_secs(600));
    let link = HostLink::Live(live.clone());
    let debug = start_host_debug(&link, "waiter", json!({}), None).unwrap();
    let pid = adapter_pid(&file);

    switch.set_reachable(false);
    live.break_connection();
    assert!(wait_until(Duration::from_secs(5), || !connected(&live)));
    drop(debug);
    std::thread::sleep(Duration::from_millis(300));
    assert!(running(pid), "nothing reaches the host during the break");
    switch.set_reachable(true);
    assert!(wait_until(Duration::from_secs(20), || connected(&live)));
    assert!(
        wait_until(Duration::from_secs(10), || !running(pid)),
        "the adapter of a stopped debugger kept running"
    );
    live.disconnect();
}
