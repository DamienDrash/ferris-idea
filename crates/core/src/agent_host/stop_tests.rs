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

/// `SPEC-0393` AK-4: Stop ends what the agent started too, also where no sandbox can be applied and
/// so no namespace does it (this crate's unit tests only, `SPEC-0347` v3.2 behaviour 14a).
#[cfg(unix)]
#[test]
fn stop_ends_what_the_agent_started() {
    let root = test_folder("ferris-idea-stop-tree");
    let host = Arc::new(host(&root));
    let mut d = fake(AdapterSettings::default());
    let script = d.args.remove(0);
    d.args = vec![
        "-c".into(),
        "/bin/sleep 304 & a=$!; (trap '' TERM; exec /bin/sleep 305) & echo $a $! > pids.txt; /bin/sh \"$0\""
            .into(),
        script,
    ];
    let id = host
        .start(&d, plan(&d, &root, |n| std::env::var_os(n)).unwrap(), 4)
        .unwrap();
    assert_eq!(settled(&host, &id).state, AgentState::WaitingForInput);
    let running = |pid: &str| {
        let out = std::process::Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", pid])
            .output()
            .unwrap();
        let stat = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        !stat.is_empty() && !stat.starts_with('Z')
    };
    let pids = std::fs::read_to_string(root.join("pids.txt")).unwrap();
    // In a sandbox of Linux these are numbers of its own namespace: nothing to look for here.
    let seen = !(cfg!(target_os = "linux") && super::sandbox_ready().is_ok());
    assert!(!seen || pids.split_whitespace().all(running), "{pids}");
    assert!(host.stop(&id).unwrap().exited);
    assert!(!seen || !pids.split_whitespace().any(running), "{pids}");
    let _ = std::fs::remove_dir_all(&root);
}
