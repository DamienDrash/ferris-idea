//! What becomes of agents at work when a project window closes and when Ferris IDEA quits
//! (`SPEC-0393` behaviours 5, 8 and 12, AK-10), asked with and without a project window, answered
//! once with the keys alone and once with the mouse alone.

use std::path::Path;
use std::rc::Rc;

use ferris_idea_core::agent_keeper::{self, AtClose};
use ferris_idea_uidriver::{Reserved, tree::Tree};
use ferris_idea_workbench::agents_unseen::{self, WithoutDock};
use ferris_idea_workbench::drawn_prompt::SETTLE;
use ferris_idea_workbench::project_windows::{
    self, OnLastProjectClosed, OnProjectClosed, OnProjectOpened, QuitsInHarness, RecentProjectsFile,
};
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, show, welcome_window};
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{TestAppContext, VisualTestContext};

use super::choice::{Agent, welcome};
use super::window::{alone, click, draw, node, own_folders, press, until, window};

/// The program around the windows: the keeper hears of closed ones, and a quit is counted.
pub fn program(settings: &Path, cx: &mut TestAppContext) -> QuitsInHarness {
    let quits = QuitsInHarness::default();
    let (counted, dir) = (quits.clone(), settings.to_path_buf());
    cx.update(|cx| {
        cx.set_global(counted);
        cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
        cx.set_global(WelcomePluginsDir(dir.join("plugins")));
        cx.set_global(OnLastProjectClosed(Rc::new(show)));
        cx.set_global(OnProjectOpened(Rc::new(|root, _| {
            agent_keeper::window_opened(root)
        })));
        cx.set_global(OnProjectClosed(Rc::new(|root, agents, _| {
            agent_keeper::window_closed(root, agents)
        })));
        agents_unseen::install(cx);
    });
    quits
}

/// The Welcome window that came.
pub fn came(cx: &mut TestAppContext) -> &'static mut VisualTestContext {
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).expect("it came");
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    draw(cx);
    cx
}

pub fn asks(cx: &mut VisualTestContext) -> Option<String> {
    let q = node(cx, "agents-question")?;
    let reserved = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        Tree::reserved_modal(&tree).and_then(|m| m.reserved)
    });
    assert_eq!(reserved, Some(Reserved::Decision), "the person's alone");
    Some(q.node.label().unwrap_or_default().to_owned())
}

const QUESTION: &str = "1 agent is still working. Quitting stops it.";

/// Behaviour 12 by keys: ⌘Q asks in the project window; Escape changes nothing, Return closes the
/// window and keeps the agent; asked again in the Welcome window, Tab twice and Return end it and quit.
#[gpui::test]
fn the_keys_alone_quit_or_keep(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("quit-keys");
    let (bench, vcx) = window(&root, &settings, (1100., 760.), cx);
    let quits = program(&settings, vcx);
    let at = root.clone();
    vcx.update(|window, cx| project_windows::register_window(&at, window.window_handle(), cx));
    let agent = Agent::new(&root, vcx);

    let quit = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| WorkbenchView::quit(cx));
        draw(cx);
        cx.executor().advance_clock(SETTLE);
        assert_eq!(asks(cx).as_deref(), Some(QUESTION));
    };
    quit(vcx);
    press(vcx, "escape");
    assert_eq!(asks(vcx), None);
    assert!(
        agent.waits() && quits.0.get() == 0,
        "Escape changes nothing"
    );

    quit(vcx);
    drop(bench);
    vcx.simulate_keystrokes("enter");
    let vcx = came(&mut vcx.cx);
    assert!(
        vcx.update(|_, cx| project_windows::open_project_roots(cx))
            .is_empty()
    );
    assert!(agent.waits(), "Return ends no agent and answers nothing");
    assert_eq!(quits.0.get(), 0);
    let kept = agent_keeper::kept();
    assert_eq!((kept.len(), kept[0].waiting()), (1, 1));

    quit(vcx);
    press(vcx, "escape");
    assert_eq!(asks(vcx), None);
    assert!(agent.waits() && quits.0.get() == 0);
    quit(vcx);
    // Past Cancel to Stop Agents and Quit.
    press(vcx, "tab");
    press(vcx, "tab");
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    // The program ends its agents while it quits, which a test only counts.
    assert_eq!(quits.0.get(), 1, "Stop Agents and Quit");
    agent_keeper::window_closed(&root, AtClose::Stop);
}

/// Behaviour 12 with no window at all: ⌘Q opens the Welcome window and asks there.
#[gpui::test]
fn without_a_window_the_welcome_window_opens_and_asks(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("quit-none");
    let quits = program(&settings, cx);
    let (_handle, vcx) = welcome(&settings, cx);
    let agent = Agent::new(&root, vcx);
    agent_keeper::window_closed(&root, AtClose::Keep);
    vcx.simulate_keystrokes("cmd-w");
    vcx.cx.run_until_parked();
    assert!(vcx.cx.update(|cx| welcome_window(cx)).is_none());
    assert_eq!(quits.0.get(), 0, "it stays in the Dock");

    vcx.cx.update(WorkbenchView::quit);
    let vcx = came(&mut vcx.cx);
    assert_eq!(asks(vcx).as_deref(), Some(QUESTION));
    click(vcx, "agents-answer-0");
    assert_eq!(asks(vcx), None);
    assert!(agent.waits() && quits.0.get() == 0);
    agent_keeper::window_closed(&root, AtClose::Stop);
}

/// Behaviour 8 where a program without a window leaves no trace (Linux, Windows): the last window
/// does not go while an agent works. By mouse: Keep Agents Running leaves it as a button of the
/// task bar that says how many run, Stop Agents and Quit ends the program.
#[gpui::test]
fn without_a_dock_the_last_window_stays_and_asks(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("quit-no-dock");
    let quits = program(&settings, cx);
    let tested = WithoutDock::default();
    let minimised = tested.0.clone();
    cx.update(|cx| cx.set_global(tested));
    let (handle, vcx) = welcome(&settings, cx);
    let agent = Agent::new(&root, vcx);
    agent_keeper::window_closed(&root, AtClose::Keep);
    until(vcx, 20, "the title says it", |cx| {
        let title = handle.update(cx, |w, _, _| w.shown_title().to_owned());
        title.unwrap() == "Ferris IDEA, 1 agent running"
    });

    assert!(!vcx.simulate_close(), "the window does not go");
    draw(vcx);
    assert_eq!(asks(vcx).as_deref(), Some(QUESTION));
    click(vcx, "agents-answer-0");
    assert_eq!(asks(vcx), None);
    assert_eq!(minimised.get(), 1, "it stays in the task bar");
    assert!(vcx.update(|_, cx| welcome_window(cx)).is_some());
    assert!(agent.waits() && quits.0.get() == 0);

    // The key closes it no more than the button does.
    vcx.simulate_keystrokes("cmd-w");
    draw(vcx);
    assert_eq!(asks(vcx).as_deref(), Some(QUESTION));
    click(vcx, "agents-answer-1");
    vcx.run_until_parked();
    assert_eq!(quits.0.get(), 1);
    agent_keeper::window_closed(&root, AtClose::Stop);
}

/// Behaviour 5 by mouse: Close Project asks, Cancel closes nothing, Keep Agents Running closes the
/// window, and the Welcome window has the sign.
#[gpui::test]
fn the_mouse_closes_a_window_and_keeps_its_agent(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("close-mouse");
    let (bench, vcx) = window(&root, &settings, (1100., 760.), cx);
    let quits = program(&settings, vcx);
    let at = root.clone();
    vcx.update(|window, cx| project_windows::register_window(&at, window.window_handle(), cx));
    let agent = Agent::new(&root, vcx);
    let close = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.menu_action("CloseProject", window, cx)
        });
        draw(cx);
        let asked = asks(cx).unwrap_or_default();
        assert!(asked.starts_with("Agents are still working in "), "{asked}");
    };
    close(vcx);
    click(vcx, "agents-answer-2");
    assert!(agent.waits() && asks(vcx).is_none());
    close(vcx);
    let keep = node(vcx, "agents-answer-0")
        .unwrap()
        .visible_bounds
        .unwrap();
    let at = gpui::point(
        gpui::px(keep.x + keep.w / 2.),
        gpui::px(keep.y + keep.h / 2.),
    );
    drop(bench);
    vcx.simulate_click(at, gpui::Modifiers::none());
    let vcx = came(&mut vcx.cx);
    until(vcx, 20, "the sign stands", |cx| {
        let n = node(cx, "welcome-section-overview").unwrap();
        (n.node.label()).is_some_and(|l| l.ends_with(", 1 agent without a window"))
    });
    assert!(agent.waits() && quits.0.get() == 0);
    agent_keeper::window_closed(&root, AtClose::Stop);
}
