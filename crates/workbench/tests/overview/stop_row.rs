//! Stop at a task's row (`SPEC-0393` behaviours 10 and 11): once with the mouse alone in the Welcome
//! window, of an agent without a window, and once with the keys alone in its project's window.

use ferris_idea_core::agent_keeper::{self, AtClose};
use ferris_idea_workbench::semantics;
use gpui::{TestAppContext, VisualTestContext};

use super::choice::{Agent, tab_to, welcome};
use super::window::{alone, click, focused, node, own_folders, press, until, window};

/// The test id of the button at the agent's row.
fn stop(agent: &Agent) -> String {
    agent.row().replace("overview-task-", "overview-stop-")
}

/// The agent ends and its button goes. Its row stays while its project is listed: a project without
/// a window is not, once nothing runs or waits there (`SPEC-0392` behaviour 2).
fn ends(agent: &Agent, stays: bool, cx: &mut VisualTestContext) {
    until(cx, 20, "the agent ended", |_| {
        agent.host.snapshot(&agent.id).unwrap().exited
    });
    let button = stop(agent);
    until(cx, 20, "its button goes", |cx| !listed(cx, &button));
    assert_eq!(listed(cx, &agent.row()), stays, "its row");
}

/// Whether the control with test id `name` is there, also scrolled out of view.
fn listed(cx: &mut VisualTestContext, name: &str) -> bool {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        tree.iter().any(|n| n.test_id() == Some(name))
    })
}

/// By mouse: the click ends this agent and no other one, and does not open its project.
#[gpui::test]
fn the_mouse_alone_stops_one_agent(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("stop-row-mouse");
    let (other, _) = own_folders("stop-row-mouse-other");
    let (_handle, cx) = welcome(&settings, cx);
    let (agent, stays) = (Agent::new(&root, cx), Agent::new(&other, cx));
    for r in [&root, &other] {
        agent_keeper::window_closed(r, AtClose::Keep);
    }
    click(cx, "welcome-section-overview");
    let button = stop(&agent);
    until(cx, 20, "both have the button", |cx| {
        node(cx, &button).is_some() && node(cx, &stop(&stays)).is_some()
    });
    // In the small window no part of it is cut.
    let list = node(cx, "overview-list").unwrap().visible_bounds.unwrap();
    let all = node(cx, &button).unwrap().node.bounds().unwrap();
    assert!(all.x1 as f32 <= list.x + list.w, "{all:?} in {list:?}");
    click(cx, &button);
    ends(&agent, false, cx);
    assert!(stays.waits(), "the other one goes on and still waits");
    assert!(
        node(cx, "overview-list").is_some(),
        "the click opened nothing"
    );
    for r in [&root, &other] {
        agent_keeper::window_closed(r, AtClose::Stop);
    }
}

/// By keys: from the selected row Tab leads to its button, Space presses it, and the keys are then
/// in the list again.
#[gpui::test]
fn the_keys_alone_stop_one_agent(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("stop-row-keys");
    let (_bench, cx) = window(&root, &settings, (1372., 900.), cx);
    let agent = Agent::new(&root, cx);
    cx.simulate_keystrokes("alt-cmd-9");
    let (row, button) = (agent.row(), stop(&agent));
    until(cx, 20, "it is listed and waits", |cx| {
        node(cx, &button).is_some() && node(cx, "overview-waiting").is_some()
    });
    // Its row, wherever it stands.
    cx.simulate_keystrokes("end");
    for _ in 0..8 {
        if node(cx, &row).unwrap().node.is_selected() == Some(true) {
            break;
        }
        cx.simulate_keystrokes("up");
    }
    assert_eq!(node(cx, &row).unwrap().node.is_selected(), Some(true));
    assert!(agent.waits(), "nothing yet answered or stopped it");
    tab_to(cx, "tab", &button);
    press(cx, "space");
    ends(&agent, true, cx);
    assert!(
        focused(cx, "overview-list"),
        "the keys are never on a button that went"
    );
}
