//! "Do this from now on" in the question what becomes of agents when their window closes, and the
//! setting behind it (`SPEC-0393` behaviour 5): each once with the keys alone and once with the mouse
//! alone.

use std::path::Path;

use ferris_idea_core::AgentsWhenWindowCloses::{self, Ask, Keep, Stop};
use ferris_idea_core::agent_keeper;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use ferris_idea_workbench::drawn_prompt::SETTLE;
use ferris_idea_workbench::project_windows;
use ferris_idea_workbench::settings_model::Page;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use super::choice::{Agent, welcome};
use super::quitting::{asks, came, program};
use super::window::{alone, click, draw, node, own_folders, press, window};

/// The setting as in effect and as kept in the settings file.
pub fn setting(cx: &mut TestAppContext) -> AgentsWhenWindowCloses {
    cx.update(|cx| {
        let now = &cx.global::<CurrentIdeSettings>().0.system;
        let file = cx.global::<IdeSettingsFile>().0.clone();
        let kept = ferris_idea_core::load_ide_settings(&file).system;
        assert_eq!(
            kept.agents_when_window_closes,
            now.agents_when_window_closes
        );
        now.agents_when_window_closes
    })
}

/// The window of `root`, registered as after opening the project.
pub fn opened(
    root: &Path,
    settings: &Path,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let (bench, vcx) = window(root, settings, (1100., 760.), cx);
    let at = root.to_path_buf();
    vcx.update(|window, cx| project_windows::register_window(&at, window.window_handle(), cx));
    (bench, vcx)
}

pub fn close(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("CloseProject", window, cx)
    });
    cx.run_until_parked();
}

/// By keys: Tab to the box, Space ticks it, Return keeps the agent. The next window closes without
/// a question and keeps its agent too.
#[gpui::test]
fn the_keys_keep_agents_from_now_on(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("from-now-on-keys");
    let (bench, vcx) = opened(&root, &settings, cx);
    program(&settings, vcx);
    let agent = Agent::new(&root, vcx);
    close(&bench, vcx);
    draw(vcx);
    vcx.executor().advance_clock(SETTLE);
    assert!(asks(vcx).is_some());
    press(vcx, "tab");
    press(vcx, "space");
    let ticked = node(vcx, "agents-remember").unwrap();
    assert_eq!(ticked.node.toggled(), Some(true.into()));
    drop(bench);
    vcx.simulate_keystrokes("enter");
    let vcx = came(&mut vcx.cx);
    assert!(agent.waits());
    assert_eq!(setting(&mut vcx.cx), Keep);

    let (second, _) = own_folders("from-now-on-keys-2");
    let app = &mut vcx.cx;
    let new = app.update(|cx| project_windows::open_project(&second, cx));
    assert_eq!(new, Ok(true));
    app.run_until_parked();
    let handle = app.update(|cx| project_windows::project_window(&second, cx));
    let bench = app.update(|cx| project_windows::workbenches(cx)).remove(0);
    let vcx = VisualTestContext::from_window(handle.unwrap(), app).into_mut();
    let other = Agent::new(&second, vcx);
    close(&bench, vcx);
    drop(bench);
    came(&mut vcx.cx);
    assert!(other.waits(), "kept without a question");
    assert_eq!(agent_keeper::kept().len(), 2);
    for root in [&root, &second] {
        agent_keeper::window_closed(root, agent_keeper::AtClose::Stop);
    }
}

/// By mouse: a click ticks the box, another one stops the agents, and that holds from now on.
#[gpui::test]
fn the_mouse_stops_agents_from_now_on(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("from-now-on-mouse");
    let (bench, vcx) = opened(&root, &settings, cx);
    program(&settings, vcx);
    let agent = Agent::new(&root, vcx);
    close(&bench, vcx);
    click(vcx, "agents-remember");
    click(vcx, "agents-remember");
    let off = node(vcx, "agents-remember").unwrap();
    assert_eq!(off.node.toggled(), Some(false.into()), "and off again");
    click(vcx, "agents-remember");
    let stop = node(vcx, "agents-answer-1")
        .unwrap()
        .visible_bounds
        .unwrap();
    let at = point(px(stop.x + stop.w / 2.), px(stop.y + stop.h / 2.));
    drop(bench);
    vcx.simulate_click(at, Modifiers::none());
    let vcx = came(&mut vcx.cx);
    assert_eq!(setting(&mut vcx.cx), Stop);
    assert!(agent_keeper::kept().is_empty());
    drop(agent);
}

/// The setting on its page, by a click and by Space: Ask, Keep running, Stop.
#[gpui::test]
fn the_setting_is_changed_on_its_page(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("from-now-on-setting");
    let (handle, vcx) = welcome(&settings, cx);
    let shown = |cx: &mut VisualTestContext| {
        let value = node(cx, "settings-agents-closing-value").unwrap();
        value.node.label().unwrap_or_default().to_owned()
    };
    let opened = handle.update(vcx, |w, window, cx| {
        w.open_settings(Page::SystemSettings, window, cx)
    });
    opened.unwrap();
    assert_eq!(shown(vcx), "Ask");
    click(vcx, "settings-system-3");
    assert_eq!(
        (setting(&mut vcx.cx), shown(vcx).as_str()),
        (Keep, "Keep running")
    );
    press(vcx, "space");
    assert_eq!((setting(&mut vcx.cx), shown(vcx).as_str()), (Stop, "Stop"));
    press(vcx, "space");
    assert_eq!(setting(&mut vcx.cx), Ask);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
