//! A terminal agent in the window (`SPEC-0357` v5.9 behaviour 35, AK-24): named in Settings ›
//! Agents, started by the person from + in its confined terminal, and shown read-only in its
//! session. The agent is a shell in the real macOS sandbox; no model, no network.

#![cfg(target_os = "macos")]

use gpui::TestAppContext;

use crate::agents_window::{
    agents, click, close, draw, node, own_folders, roll_to_agent, state, until, window,
};

/// What the authorization of the UI driver answers an external client with `ui` and `run` that
/// presses `n`.
fn driver_press(n: &ferris_idea_uidriver::tree::UiNode) -> Result<(), String> {
    use ferris_idea_uidriver::security::{Actor, Grants, authorize};
    let driver = Actor::External {
        client: "test".into(),
        session: "s".into(),
    };
    let press: ferris_idea_uidriver::action::Action =
        serde_json::from_value(serde_json::json!({"action": "click"})).unwrap();
    authorize(&driver, &press, Some(n), &[], &Grants::of(&["ui", "run"]))
        .map(drop)
        .map_err(|e| format!("{:?}", e.code))
}

#[gpui::test]
fn a_terminal_agent_starts_from_plus_and_shows_its_terminal(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "confined-plus",
        "[[agent]]\nid = \"term\"\nname = \"Shell agent\"\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"tty; stty size; echo confined-ready; exec sleep 60\"]\n[agent.adapter.terminal]\n",
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(ferris_idea_workbench::settings_model::Page::Ai, window, cx)
    });
    crate::ai_assistant_handtests::ai_page_settled(&bench, cx);
    roll_to_agent(cx, "settings-ai-agents-agent-term");
    let row = node(cx, "settings-ai-agents-agent-term").expect("the agent is listed");
    assert_eq!(
        row.raw_value(),
        Some("Terminal agent, in a confined terminal · no network")
    );
    cx.simulate_keystrokes("escape");
    draw(cx);

    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    let row = node(cx, "ai-new-agent-term").expect("the terminal agent is listed");
    assert_eq!(row.raw_value(), Some("Starts in a confined terminal"));
    click(cx, "ai-new-agent-term");
    let dialog = node(cx, "ai-confined").expect("the question is open");
    assert_eq!(
        dialog.name(),
        Some("Start Shell agent in a confined terminal")
    );
    let start = node(cx, "ai-confined-start").expect("Start is drawn");
    assert_eq!(driver_press(&start), Err("Reserved".into()), "{start:?}");
    assert!(agents(&bench, cx).read_with(cx, |v, _| v.rows().is_empty()));

    click(cx, "ai-confined-start");
    let (rows, note) = agents(&bench, cx).read_with(cx, |v, _| (v.rows().len(), v.note()));
    assert_eq!(rows, 1, "Start started it: {note:?}");
    assert!(node(cx, "ai-confined").is_none(), "the dialog closed");
    until(
        cx,
        20,
        "the confined terminal shows the agent's output",
        |cx| {
            node(cx, "ai-confined-screen")
                .and_then(|n| n.raw_value().map(str::to_owned))
                .is_some_and(|t| t.contains("confined-ready"))
        },
    );
    let screen = node(cx, "ai-confined-screen").unwrap();
    let text = screen.raw_value().unwrap();
    assert!(text.contains("/dev/ttys"), "its own terminal: {text:?}");
    // Its 40 rows; the columns of the start or those of the view, if it took them first.
    let cols =
        agents(&bench, cx).read_with(cx, |v, _| v.confined_size(&v.rows()[0].0).map(|s| s.cols));
    assert!(
        text.contains("40 120") || cols.is_some_and(|c| text.contains(&format!("40 {c}"))),
        "rows and columns: {text:?}"
    );
    // Read-only: no composer, so nothing typed reaches the agent.
    assert!(node(cx, "ai-confined-line").is_some());
    assert!(node(cx, "ai-question").is_none(), "no composer");
    assert_eq!(state(&bench, cx), "Working");

    close(cx);
    until(cx, 20, "Close ended it", |cx| {
        state(&bench, cx) != "Working"
    });
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0348` v9.9 behaviour 61a, AK-33, and v10.1 behaviour 61b, AK-35: the running confined
/// terminal takes the width of its view and the height of its panel, and the program is told;
/// its screen is a terminal tab that `terminal_read` reads.
#[gpui::test]
fn the_confined_terminal_fits_its_view_and_is_read_as_a_tab(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "confined-fit",
        "[[agent]]\nid = \"term\"\nname = \"Shell agent\"\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"trap 'echo size; stty size' WINCH; echo confined-ready; while :; do sleep 0.1; done\"]\n[agent.adapter.terminal]\n",
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    click(cx, "ai-new-agent-term");
    click(cx, "ai-confined-start");
    let view = agents(&bench, cx);
    let id = view.read_with(cx, |v, _| v.rows()[0].0.clone());
    let shows = |cx: &mut gpui::VisualTestContext, words: &str| {
        node(cx, "ai-confined-screen")
            .and_then(|n| n.raw_value().map(str::to_owned))
            .is_some_and(|t| t.contains(words))
    };
    until(cx, 20, "the agent runs", |cx| shows(cx, "confined-ready"));

    // The view is narrower than the 120 columns of the start: the terminal takes its width and the
    // panel's height, and the program learns the new size.
    until(cx, 20, "the terminal takes the view's width", |cx| {
        view.read_with(cx, |v, _| v.confined_size(&id))
            .is_some_and(|s| s.cols != 120)
    });
    let size = view.read_with(cx, |v, _| v.confined_size(&id)).unwrap();
    assert!((5..=200).contains(&size.rows), "{size:?}");
    assert!((20..120).contains(&size.cols), "{size:?}");
    let told = format!("{} {}", size.rows, size.cols);
    until(cx, 20, "the program is told the size", |cx| {
        shows(cx, &told)
    });

    // Its screen is a tab for `terminal_read`, read with that tool's right and masking.
    let registry = ferris_idea_terminal::TerminalRegistry::global();
    let name = format!("Agent {id} (confined)");
    let tab = registry
        .tabs(&root)
        .into_iter()
        .find(|t| t.name == name)
        .expect("listed for terminal_read");
    assert!(!tab.private && !tab.shared, "{tab:?}");
    let read = registry
        .read(&root, &name, |_, t| t.screen.text())
        .expect("read like any tab");
    assert!(
        read.contains("confined-ready") && read.contains(&told),
        "{read:?}"
    );

    // A lower window: the rows follow the panel's height (v10.1 behaviour 61b), the columns stay.
    cx.simulate_resize(gpui::size(gpui::px(1372.), gpui::px(600.)));
    until(cx, 20, "the terminal takes the panel's height", |cx| {
        view.read_with(cx, |v, _| v.confined_size(&id))
            .is_some_and(|s| s.rows < size.rows)
    });
    let lower = view.read_with(cx, |v, _| v.confined_size(&id)).unwrap();
    assert_eq!(lower.cols, size.cols);
    assert!(lower.rows >= 5, "{lower:?}");
    let told = format!("{} {}", lower.rows, lower.cols);
    until(cx, 20, "the program is told the lower size", |cx| {
        shows(cx, &told)
    });

    close(cx);
    until(cx, 20, "Close ended it", |cx| {
        state(&bench, cx) != "Working"
    });
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0363` AK-54: the question before a confined terminal by keys alone: Cancel and Start; the
/// Return that opened it, a held one and one a program sent start nothing. Its session has no
/// message field, so the window itself has the keys. The first test does the same by mouse.
#[gpui::test]
fn a_confined_terminal_starts_by_keyboard(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "confined-keys",
        "[[agent]]\nid = \"term\"\nname = \"Shell agent\"\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"echo confined-ready; exec sleep 60\"]\n[agent.adapter.terminal]\n",
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    let press = |cx: &mut gpui::VisualTestContext, keys: &str| {
        cx.simulate_keystrokes(keys);
        draw(cx);
    };
    let started = |cx: &mut gpui::VisualTestContext| {
        agents(&bench, cx).read_with(cx, |v, _| !v.rows().is_empty())
    };
    click(cx, "ai-new");
    click(cx, "ai-new-agent-term");
    press(cx, "enter");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "ai-confined").is_none(), "Cancel by key");
    click(cx, "ai-new");
    click(cx, "ai-new-agent-term");
    press(cx, "down");
    press(cx, "down");
    ferris_idea_workbench::semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    draw(cx);
    assert!(!started(cx), "nothing is started yet");
    press(cx, "enter");
    assert!(started(cx), "Return starts it");
    until(cx, 20, "the confined terminal shows its output", |cx| {
        node(cx, "ai-confined-screen")
            .and_then(|n| n.raw_value().map(str::to_owned))
            .is_some_and(|t| t.contains("confined-ready"))
    });
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert!(
        cx.update(|window, cx| chat.read(cx).scope().is_focused(window)),
        "the window has the keys"
    );
    close(cx);
    until(cx, 20, "Close ended it", |cx| {
        state(&bench, cx) != "Working"
    });
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
