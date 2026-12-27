//! Window checks of the Session History tool window (`SPEC-0344` v3 AK-9): the action shows the
//! project's recorded sessions newest first, the newest selected with its summary and timeline; a
//! token in a recorded argument is masked; every node only reads; a click shows another session;
//! the action hides the window; Play, Pause, Step and Speed replay a session by `offset_ms` on the
//! test clock (AK-10). Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_core::session_history::{
    Event, Outcome, Retention, SessionWriter, ToolCall, history_dir, now_ms,
};
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::semantics::{self, Effect};
use ferris_idea_workbench::{SessionHistoryToolView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::json;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-sh-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn call(tool: &str, outcome: Outcome, error: Option<&str>) -> Event {
    // Written as a hand-edited or older file would hold it: the window masks it once more.
    Event::ToolCall(ToolCall {
        tool: tool.into(),
        arguments: json!({"path": "src/a.rs", "note": concat!("ghp_", "FAKEFAKEFAKEFAKEFAKEFAKEFAKE0000")}),
        redacted: 0,
        result_bytes: 64,
        duration_ms: 40,
        outcome,
        error: error.map(str::to_owned),
    })
}

/// Two sessions of `root`: an older one with one call, a newer one with calls, cost and gates.
fn record(settings: &std::path::Path, root: &std::path::Path) -> (String, String) {
    let dir = history_dir(&settings.join(ferris_idea_core::GRANT_FILE));
    let t = now_ms() - 60_000;
    let mut old = SessionWriter::start(&dir, root, "bot 1.0", t, Retention::default()).unwrap();
    old.record(call("read_file", Outcome::Ok, None), t + 10)
        .unwrap();
    let t = t + 30_000;
    let mut new = SessionWriter::start(&dir, root, "claude 2.1", t, Retention::default()).unwrap();
    new.record(call("read_file", Outcome::Ok, None), t + 100)
        .unwrap();
    let cost = Event::Cost {
        model: "opus".into(),
        input_tokens: 1200,
        output_tokens: 300,
        cost_micros: Some(40_000),
        currency: Some("USD".into()),
        estimate: false,
        billed: None,
    };
    new.record(cost, t + 200).unwrap();
    let gate = Event::CheckGate {
        gate: "tests".into(),
        passed: false,
        findings: 3,
    };
    new.record(gate, t + 300).unwrap();
    new.record(
        call("run", Outcome::Refused, Some("no `run` right")),
        t + 1500,
    )
    .unwrap();
    (old.id().to_owned(), new.id().to_owned())
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn tree(cx: &mut VisualTestContext) -> Vec<ferris_idea_uidriver::tree::UiNode> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .map(|t| t.iter().cloned().collect())
            .unwrap_or_default()
    })
}

fn node(cx: &mut VisualTestContext, name: &str) -> Option<ferris_idea_uidriver::tree::UiNode> {
    tree(cx).into_iter().find(|n| n.test_id() == Some(name))
}

fn advance(cx: &mut VisualTestContext, ms: u64) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(ms));
    draw(cx);
}

/// The window shown on the sessions recorded by [`record`], read.
struct Shown {
    bench: Entity<WorkbenchView>,
    tool: Entity<SessionHistoryToolView>,
    cx: &'static mut VisualTestContext,
    dirs: [PathBuf; 2],
    /// The older and the newer session.
    ids: (String, String),
}

fn shown(cx: &mut TestAppContext, name: &str) -> Shown {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = temp(&format!("{name}-root"));
    let settings = temp(&format!("{name}-settings"));
    let ids = record(&settings, &root);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    bench.update(cx, |b, _| b.use_agent_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.SessionHistory", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.session_history_tool())
        .expect("the Session History window");
    settle(&tool, cx);
    Shown {
        bench,
        tool,
        cx,
        dirs: [root, settings],
        ids,
    }
}

fn click(cx: &mut VisualTestContext, id: &str) {
    draw(cx);
    let r = node(cx, id)
        .and_then(|n| n.visible_bounds)
        .unwrap_or_else(|| panic!("{id} is in view"));
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
}

fn settle(tool: &Entity<SessionHistoryToolView>, cx: &mut VisualTestContext) {
    for _ in 0..50 {
        draw(cx);
        if tool.read_with(cx, |t, _| t.loaded() && !t.busy()) {
            return;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    panic!("the Session History window did not read the sessions");
}

/// SPEC-0344 v3 AK-9.
#[gpui::test]
fn the_session_history_window_lists_and_shows_a_session(cx: &mut TestAppContext) {
    let Shown {
        bench,
        tool,
        cx,
        dirs,
        ids: (old, new),
    } = shown(cx, "list");
    assert_eq!(
        ToolWindow::from_id("session_history"),
        Some(ToolWindow::SessionHistory)
    );
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::SessionHistory)));

    // Newest first, the newest selected with its summary.
    let ids: Vec<String> = tool.read_with(cx, |t, _| {
        t.sessions().iter().map(|s| s.id.clone()).collect()
    });
    assert_eq!(ids, [new.clone(), old.clone()]);
    assert_eq!(
        tool.read_with(cx, |t, _| t.selected().map(str::to_owned)),
        Some(new.clone())
    );
    let row = node(cx, &format!("session-history-session-{new}")).expect("the session's row");
    assert!(
        row.name().unwrap().contains("2 calls · 1 refused"),
        "{row:?}"
    );
    let summary = tool.read_with(cx, |t, _| t.summary().to_vec());
    assert!(summary.contains(&("Check gates", "0 passed · 1 failed: tests".into())));
    assert!(summary.contains(&(
        "Cost",
        "1200 tokens in · 300 tokens out · 0.0400 USD · opus".into()
    )));
    let cost = node(cx, "session-history-summary-Cost").expect("the cost line");
    assert!(cost.name().unwrap().contains("1200 tokens in"));

    // The timeline in order; the refusal says why; the token is masked.
    let timeline = tool.read_with(cx, |t, _| t.timeline().to_vec());
    let kinds: Vec<&str> = timeline
        .iter()
        .map(|r| r.title.split(" · ").nth(1).unwrap())
        .collect();
    assert_eq!(kinds, ["start", "read_file", "cost", "check gate", "run"]);
    assert!(timeline[4].failed && timeline[4].detail.contains("no `run` right"));
    let line = node(cx, "session-history-line-1").expect("the first call's row");
    assert!(line.raw_value().unwrap().contains("src/a.rs"), "{line:?}");
    let nodes = tree(cx);
    assert!(nodes.iter().all(|n| {
        let text = format!("{:?}{:?}", n.name(), n.raw_value());
        !text.contains("ghp_")
    }));
    // Everything only reads (behaviour 20) but the switch and Delete (v6 behaviour 34).
    for n in nodes.iter().filter(|n| {
        n.test_id()
            .is_some_and(|id| id.starts_with("session-history-"))
    }) {
        let writes = matches!(
            n.test_id(),
            Some("session-history-recording" | "session-history-delete")
        );
        let expected: &[Effect] = if writes {
            &[Effect::Write]
        } else {
            &[Effect::None]
        };
        assert!(n.effects.as_deref().is_none_or(|e| e == expected), "{n:?}");
    }

    // A click on the older session shows it.
    let r = node(cx, &format!("session-history-session-{old}"))
        .and_then(|n| n.visible_bounds)
        .expect("the older session's row is in view");
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    settle(&tool, cx);
    assert_eq!(
        tool.read_with(cx, |t, _| t.selected().map(str::to_owned)),
        Some(old)
    );
    assert_eq!(tool.read_with(cx, |t, _| t.timeline().len()), 2);

    // SPEC-0344 v6 AK-14: the switch turns recording off and on; Delete asks once, then deletes.
    click(cx, "session-history-recording");
    settle(&tool, cx);
    assert!(!tool.read_with(cx, |t, _| t.recording()));
    assert!(node(cx, "session-history-off").is_some());
    click(cx, "session-history-recording");
    settle(&tool, cx);
    assert!(tool.read_with(cx, |t, _| t.recording()));
    click(cx, "session-history-delete");
    draw(cx);
    let ask = node(cx, "session-history-delete").expect("Delete");
    assert_eq!(ask.name(), Some("Delete session? Click again"));
    assert_eq!(tool.read_with(cx, |t, _| t.sessions().len()), 2);
    click(cx, "session-history-delete");
    settle(&tool, cx);
    assert_eq!(tool.read_with(cx, |t, _| t.sessions().len()), 1);

    // The action hides it again.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.SessionHistory", window, cx)
    });
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::SessionHistory)));
    for d in dirs {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-0344 v3 AK-10.
#[gpui::test]
fn the_session_history_window_replays_a_session(cx: &mut TestAppContext) {
    let Shown { tool, cx, dirs, .. } = shown(cx, "replay");
    let cursor = |tool: &Entity<SessionHistoryToolView>, cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.replay().map(|r| (r.cursor, r.playing)))
    };
    assert!(
        node(cx, "session-history-line-1").is_some(),
        "all lines before a replay"
    );

    // Play shows the first line alone; the next ones come at their offsets (100, 200, 300 ms).
    tool.update(cx, |t, cx| t.play(cx));
    draw(cx);
    assert_eq!(cursor(&tool, cx), Some((0, true)));
    assert!(node(cx, "session-history-line-0").unwrap().selected() == Some(true));
    assert!(node(cx, "session-history-line-1").is_none());
    assert!(node(cx, "session-history-pause").is_some());
    advance(cx, 150);
    assert_eq!(cursor(&tool, cx), Some((1, true)));
    advance(cx, 200);
    assert_eq!(cursor(&tool, cx), Some((3, true)));

    // Pause holds; Step shows the last line at once and the replay ends there.
    tool.update(cx, |t, cx| t.pause(cx));
    advance(cx, 3000);
    assert_eq!(cursor(&tool, cx), Some((3, false)));
    tool.update(cx, |t, cx| t.step(cx));
    draw(cx);
    assert_eq!(cursor(&tool, cx), Some((4, false)));
    let last = node(cx, "session-history-line-4").expect("the last line in view");
    assert_eq!(last.selected(), Some(true));

    // Speed 2× halves the waits; Play at the end starts again from the first line.
    tool.update(cx, |t, cx| t.cycle_speed(cx));
    let speed = node(cx, "session-history-speed").expect("the Speed button");
    assert_eq!(speed.name(), Some("Speed 2×"));
    assert_eq!(speed.effects, Some(vec![Effect::None]));
    tool.update(cx, |t, cx| t.play(cx));
    advance(cx, 60);
    assert_eq!(cursor(&tool, cx), Some((1, true)));

    // Refresh ends the replay and shows the whole timeline.
    tool.update(cx, |t, cx| t.refresh(cx));
    settle(&tool, cx);
    assert_eq!(cursor(&tool, cx), None);
    assert!(node(cx, "session-history-line-1").is_some());
    for d in dirs {
        let _ = std::fs::remove_dir_all(d);
    }
}
