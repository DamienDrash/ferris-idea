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

/// `SPEC-0393` AK-2: when the window of a project closes, its agent ends although the sessions of the
/// project, which stay for the process, still refer to its host; a waiting request is not answered.
/// The agents of another project go on, and the project opened again takes a new one.
#[test]
fn a_closed_window_ends_the_agents_its_sessions_refer_to() {
    let roots = ["ferris-idea-closed", "ferris-idea-open"].map(test_folder);
    let d = fake(AdapterSettings::default());
    let start = |root: &std::path::Path| {
        let host = super::shared(root);
        host.unconfined_where_no_sandbox();
        let plan = plan(&d, root, |n| std::env::var_os(n)).unwrap();
        let id = host.start(&d, plan, 4).unwrap();
        assert_eq!(settled(&host, &id).state, AgentState::WaitingForInput);
        host.prompt(&id, "needs-approval").unwrap();
        let s = host
            .wait(&id, Duration::from_secs(20), |s| {
                !s.pending_approvals.is_empty()
            })
            .unwrap();
        assert_eq!(s.pending_approvals.len(), 1, "{s:?}");
        id
    };
    // As the AI Chat window does; nothing but these sessions refers to the hosts between the calls.
    for r in &roots {
        crate::ai_sessions::shared(r);
    }
    let ids = roots.each_ref().map(|r| start(r));
    let runs = |r: &std::path::Path, id: &str| !super::shared(r).snapshot(id).unwrap().exited;
    assert!(runs(&roots[0], &ids[0]), "the sessions keep it");

    super::ending::end_agents_of(&roots[0]).join().unwrap();
    let host = super::shared(&roots[0]);
    let s = host
        .wait(&ids[0], Duration::from_secs(10), |s| s.exited)
        .unwrap();
    assert!(s.exited && s.pending_approvals.is_empty(), "{s:?}");
    let (_, entries, _) = host.read(&ids[0], 0, OUTPUT_ENTRIES).unwrap();
    assert!(
        entries.iter().any(|e| e.text.contains("window was closed")),
        "{entries:?}"
    );
    let other = super::shared(&roots[1]).snapshot(&ids[1]).unwrap();
    assert!(
        !other.exited && other.pending_approvals.len() == 1,
        "{other:?}"
    );

    super::starting::project_opened(&roots[0]);
    let again = start(&roots[0]);
    assert!(!host.snapshot(&again).unwrap().exited);
    for r in &roots {
        super::ending::end_agents_of(r).join().unwrap();
        let _ = std::fs::remove_dir_all(r);
    }
}
