//! `SPEC-0393` behaviours 33 to 41 without a terminal: which agents in terminals are held when their
//! window closes, how they end, and that they end as a whole. Every test has a project of its own.
#![cfg(unix)]

#[path = "agent_terminals_fake/mod.rs"]
mod fake;

use std::sync::atomic::Ordering;

use fake::{STUBBORN, alive, folder, report, start, until};
use ferris_idea_core::agent_host::{self, AgentState, running_time};
use ferris_idea_core::agent_keeper::{self, AtClose};
use ferris_idea_core::agent_stop;
use ferris_idea_core::agent_terminals::{Terminal, runs, stop, window_closed, window_opened};

/// As the window closes: its terminals first, then what the keeper does for the hosted agents.
fn close(root: &std::path::Path, terminals: Vec<Terminal>, agents: AtClose) {
    window_closed(root, terminals, agents != AtClose::Stop);
    agent_keeper::window_closed(root, agents);
}

/// AK-15: the same process goes on, is counted with its state, and the window gets the same
/// terminal back; what it reports meanwhile is read without a window.
#[test]
fn a_kept_terminal_comes_back_with_the_same_process() {
    let s = start("kept", STUBBORN);
    let (root, id, pids, events) = (
        s.root.clone(),
        s.agent.id().to_owned(),
        s.pids(),
        s.events(),
    );
    let sessions = s.sessions.clone();
    close(&root, vec![s.handed_over()], AtClose::Keep);
    report(&events, "UserPromptSubmit");
    until("its report is read", || {
        let kept = agent_keeper::kept();
        kept.iter().any(|k| {
            k.root == root && k.agents[0].id == id && k.agents[0].state == AgentState::Working
        })
    });
    assert_eq!(sessions.at_work_names(|i| i == id).len(), 1);
    assert!(pids.iter().all(|p| alive(*p)), "the same process");

    let mut back = window_opened(&root);
    agent_keeper::window_opened(&root);
    assert_eq!(back.len(), 1);
    let t = back.remove(0);
    assert_eq!(t.agent.id(), id);
    assert!(t.agent.runs());
    assert_eq!(*t.terminal.downcast::<&str>().unwrap(), "its screen");
    assert!(agent_keeper::kept().iter().all(|k| k.root != root));

    stop(&root, &id).unwrap();
    assert!(pids.iter().all(|p| !alive(*p)), "with a window too");
    assert!(sessions.snapshot(&id).unwrap().ended);
    assert!(!runs(&root, &id) && stop(&root, "nobody").is_err());
}

/// AK-15, AK-2: Stop Agents and Close, and a shell without its agent in front, end as a whole.
#[test]
fn what_is_not_kept_ends_with_everything_it_started() {
    for (front, agents) in [(true, AtClose::Stop), (false, AtClose::Keep)] {
        let s = start("not-kept", STUBBORN);
        s.front.store(front, Ordering::SeqCst);
        let (root, pids) = (s.root.clone(), s.pids());
        close(&root, vec![s.handed_over()], agents);
        assert!(window_opened(&root).is_empty());
        until("both ended", || pids.iter().all(|p| !alive(*p)));
        agent_keeper::window_opened(&root);
    }
}

/// AK-16: it ends while no window is there: its shell ends too, nothing is counted, and its last
/// screen comes back without a program.
#[test]
fn one_that_ends_meanwhile_leaves_its_screen_and_no_process() {
    for by_hook in [true, false] {
        let s = start("ended", STUBBORN);
        let (root, pids, events) = (s.root.clone(), s.pids(), s.events());
        let (front, sessions, id) = (s.front.clone(), s.sessions.clone(), s.agent.id().to_owned());
        close(&root, vec![s.handed_over()], AtClose::Keep);
        if by_hook {
            report(&events, "SessionEnd");
        } else {
            front.store(false, Ordering::SeqCst);
        }
        until("both ended", || pids.iter().all(|p| !alive(*p)));
        until("its session ended", || {
            sessions.snapshot(&id).unwrap().ended
        });
        until("nothing is counted", || {
            agent_keeper::kept().iter().all(|k| k.root != root)
        });
        let back = window_opened(&root);
        assert_eq!(back.len(), 1);
        assert!(!back[0].agent.runs(), "only its last screen");
        agent_keeper::window_opened(&root);
    }
}

/// AK-17: Stop All Agents reaches it with a window and without.
#[test]
fn stop_all_ends_it_with_and_without_a_window() {
    for with_window in [true, false] {
        let s = start("stop-all", STUBBORN);
        let (root, pids) = (s.root.clone(), s.pids());
        let grant = folder("grant").join("mcp.toml");
        let host = agent_host::shared(&root);
        host.watch_stop(agent_stop::files(&grant).0);
        let mut mine = Some(s);
        if !with_window {
            let s = mine.take().unwrap();
            close(&root, vec![s.handed_over()], AtClose::Keep);
        }
        agent_stop::set(&grant, "window", 1_795_000_000).unwrap();
        until("both ended", || pids.iter().all(|p| !alive(*p)));
        drop(mine);
        window_opened(&root);
        agent_keeper::window_opened(&root);
    }
}

/// Behaviour 41: the person's cap of running time ends it without a window, and only then.
#[test]
fn a_cap_of_running_time_holds_without_a_window() {
    let s = start("cap", STUBBORN);
    let (root, pids) = (s.root.clone(), s.pids());
    let file = folder("cap-settings").join(agent_host::HOST_FILE);
    running_time::set_cap(&file, std::slice::from_ref(&root), 1).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2500));
    assert!(pids.iter().all(|p| alive(*p)), "it has a window");
    close(&root, vec![s.handed_over()], AtClose::Keep);
    until("both ended", || pids.iter().all(|p| !alive(*p)));
    window_opened(&root);
    agent_keeper::window_opened(&root);
}
