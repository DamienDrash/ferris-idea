//! The overview of all projects and tasks (`SPEC-0392`): opened, used and left in a real window,
//! once with the mouse alone and once with the keys alone, with agents at work in two projects. The
//! agent is a fake (a shell script, no model, no network).

use std::path::Path;
use std::sync::Arc;

use ferris_idea_core::agent_host::{self, AgentDef, AgentHost, AgentState};
use ferris_idea_workbench::{WorkbenchView, project_windows};
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::window::{alone, click, draw, node, own_folders, until, window};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/fake-acp-agent.sh"
);

/// The key of the overview (`SPEC-0028` behaviour 21).
const KEY: &str = "alt-cmd-9";

/// Starts the fake agent in `host` and lets it wait for an approval.
pub fn waiting_agent(host: &Arc<AgentHost>, root: &Path, cx: &mut VisualTestContext) -> String {
    let def = AgentDef {
        id: "fake".into(),
        name: None,
        command: "/bin/sh".into(),
        args: vec![FAKE.into()],
        env: vec![],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: false,
        adapter: Default::default(),
    };
    let plan = agent_host::plan(&def, root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 4).unwrap();
    until(cx, 20, "the agent is ready", |_| {
        host.snapshot(&id).unwrap().state == AgentState::WaitingForInput
    });
    host.prompt(&id, "needs-approval").unwrap();
    until(cx, 20, "the agent asks", |_| {
        !host.snapshot(&id).unwrap().pending_approvals.is_empty()
    });
    id
}

/// The window is the one of the project at `root`, as after opening it.
fn register(root: &Path, cx: &mut VisualTestContext) {
    let root = root.to_path_buf();
    cx.update(|window, cx| {
        let handle = window.window_handle();
        project_windows::register_window(&root, handle, cx);
    });
}

fn shown(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    bench.read_with(cx, |b, _| b.overview_shown())
}

pub fn task_row(root: &Path, session: &str) -> String {
    format!("overview-task-{}-{session}", root.display())
}

/// Behaviours 22 and 23: button, tab and × with the mouse alone; the tab stays behind another one.
#[gpui::test]
fn the_mouse_alone_opens_and_leaves_it(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("overview-mouse");
    let (bench, cx) = window(&root, &settings, (1372., 900.), cx);
    assert!(node(cx, "overview-tab").is_none(), "closed at first");

    click(cx, "overview-button");
    assert!(shown(&bench, cx));
    let project = format!("overview-project-{}", root.display());
    until(cx, 10, "the own project is listed", |cx| {
        node(cx, &project).is_some()
    });
    click(cx, "overview-button");
    assert!(!shown(&bench, cx), "the button leads back");

    click(cx, "overview-tab");
    assert!(shown(&bench, cx), "the tab stayed");
    click(cx, "overview-tab-close");
    assert!(!shown(&bench, cx));
    assert!(node(cx, "overview-tab").is_none());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// Behaviours 22 and 23: the key opens it with the focus in the list and leads back; Escape does
/// too; Close Tab closes the tab in front.
#[gpui::test]
fn the_keys_alone_open_and_leave_it(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("overview-keys");
    let (bench, cx) = window(&root, &settings, (1372., 900.), cx);
    cx.simulate_keystrokes(KEY);
    assert!(shown(&bench, cx));
    let focused = cx.update(|window, cx| {
        let view = bench.read(cx).overview_view().expect("its view is made");
        view.read(cx).focus().is_focused(window)
    });
    assert!(focused, "the list has the keys");
    cx.simulate_keystrokes(KEY);
    assert!(!shown(&bench, cx), "the key leads back");
    cx.simulate_keystrokes(KEY);
    assert!(shown(&bench, cx));
    cx.simulate_keystrokes("escape");
    assert!(!shown(&bench, cx));
    assert!(node(cx, "overview-tab").is_some(), "its tab stays");
    cx.simulate_keystrokes(KEY);
    cx.simulate_keystrokes("cmd-w");
    draw(cx);
    assert!(node(cx, "overview-tab").is_none(), "Close Tab closes it");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// AK-12 in part and behaviour 20: a task of another project is listed here and counted in the
/// header; Return on it brings that session to its window, answers no request and stops nothing.
#[gpui::test]
fn a_task_of_another_project_is_reached_and_nothing_stops(cx: &mut TestAppContext) {
    let _turn = alone();
    let (other_root, other_settings) = own_folders("overview-other");
    let (other, other_cx) = window(&other_root, &other_settings, (1372., 900.), cx);
    register(&other_root, other_cx);
    let other_host = agent_host::shared(&other_root);
    let there = waiting_agent(&other_host, &other_root, other_cx);

    let (root, settings) = own_folders("overview-own");
    let (bench, cx) = window(&root, &settings, (1372., 900.), cx);
    register(&root, cx);
    let host = agent_host::shared(&root);
    let here = waiting_agent(&host, &root, cx);

    click(cx, "overview-button");
    let row = task_row(&other_root, &there);
    until(cx, 20, "both tasks are listed", |cx| {
        node(cx, &row).is_some() && node(cx, &task_row(&root, &here)).is_some()
    });
    let name = node(cx, &row)
        .unwrap()
        .node
        .label()
        .unwrap_or_default()
        .to_owned();
    assert!(name.starts_with("Needs approval, "), "{name}");
    until(cx, 20, "both are counted", |cx| {
        bench.read_with(cx, |b, _| b.overview_waiting()) == 2
    });

    // By keys to the row: down until it is the selected one.
    cx.simulate_keystrokes("home");
    for _ in 0..50 {
        if node(cx, &row).is_some_and(|n| n.node.is_selected() == Some(true)) {
            break;
        }
        cx.simulate_keystrokes("down");
    }
    assert_eq!(node(cx, &row).unwrap().node.is_selected(), Some(true));
    cx.simulate_keystrokes("enter");
    until(cx, 10, "the session is shown in its window", |cx| {
        other.read_with(cx, |b, cx| {
            b.ai_chat_view()
                .is_some_and(|v| v.read(cx).shown_session() == there)
        })
    });
    for (host, id) in [(&other_host, &there), (&host, &here)] {
        let s = host.snapshot(id).unwrap();
        assert!(!s.exited, "it still runs");
        assert_eq!(s.pending_approvals.len(), 1, "Return answered nothing");
        // Its turn goes on where it stood, and its words arrive.
        let choice = agent_host::Choice::Option("reject".into());
        host.respond(id, s.pending_approvals[0].request, choice)
            .unwrap();
        until(cx, 10, "it goes on", |_| {
            let (_, said, more) = host.read(id, 0, 1000).unwrap();
            assert!(!more);
            let whole = said.windows(2).all(|two| two[1].seq == two[0].seq + 1);
            assert!(whole, "none of its output is lost");
            said.iter().any(|e| e.text.contains("rejected"))
        });
        let _ = host.stop(id);
    }
    for root in [root, other_root] {
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}

/// Behaviour 23: ← folds a project, → unfolds it, and the arrow beside its name does the same for
/// the mouse.
#[gpui::test]
fn a_project_folds_by_key_and_by_click(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("overview-fold");
    let (_bench, cx) = window(&root, &settings, (1372., 900.), cx);
    let host = agent_host::shared(&root);
    let id = waiting_agent(&host, &root, cx);
    let row = task_row(&root, &id);
    click(cx, "overview-button");
    until(cx, 20, "the task is listed", |cx| node(cx, &row).is_some());

    let fold = format!("overview-fold-{}", root.display());
    click(cx, &fold);
    assert!(node(cx, &row).is_none(), "folded by a click");
    click(cx, &fold);
    assert!(node(cx, &row).is_some());

    // A click on the project's row selects it; from there the keys go on.
    click(cx, &format!("overview-project-{}", root.display()));
    cx.simulate_keystrokes("left");
    assert!(node(cx, &row).is_none(), "folded by ←");
    cx.simulate_keystrokes("right");
    assert!(node(cx, &row).is_some());
    let _ = host.stop(&id);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
