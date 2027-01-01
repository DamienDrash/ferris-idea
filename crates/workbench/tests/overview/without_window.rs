//! The sign that agents run in projects without a window (`SPEC-0393` behaviour 8), at the overview's
//! button of a project window and of the Welcome window, seen and used once with the mouse alone and
//! once with the keys alone.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_core::agent_keeper::{self, AtClose};
use ferris_idea_core::ai_notify::Recording;
use ferris_idea_workbench::agents_notices::NoticesThrough;
use ferris_idea_workbench::agents_unseen::{
    self, IconSign, ResumeAgents, ShowRunningAgents, StopAllAgents,
};
use ferris_idea_workbench::project_windows::QuitsInHarness;
use ferris_idea_workbench::welcome_model::Section;
use ferris_idea_workbench::welcome_view::welcome_window;
use gpui::{TestAppContext, VisualTestContext};

use super::choice::{Agent, tab_to, welcome};
use super::window::{alone, click, node, own_folders, press, until, window};

/// An agent that waits for an answer in a project whose window closed with Keep.
struct Kept {
    agent: Agent,
    root: PathBuf,
}

impl Kept {
    fn new(root: &Path, cx: &mut VisualTestContext) -> Self {
        let agent = Agent::new(root, cx);
        agent_keeper::window_closed(root, AtClose::Keep);
        let root = root.to_path_buf();
        Self { agent, root }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        agent_keeper::window_closed(&self.root, AtClose::Stop);
    }
}

/// What a screen reader says of the control with test id `name`.
fn said(cx: &mut VisualTestContext, name: &str) -> String {
    let n = node(cx, name).unwrap_or_else(|| panic!("{name} is drawn and in view"));
    n.node.label().unwrap_or_default().to_owned()
}

const WAITS: &str = "Overview, 1 task waits for you, 1 agent without a window";

/// Behaviour 8 in another project's window, by mouse: the sign stands without anything opened, its
/// button leads to the task, and the sign goes when the agent ended.
#[gpui::test]
fn a_project_window_shows_agents_without_a_window(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("without-mouse");
    let (bench, cx) = window(&root, &settings, (1100., 760.), cx);
    assert_eq!(said(cx, "overview-button"), "Overview");
    let plain = node(cx, "overview-button").unwrap().visible_bounds.unwrap();

    let (other, _) = own_folders("without-mouse-other");
    let kept = Kept::new(&other, cx);
    until(cx, 20, "the sign stands", |cx| {
        said(cx, "overview-button") == WAITS
    });
    let sign = node(cx, "overview-button").unwrap().visible_bounds.unwrap();
    assert!(sign.w > plain.w + 100., "the words are drawn: {sign:?}");
    let whole = node(cx, "overview-button").unwrap().node.bounds().unwrap();
    assert!((whole.x1 - whole.x0) as f32 <= sign.w + 0.5, "none is cut");

    click(cx, "overview-button");
    let row = kept.agent.row();
    until(cx, 20, "its task is listed", |cx| node(cx, &row).is_some());
    assert!(kept.agent.waits(), "looking answered nothing");
    kept.agent.host.stop(&kept.agent.id).unwrap();
    until(cx, 20, "the sign goes with the agent", |cx| {
        said(cx, "overview-button") == "Overview"
    });
    let none = bench.read_with(cx, |b, _| b.agents_without_window());
    assert_eq!(none.agents, 0);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// Behaviour 8 in the Welcome window, by keys.
#[gpui::test]
fn the_welcome_window_shows_agents_without_a_window(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("without-keys");
    let (_handle, cx) = welcome(&settings, cx);
    assert_eq!(said(cx, "welcome-section-overview"), "Overview");
    let kept = Kept::new(&root, cx);
    until(cx, 20, "the sign stands", |cx| {
        said(cx, "welcome-section-overview") == WAITS
    });
    cx.simulate_keystrokes("alt-cmd-9");
    let row = kept.agent.row();
    until(cx, 20, "its task is listed", |cx| node(cx, &row).is_some());
    assert!(kept.agent.waits(), "looking answered nothing");
}

/// What the program's icon was told last, and how often it quit.
struct Program {
    icon: Rc<RefCell<Option<String>>>,
    quits: QuitsInHarness,
}

impl Program {
    fn new(cx: &mut TestAppContext) -> Self {
        let icon = Rc::new(RefCell::new(None));
        let quits = QuitsInHarness::default();
        let (told, counted) = (icon.clone(), quits.clone());
        cx.update(|cx| {
            cx.set_global(counted);
            cx.set_global(IconSign(Rc::new(move |text| {
                *told.borrow_mut() = text.map(str::to_owned);
            })));
            agents_unseen::install(cx);
        });
        Self { icon, quits }
    }

    /// Waits until the icon shows `sign`; no window is needed for it.
    fn shows(&self, sign: Option<&str>, cx: &mut TestAppContext) {
        let shows = || self.icon.borrow().as_deref() == sign;
        without_window(cx, &format!("the icon shows {sign:?}"), shows);
    }
}

/// Waits until `done` with no window needed for it.
fn without_window(cx: &mut TestAppContext, what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
    }
}

/// The Welcome window with the overview in front, as it opened by itself.
fn opened(cx: &mut TestAppContext) -> &'static mut VisualTestContext {
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).expect("it opened");
    let section = handle.update(cx, |w, _, _| w.section()).unwrap();
    assert_eq!(section, Section::Overview);
    VisualTestContext::from_window(handle.into(), cx).into_mut()
}

/// Behaviours 8 to 10 without any window, by keys: the icon says that one waits, the menu's entry
/// opens the overview, and Tab reaches Stop All Agents, which ends the agent.
#[gpui::test]
fn without_a_window_the_keys_find_and_stop_agents(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("no-window-keys");
    let program = Program::new(cx);
    let (_handle, vcx) = welcome(&settings, cx);
    let kept = Kept::new(&root, vcx);
    kept.agent
        .host
        .watch_stop(settings.join("agents-stopped.json"));
    vcx.simulate_keystrokes("cmd-w");
    program.shows(Some("!"), vcx);
    assert!(
        vcx.cx.update(|cx| welcome_window(cx)).is_none(),
        "it closed"
    );
    assert_eq!(program.quits.0.get(), 0, "the program stays in the Dock");
    assert!(kept.agent.waits(), "closing answered nothing");

    vcx.cx.update(|cx| cx.dispatch_action(&ShowRunningAgents));
    let vcx = opened(&mut vcx.cx);
    let row = kept.agent.row();
    until(vcx, 20, "its task is listed", |cx| node(cx, &row).is_some());
    tab_to(vcx, "tab", "overview-stop-all");
    press(vcx, "space");
    ended(&kept, vcx);
    assert_eq!(said(vcx, "overview-stop-all"), "Resume Agents");
    press(vcx, "space");
    until(vcx, 20, "the stop is lifted", |cx| {
        node(cx, "overview-stop-all").is_none()
    });
    program.shows(None, vcx);
    vcx.simulate_keystrokes("cmd-w");
    vcx.cx.run_until_parked();
    assert_eq!(
        program.quits.0.get(),
        1,
        "without agents it quits as before"
    );
}

/// The same by mouse: a click on the icon opens the overview, a click there stops the agent.
#[gpui::test]
fn without_a_window_the_mouse_finds_and_stops_agents(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("no-window-mouse");
    let program = Program::new(cx);
    let (_handle, vcx) = welcome(&settings, cx);
    let kept = Kept::new(&root, vcx);
    kept.agent
        .host
        .watch_stop(settings.join("agents-stopped.json"));
    assert!(vcx.simulate_close(), "the close button closes it");
    vcx.update(|window, _| window.remove_window());
    program.shows(Some("!"), vcx);
    assert_eq!(program.quits.0.get(), 0, "the program stays in the Dock");

    vcx.cx.update(agents_unseen::reopened);
    let vcx = opened(&mut vcx.cx);
    until(vcx, 20, "the stop is offered", |cx| {
        node(cx, "overview-stop-all").is_some()
    });
    click(vcx, "overview-stop-all");
    ended(&kept, vcx);
    click(vcx, "overview-stop-all");
    program.shows(None, vcx);
}

/// The menu's Stop All Agents reaches an agent while no window is open, and the stop holds until
/// the person resumes them (behaviour 10).
#[gpui::test]
fn the_menu_stops_agents_without_a_window(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("no-window-menu");
    let program = Program::new(cx);
    let (_handle, vcx) = welcome(&settings, cx);
    let kept = Kept::new(&root, vcx);
    let stop = settings.join("agents-stopped.json");
    kept.agent.host.watch_stop(stop.clone());
    vcx.simulate_keystrokes("cmd-w");
    program.shows(Some("!"), vcx);

    vcx.cx.update(|cx| cx.dispatch_action(&StopAllAgents));
    program.shows(None, vcx);
    assert!(kept.agent.host.snapshot(&kept.agent.id).unwrap().exited);
    assert!(stop.is_file(), "it holds");
    assert!(vcx.cx.update(|cx| welcome_window(cx)).is_none());
    vcx.cx.update(|cx| cx.dispatch_action(&ResumeAgents));
    vcx.cx.run_until_parked();
    assert!(!stop.exists());
}

/// Behaviour 18: an agent that begins to wait with no window open is told of once, by agent and
/// project, never by what it asks for, and the notice goes with the wait.
#[gpui::test]
fn a_notice_tells_that_an_agent_without_a_window_waits(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("notice");
    let program = Program::new(cx);
    let told = Arc::new(Recording::default());
    let through = NoticesThrough(told.clone());
    cx.update(|cx| cx.set_global(through));
    let (_handle, vcx) = welcome(&settings, cx);
    let kept = Kept::new(&root, vcx);
    vcx.simulate_keystrokes("cmd-w");
    program.shows(Some("!"), vcx);
    let shown = told.shown();
    let [notice] = shown.as_slice() else {
        panic!("one notice: {shown:?}")
    };
    assert_eq!(notice.title, "fake-1 · ws");
    assert_eq!(notice.body, "It waits for your answer.");
    assert!(kept.agent.waits(), "the notice answered nothing");
    kept.agent.host.stop(&kept.agent.id).unwrap();
    without_window(vcx, "it goes with the wait", || told.shown().is_empty());
}

fn ended(kept: &Kept, cx: &mut VisualTestContext) {
    until(cx, 20, "the agent ended", |_| {
        kept.agent.host.snapshot(&kept.agent.id).unwrap().exited
    });
    until(cx, 20, "the stop is shown", |cx| {
        node(cx, "overview-stop-all").is_some() && said(cx, "overview-stop-all") == "Resume Agents"
    });
}
