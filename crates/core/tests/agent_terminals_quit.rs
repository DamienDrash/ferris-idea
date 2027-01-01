//! `SPEC-0393` AK-17: quitting ends an agent in a terminal with what it started, with a window too. A
//! process of its own, since quitting ends the agents of a whole process.
#![cfg(unix)]

#[path = "agent_terminals_fake/mod.rs"]
mod fake;

use ferris_idea_core::agent_host::ending::{Grace, end_all_agents};
use ferris_idea_core::agent_terminals::window_closed;

#[test]
fn quitting_leaves_nothing_of_an_agent_in_a_terminal() {
    let seen = fake::start("quit-window", fake::STUBBORN);
    let kept = fake::start("quit-kept", fake::STUBBORN);
    let (root, all) = (kept.root.clone(), [seen.pids(), kept.pids()].concat());
    window_closed(&root, vec![kept.handed_over()], true);
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|p| fake::alive(*p)));
    end_all_agents(Grace::QUIT);
    assert!(all.iter().all(|p| !fake::alive(*p)), "{all:?}");
    assert!(!seen.agent.id().is_empty(), "its window is still there");
}
