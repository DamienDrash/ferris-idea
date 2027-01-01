//! The close button of a project window as the program opens it, a `local://` one: it asks about
//! agents like Close Project (`SPEC-0393` behaviours 5 and 6). And of a window whose files are on
//! another computer: its agents end with it and are named before (behaviour 31).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_core::agent_host::AgentState;
use ferris_idea_core::agent_keeper::{self, AtClose};
use ferris_idea_core::terminal_agents::Mode;
use ferris_idea_remote::inprocess::{InProcessProject, Setup};
use ferris_idea_remote::{LiveProject, Timing, Unsaved};
use ferris_idea_session::Right;
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView, project_windows, semantics};
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px, size};
use serde_json::json;

use super::choice::Agent;
use super::quitting::{asks, came, program};
use super::window::{alone, node, own_folders, press, settings_of, until};

/// The project at `root` in a window, opened as the program opens it.
fn opened<'a>(
    root: &Path,
    settings: &Path,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    settings_of(settings, cx);
    program(settings, cx);
    let state = settings.join("remote");
    cx.update(|cx| {
        cx.set_global(RemoteStateDir(state));
        project_windows::open_project(root, cx).unwrap();
    });
    let handle = cx.windows()[0];
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    cx
}

/// A click after which the window is gone: nothing of it can be drawn then.
fn click_last(cx: &mut VisualTestContext, name: &str) {
    let r = node(cx, name).unwrap().visible_bounds.unwrap();
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_click(at, Modifiers::none());
}

#[gpui::test]
fn the_close_button_asks_about_agents(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("close-button");
    let cx = opened(&root, &settings, cx);
    let agent = Agent::new(&root, cx);
    assert!(!cx.simulate_close(), "it asks first");
    let question = "Agents are still working in ws";
    assert_eq!(asks(cx).as_deref(), Some(question));
    press(cx, "escape");
    assert_eq!(asks(cx), None);
    assert!(agent.waits());

    assert!(!cx.simulate_close());
    click_last(cx, "agents-answer-0");
    let cx = came(&mut cx.cx);
    assert!(agent.waits(), "it goes on without the window");
    assert!(agent_keeper::without_window(&root));
    agent_keeper::window_closed(&root, AtClose::Stop);
    drop(agent);
    cx.run_until_parked();
}

/// Behaviour 6: an agent that only waits for its next message is kept without a question.
#[gpui::test]
fn the_close_button_keeps_agents_between_messages(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("close-button-idle");
    let cx = opened(&root, &settings, cx);
    let agent = Agent::new(&root, cx);
    agent.host.cancel(&agent.id).unwrap();
    until(cx, 20, "its turn ended", |_| {
        let s = agent.host.snapshot(&agent.id).unwrap();
        s.pending_approvals.is_empty() && s.state != AgentState::Working
    });
    assert!(cx.simulate_close(), "it closes at once");
    cx.update(|window, _| window.remove_window());
    let cx = came(&mut cx.cx);
    assert_eq!(asks(cx), None);
    assert!(!agent.host.snapshot(&agent.id).unwrap().exited);
    assert!(agent_keeper::without_window(&root));
    agent_keeper::window_closed(&root, AtClose::Stop);
}

/// Behaviour 3: Claude Code in a terminal ends with the window, so the close button asks before.
#[gpui::test]
fn the_close_button_names_claude_code_in_its_terminal(cx: &mut TestAppContext) {
    let _turn = alone();
    let (root, settings) = own_folders("close-button-terminal");
    let cx = opened(&root, &settings, cx);
    let bench = cx.update(|window, _| window.root::<WorkbenchView>().unwrap().unwrap());
    let claude = bench.read_with(cx, |b, _| b.terminal_agents());
    let started = claude.start(&settings, Mode::Manual, None).unwrap();
    let hook = json!({"hook_event_name": "UserPromptSubmit", "session_id": "abc-123",
        "permission_mode": "default", "prompt": "fix it"});
    let folder = settings.join("agent-sessions");
    let mut files = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path());
    let events = files.find(|p| p.extension().is_some_and(|e| e == "events"));
    std::fs::write(events.unwrap(), format!("{hook}\n")).unwrap();
    claude.poll(0);
    assert_eq!(claude.running_names().len(), 1);
    assert!(!cx.simulate_close(), "it asks first");
    let q = bench.read_with(cx, |b, _| b.drawn_question().cloned());
    let q = q.expect("a question");
    assert_eq!(q.message, "Stop running processes and close?");
    assert!(q.detail.contains("Claude Code"), "{}", q.detail);
    press(cx, "escape");
    assert_eq!(claude.running_names().len(), 1, "Escape ends nothing");
    drop(started);
    claude.remove_files();
}

/// Behaviour 31: agents on the host are named; Return and Escape end none, by keys and by mouse the
/// answer Stop Agents and Close closes the window.
#[gpui::test]
fn agents_on_a_host_are_named_before_they_end(cx: &mut TestAppContext) {
    let _turn = alone();
    cx.executor().allow_parking();
    for way in ["keys", "mouse"] {
        let (root, settings) = own_folders(&format!("close-host-{way}"));
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        settings_of(&settings, cx);
        program(&settings, cx);
        let state = settings.join("remote");
        cx.update(|cx| cx.set_global(RemoteStateDir(state)));
        let setup: Setup = Arc::new(|b| {
            let answer =
                json!({"agents": [{"id": "codex-1", "agent": "codex", "state": "working"}]});
            let handler = move |_: &ferris_idea_session::Call| Ok(answer.clone());
            b.register("agent", "agent.at_work", Right::Agents, Arc::new(handler));
        });
        let project = InProcessProject::open_fixed_with(
            "build-host",
            &root,
            &settings.join("state"),
            Duration::from_secs(600),
            None,
            Duration::ZERO,
            Some(setup),
        )
        .unwrap();
        let live = LiveProject::start(Box::new(project), Timing::default());
        let handle = cx
            .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
            .unwrap();
        let bench = handle
            .downcast::<WorkbenchView>()
            .unwrap()
            .root(cx)
            .unwrap();
        let vcx = VisualTestContext::from_window(handle, cx).into_mut();
        vcx.simulate_resize(size(px(1100.), px(760.)));
        until(vcx, 20, "the host said who is at work", |cx| {
            bench.read_with(cx, |b, _| !b.agents_ending_on_host().is_empty())
        });
        assert!(!vcx.simulate_close(), "it asks first");
        let q = bench.read_with(vcx, |b, _| b.drawn_question().cloned());
        let q = q.expect("a question");
        assert_eq!(q.message, "Agents are still working on the other computer");
        assert_eq!(
            q.detail,
            "Ends with the window:\nws (build-host): agent \"codex-1\" (working)"
        );
        press(vcx, "enter");
        assert!(node(vcx, "agents-question").is_none());
        assert!(vcx.windows().contains(&handle), "Return ends none");
        assert!(!vcx.simulate_close());
        if way == "keys" {
            // A key pressed as the question comes is not an answer.
            vcx.executor().advance_clock(Duration::from_secs(1));
            press(vcx, "tab");
            vcx.simulate_keystrokes("enter");
        } else {
            click_last(vcx, "agents-answer-0");
        }
        vcx.cx.run_until_parked();
        assert!(!vcx.windows().contains(&handle), "{way}: it closed");
        drop(bench);
        let _ = live.close(Unsaved::Discard);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
