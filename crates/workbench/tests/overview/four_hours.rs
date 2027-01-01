//! Four hours of running time, offered when the person keeps agents the first time (`SPEC-0393`
//! behaviour 22), once with the keys alone and once with the mouse alone.

use ferris_idea_core::agent_host::{HOST_FILE, running_time};
use ferris_idea_core::agent_keeper::{self, AtClose};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::CurrentIdeSettings;
use ferris_idea_workbench::drawn_prompt::SETTLE;
use gpui::{Modifiers, TestAppContext, point, px};

use super::choice::Agent;
use super::from_now_on::{close, opened};
use super::quitting::{asks, came, program};
use super::window::{alone, click, draw, node, own_folders, press};

fn offered(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        let settings = &cx.global::<CurrentIdeSettings>().0;
        settings.system.agents_time_cap_offered
    })
}

/// By mouse: the ticked box sets the cap with Keep and not before, and Cancel sets nothing.
#[gpui::test]
fn the_mouse_sets_the_offered_cap(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("four-hours-mouse");
    let file = settings.join(HOST_FILE);
    let (bench, vcx) = opened(&root, &settings, cx);
    program(&settings, vcx);
    let before = running_time::cap(&file);
    let agent = Agent::new(&root, vcx);
    close(&bench, vcx);
    click(vcx, "agents-four-hours");
    click(vcx, "agents-answer-2");
    assert_eq!(asks(vcx), None);
    assert_eq!(running_time::cap(&file), before, "Cancel sets nothing");
    assert!(!offered(&mut vcx.cx));

    close(&bench, vcx);
    let box_ = node(vcx, "agents-four-hours").unwrap();
    assert_eq!(
        box_.node.toggled(),
        Some(false.into()),
        "never ticked by itself"
    );
    click(vcx, "agents-four-hours");
    let keep = node(vcx, "agents-answer-0")
        .unwrap()
        .visible_bounds
        .unwrap();
    let at = point(px(keep.x + keep.w / 2.), px(keep.y + keep.h / 2.));
    drop(bench);
    vcx.simulate_click(at, Modifiers::none());
    let vcx = came(&mut vcx.cx);
    // The running time is looked at once a second.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert!(agent.waits(), "{:?}", agent.host.snapshot(&agent.id));
    assert_eq!(running_time::cap(&file), Ok(Some(running_time::OFFERED)));
    assert!(offered(&mut vcx.cx));
    agent_keeper::window_closed(&root, AtClose::Stop);
}

/// By keys, when quitting: Tab to the box, Space ticks it, Return keeps the agent. Asked again in
/// the Welcome window, it is not offered a second time.
#[gpui::test]
fn the_keys_set_the_offered_cap_once(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("four-hours-keys");
    let file = settings.join(HOST_FILE);
    let (bench, vcx) = opened(&root, &settings, cx);
    program(&settings, vcx);
    let agent = Agent::new(&root, vcx);
    vcx.update(|_, cx| WorkbenchView::quit(cx));
    draw(vcx);
    vcx.executor().advance_clock(SETTLE);
    press(vcx, "tab");
    press(vcx, "space");
    drop(bench);
    vcx.simulate_keystrokes("enter");
    let vcx = came(&mut vcx.cx);
    assert!(agent.waits());
    assert_eq!(running_time::cap(&file), Ok(Some(running_time::OFFERED)));

    vcx.update(|_, cx| WorkbenchView::quit(cx));
    draw(vcx);
    assert!(asks(vcx).is_some());
    assert!(node(vcx, "agents-four-hours").is_none());
    press(vcx, "escape");
    agent_keeper::window_closed(&root, AtClose::Stop);
}
