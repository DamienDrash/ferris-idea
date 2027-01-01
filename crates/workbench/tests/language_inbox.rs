//! `SPEC-0369` behaviour 14: the Agent Inbox's group titles and what a session's row says are in
//! the window's language. The agent is a fake (a shell script, no model, no network). A program of
//! its own: the language is every window's.

#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use ferris_idea_core::agent_host::{self, AgentDef, AgentState};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use ferris_idea_workbench::semantics;
use gpui::{TestAppContext, VisualTestContext};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-overview.sh"
);

fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let late = Instant::now() >= end;
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        if done(cx) {
            return;
        }
        assert!(!late, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(300));
    }
}

fn named(cx: &mut VisualTestContext, id: &str) -> Option<String> {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let node = tree.iter().find(|n| n.test_id() == Some(id))?;
        node.name().map(str::to_owned)
    })
}

/// The rows that are not a session's: the words of agents stay, the sentence around them is German.
fn the_other_rows_are_german() {
    use ferris_idea_core::ai_inbox::{Group, Item, Target};
    for (source, english, german) in [
        (
            "review",
            "T-1 Fix · in_review waits for your review",
            "T-1 Fix · ",
        ),
        (
            "assigned",
            "codex assigned you T-1 Fix · ready",
            "codex hat Ihnen T-1 Fix · ",
        ),
        (
            "question",
            "Question: Which parser?",
            "Frage: Which parser?",
        ),
        ("decision", "Decision: Use it", "Entscheidung: Use it"),
    ] {
        let mut item = Item {
            id: "x".into(),
            group: Group::ToReview,
            source,
            icon: "ai-done",
            who: "codex".into(),
            role: None,
            sentence: english.into(),
            since: 0,
            target: Target::Item { key: "T-1".into() },
            seen: false,
        };
        ferris_idea_workbench::inbox_view::said_row(&mut item);
        let said = item.sentence;
        assert!(said.starts_with(german), "{said}");
        assert!(
            !said.contains("in_review") && !said.ends_with("ready"),
            "{said}"
        );
    }
}

#[gpui::test]
fn the_agent_inbox_says_a_sessions_row_in_german(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    ferris_idea_workbench::language::apply_at_start(&ferris_idea_core::IdeSettings::default());
    ferris_idea_i18n::set_language("de");
    the_other_rows_are_german();
    let base = std::env::temp_dir().join(format!("ferris-inbox-de-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("ws")).unwrap();
    std::fs::create_dir_all(base.join("settings")).unwrap();
    let root = base.join("ws").canonicalize().unwrap();
    std::fs::write(root.join("command.json"), "\"ls\"").unwrap();
    std::fs::write(base.join("settings/agent-host.toml"), "").unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(base.join("settings/settings.toml")));
        let mut ide = ferris_idea_core::IdeSettings::default();
        ide.ai.enabled = true;
        ide.appearance.language = "de".into();
        cx.set_global(CurrentIdeSettings(ide));
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(gpui::px(1100.), gpui::px(760.)));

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
    let host = agent_host::shared(&root);
    let plan = agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 4).unwrap();
    until(cx, "the agent is ready", |_| {
        let state = host.snapshot(&id).unwrap().state;
        matches!(state, AgentState::WaitingForInput | AgentState::Idle)
    });
    host.prompt(&id, "go").unwrap();
    until(cx, "the agent asks", |_| {
        !host.snapshot(&id).unwrap().pending_approvals.is_empty()
    });
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AgentInbox", window, cx)
    });
    let row = format!("inbox-row-session:{id}");
    until(cx, "the row is there", |cx| named(cx, &row).is_some());
    let said = named(cx, &row).unwrap();
    let title = named(cx, "inbox-group-decide_now").unwrap();
    // Stopped before the assertions: a failure leaves no agent behind.
    host.stop(&id).unwrap();
    assert!(
        said.contains("braucht Ihre Freigabe") && !said.contains("is waiting"),
        "{said}"
    );
    assert!(title.starts_with("Jetzt entscheiden ("), "{title}");
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&base);
}
