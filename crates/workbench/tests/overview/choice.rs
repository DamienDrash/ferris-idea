//! Grouping and filter of the overview (`SPEC-0392` behaviour 21) and the overview in the Welcome
//! window (behaviour 22), each once with the mouse alone and once with the keys alone.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ferris_idea_core::agent_host::{self, AgentHost};
use ferris_idea_core::overview::kept::{self, GroupBy};
use ferris_idea_workbench::WelcomeView;
use ferris_idea_workbench::project_windows::{self, OnLastProjectClosed, RecentProjectsFile};
use ferris_idea_workbench::semantics::{self, Consumer};
use ferris_idea_workbench::welcome_model::Section;
use ferris_idea_workbench::welcome_view::{WelcomePluginsDir, show, welcome_window};
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

use super::tab::{task_row, waiting_agent};
use super::window::{
    alone, click, draw, focused, node, own_folders, press, settings_of, until, window,
};

/// `key`, Tab or Shift+Tab, until the control with test id `name` has the focus.
pub fn tab_to(cx: &mut VisualTestContext, key: &str, name: &str) {
    for _ in 0..20 {
        if focused(cx, name) {
            return;
        }
        cx.simulate_keystrokes(key);
    }
    panic!("{key} does not reach {name}");
}

fn chosen(cx: &mut VisualTestContext, name: &str) -> bool {
    node(cx, name).unwrap().node.is_selected() == Some(true)
}

/// Behaviour 21 with the mouse alone: the tasks stand under their agent, the group folds by a
/// click, and the choice is there again in the next tab. "Waiting for you" stays as it is.
#[gpui::test]
fn the_mouse_alone_groups_and_the_choice_is_kept(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("choice-mouse");
    let (_bench, cx) = window(&root, &settings, (1372., 900.), cx);
    let agent = Agent::new(&root, cx);
    let row = agent.row();
    click(cx, "overview-button");
    // Read once a second: a read before the agent asked lists the task alone.
    until(cx, 20, "the task is listed and waits", |cx| {
        node(cx, &row).is_some() && node(cx, "overview-waiting").is_some()
    });
    assert!(chosen(cx, "overview-group-project"));

    click(cx, "overview-group-agent");
    assert!(chosen(cx, "overview-group-agent"));
    assert!(!chosen(cx, "overview-group-project"));
    let group = "overview-agent-fake";
    let name = node(cx, group).unwrap().node.label().unwrap().to_owned();
    assert!(name.ends_with(", 1 task"), "{name}");
    assert!(node(cx, &row).is_some());
    click(cx, group);
    assert!(node(cx, &row).is_none(), "folded");
    assert!(node(cx, "overview-waiting").is_some(), "never hidden");

    let file = settings.join(kept::FILE);
    until(cx, 10, "the choice is written", |_| {
        let kept = kept::load(&file);
        kept.group_by == GroupBy::Agent && kept.folded.len() == 1
    });
    click(cx, "overview-tab-close");
    click(cx, "overview-button");
    until(cx, 10, "the choice is there again", |cx| {
        node(cx, group).is_some() && node(cx, &row).is_none()
    });
}

/// Behaviour 21 with the keys alone: Tab leads to the grouping and the filter, Space chooses, the
/// words leave only what has them, Escape clears them and then leads out.
#[gpui::test]
fn the_keys_alone_group_and_filter(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("choice-keys");
    let (bench, cx) = window(&root, &settings, (1372., 900.), cx);
    let agent = Agent::new(&root, cx);
    let row = agent.row();
    cx.simulate_keystrokes("alt-cmd-9");
    // Read once a second: a read before the agent asked lists the task alone.
    until(cx, 20, "the task is listed and waits", |cx| {
        node(cx, &row).is_some() && node(cx, "overview-waiting").is_some()
    });
    // From the first row on; the grouping stands between what waits and the projects.
    cx.simulate_keystrokes("home");
    tab_to(cx, "tab", "overview-group-state");
    press(cx, "space");
    assert!(chosen(cx, "overview-group-state"));

    tab_to(cx, "tab", "overview-filter");
    cx.simulate_input("needs approval");
    draw(cx);
    assert!(node(cx, &row).is_some(), "a word of its state");
    cx.simulate_input(" nowhere");
    draw(cx);
    assert!(node(cx, &row).is_none());
    assert!(node(cx, "overview-waiting").is_some(), "never shortened");
    let none = node(cx, "overview-empty").unwrap();
    assert_eq!(
        none.node.label(),
        Some("No project and no task has all these words.")
    );
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(node(cx, &row).is_some(), "Escape clears the words");
    // Down leads into the list, where ← folds.
    cx.simulate_keystrokes("down");
    draw(cx);
    cx.simulate_keystrokes("left");
    assert!(node(cx, &row).is_none(), "folded by a key");
    cx.simulate_keystrokes("right");
    assert!(node(cx, &row).is_some());
    tab_to(cx, "shift-tab", "overview-filter");
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.overview_shown()));
    assert!(agent.waits(), "none of it answered the request");
}

/// Stops the agent also when a test fails: its request would wait in the next one's overview.
pub struct Agent {
    pub host: Arc<AgentHost>,
    pub id: String,
    root: PathBuf,
}

impl Agent {
    pub fn new(root: &Path, cx: &mut VisualTestContext) -> Self {
        let host = agent_host::shared(root);
        let id = waiting_agent(&host, root, cx);
        let root = root.to_path_buf();
        Self { host, id, root }
    }

    pub fn row(&self) -> String {
        task_row(&self.root, &self.id)
    }

    pub fn waits(&self) -> bool {
        let s = self.host.snapshot(&self.id).unwrap();
        !s.exited && s.pending_approvals.len() == 1
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.host.stop(&self.id);
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

/// The Welcome window with files of its own.
pub fn welcome(
    settings: &Path,
    cx: &mut TestAppContext,
) -> (WindowHandle<WelcomeView>, &'static mut VisualTestContext) {
    semantics::set_consumer(Consumer::SelfTest, true);
    settings_of(settings, cx);
    let dir = settings.to_path_buf();
    cx.update(|cx| {
        cx.set_global(RecentProjectsFile(dir.join("recent-projects")));
        cx.set_global(WelcomePluginsDir(dir.join("plugins")));
        cx.set_global(OnLastProjectClosed(std::rc::Rc::new(|_| {})));
        show(cx);
    });
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).expect("it is open");
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    (handle, cx)
}

/// Behaviour 22: the Welcome window has the overview too, by a click and by its key, which leads
/// back; a task there opens its project with that session and answers nothing.
#[gpui::test]
fn the_welcome_window_has_it_too(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("choice-welcome");
    let (handle, cx) = welcome(&settings, cx);
    let agent = Agent::new(&root, cx);
    let row = agent.row();
    let section = |cx: &mut VisualTestContext| handle.update(cx, |w, _, _| w.section()).unwrap();

    cx.simulate_keystrokes("alt-cmd-9");
    until(cx, 20, "the task is listed", |cx| node(cx, &row).is_some());
    cx.simulate_keystrokes("alt-cmd-9");
    assert_eq!(section(cx), Section::Projects, "the key leads back");
    click(cx, "welcome-section-overview");
    assert_eq!(section(cx), Section::Overview);
    until(cx, 20, "it is listed again", |cx| node(cx, &row).is_some());
    // Nothing of the row is cut in the small window.
    let list = node(cx, "overview-list").unwrap().visible_bounds.unwrap();
    let all = node(cx, &row).unwrap().node.bounds().unwrap();
    assert!(
        all.x1 as f32 <= list.x + list.w + 0.5,
        "{all:?} in {list:?}"
    );

    // The window goes with the click: nothing of it can be drawn after.
    let at = node(cx, &row).unwrap().visible_bounds.unwrap();
    let at = gpui::point(gpui::px(at.x + at.w / 2.), gpui::px(at.y + 8.));
    let none = gpui::Modifiers::none();
    cx.simulate_mouse_down(at, gpui::MouseButton::Left, none);
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, none);
    let app: &mut TestAppContext = cx;
    app.run_until_parked();
    assert!(app.update(|cx| welcome_window(cx)).is_none(), "it closed");
    let shown = app.update(|cx| {
        let benches = project_windows::workbenches(cx);
        let [bench] = benches.as_slice() else {
            panic!("one project window")
        };
        let view = bench.read(cx).ai_chat_view();
        view.map(|v| v.read(cx).shown_session().to_owned())
    });
    assert_eq!(shown.as_deref(), Some(agent.id.as_str()));
    assert!(agent.waits());
}
