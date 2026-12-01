//! The Agents tab of the AI Chat tool window in the window (`SPEC-0357` AK-1 to AK-4, OBS-0121
//! gaps A7–A11): a fake ACP agent (a shell script, no model, no network, no credentials) started,
//! prompted, approved and refused through cards with their diff, a turn's changes undone, ACP
//! programs found and added — with real clicks, keys and typing.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_workbench::AiTab;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{self, Effect};
use ferris_idea_workbench::{AgentsView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

type Bench = Entity<WorkbenchView>;

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/fake-acp-agent.sh"
);

/// A workspace, a settings folder beside it (outside it, as `agent-host.toml` must be) and a
/// folder with fake `gemini` and `agy` programs.
fn folders() -> (PathBuf, PathBuf, PathBuf) {
    let base =
        std::env::temp_dir().join(format!("ferris-idea-agents-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, settings, bin) = (base.join("ws"), base.join("settings"), base.join("bin"));
    for d in [&root, &settings, &bin] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(root.join("notes.txt"), "hello\n").unwrap();
    std::fs::write(
        settings.join("agent-host.toml"),
        format!("[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"),
    )
    .unwrap();
    for (name, mode) in [("gemini", 0o755), ("agy", 0o755), ("codex-acp", 0o644)] {
        std::fs::write(bin.join(name), "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(mode)).unwrap();
    }
    (
        root.canonicalize().unwrap(),
        settings.canonicalize().unwrap(),
        bin.canonicalize().unwrap(),
    )
}

fn window(
    root: &Path,
    settings: &Path,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    cx.run_until_parked();
    (bench, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear());
}

fn until(
    cx: &mut VisualTestContext,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        draw(cx);
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(300));
    }
    panic!("timed out: {what}");
}

/// The node with test id `name` in the semantic tree of the frame just drawn.
fn node(cx: &mut VisualTestContext, name: &str) -> Option<ferris_idea_uidriver::tree::UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter()
            .filter(|n| n.test_id() == Some(name))
            .find(|n| n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.))
            .cloned()
    })
}

fn click(cx: &mut VisualTestContext, name: &str) {
    let n = node(cx, name).unwrap_or_else(|| panic!("{name} is drawn and in view"));
    let r = n.visible_bounds.unwrap();
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    draw(cx);
}

fn agents(bench: &Bench, cx: &mut VisualTestContext) -> Entity<AgentsView> {
    bench.read_with(cx, |b, cx| {
        b.ai_chat_view()
            .and_then(|v| v.read(cx).agents_view())
            .expect("the Agents tab is made")
    })
}

fn prompt(cx: &mut VisualTestContext, text: &str) {
    click(cx, "agents-prompt");
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    draw(cx);
}

fn texts(bench: &Bench, cx: &mut VisualTestContext) -> String {
    agents(bench, cx).read_with(cx, |v, _| v.texts().join("\n"))
}

fn state(bench: &Bench, cx: &mut VisualTestContext) -> String {
    agents(bench, cx).read_with(cx, |v, _| {
        v.rows().last().map(|r| r.1.clone()).unwrap_or_default()
    })
}

#[gpui::test]
fn agents_are_found_started_prompted_approved_refused_and_undone(cx: &mut TestAppContext) {
    let (root, settings, bin) = folders();
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-tab-agents");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(chat.read_with(cx, |v, _| v.tab()), AiTab::Agents);
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(vec![bin.clone()], cx));
    draw(cx);

    // AK-4: installed ACP programs are offered; Add writes the configuration (reserved for the
    // person: the button carries the effect the UI driver refuses).
    let found = agents(&bench, cx).read_with(cx, |v, _| v.found());
    assert_eq!(
        found,
        vec![
            ("Gemini CLI".to_owned(), false),
            ("Antigravity".to_owned(), false)
        ]
    );
    let add = node(cx, "agents-add-gemini").expect("Add is drawn");
    assert_eq!(add.effects, Some(vec![Effect::Trust]));
    click(cx, "agents-add-gemini");
    let file = std::fs::read_to_string(settings.join("agent-host.toml")).unwrap();
    assert!(
        file.contains("id = \"gemini\"") && file.contains("--acp"),
        "{file}"
    );
    assert!(
        file.contains(&bin.join("gemini").display().to_string()),
        "{file}"
    );
    let mode = std::fs::metadata(settings.join("agent-host.toml"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(
        node(cx, "agents-start-gemini").is_some(),
        "the added agent can be started"
    );
    assert!(node(cx, "agents-add-gemini").is_none());

    // AK-1: Start, prompt, answer, Idle.
    click(cx, "agents-start-fake");
    until(cx, 10, "the agent needs input", |cx| {
        state(&bench, cx) == "Needs input"
    });
    prompt(cx, "hello");
    until(cx, 10, "the answer arrives", |cx| {
        texts(&bench, cx).contains("message: echo: hello")
    });
    until(cx, 10, "the agent is idle", |cx| {
        state(&bench, cx) == "Idle"
    });
    assert!(texts(&bench, cx).contains("prompt: hello"));

    // AK-2: a card with the diff, no Always allow; the tab counts the agent; Reject, then the
    // repeated request carries the mark.
    prompt(cx, "edit-twice");
    until(cx, 10, "a card is shown", |cx| {
        node(cx, "agents-card-1").is_some()
    });
    let card = node(cx, "agents-card-1").unwrap();
    assert!(card.name().unwrap().contains("Edit notes.txt"), "{card:?}");
    let allow = node(cx, "agents-allow-1-allow").expect("Allow once is drawn");
    assert_eq!(
        allow.effects,
        Some(vec![Effect::Trust]),
        "approving is reserved for the person"
    );
    let reject = node(cx, "agents-reject-1-reject").expect("Reject is drawn");
    assert_eq!(reject.effects, Some(vec![Effect::None]));
    let tab = node(cx, "ai-tab-agents").unwrap();
    assert_eq!(tab.name(), Some("Agents (1)"));
    let shown = cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .unwrap()
            .iter()
            .filter_map(|n| n.name().map(str::to_owned))
            .collect::<Vec<_>>()
            .join("\n")
    });
    assert!(
        !shown.to_lowercase().contains("always"),
        "no standing approval is offered"
    );
    click(cx, "agents-reject-1-reject");
    until(cx, 10, "the repeated request is shown", |cx| {
        node(cx, "agents-card-2").is_some()
    });
    let marked = agents(&bench, cx).read_with(cx, |v, _| v.texts().join("\n"));
    assert!(
        marked.contains("you refused a similar request in this turn (request 1)"),
        "{marked}"
    );
    click(cx, "agents-reject-2-reject");
    until(cx, 10, "the refused turn ends", |cx| {
        state(&bench, cx) == "Idle"
    });
    assert_eq!(
        std::fs::read_to_string(root.join("notes.txt")).unwrap(),
        "hello\n"
    );

    // Allow once, pressed by the person in the window.
    prompt(cx, "needs-approval");
    until(cx, 10, "the approval card", |cx| {
        node(cx, "agents-card-3").is_some()
    });
    click(cx, "agents-allow-3-allow");
    until(cx, 10, "the approved turn ends", |cx| {
        texts(&bench, cx).contains("message: approved")
    });

    // AK-3: the turn's changes and Undo.
    std::fs::remove_file(root.join("notes.txt")).unwrap();
    prompt(cx, "write-files");
    until(cx, 10, "the changes block", |cx| {
        node(cx, "agents-changes").is_some()
    });
    let block = node(cx, "agents-changes").unwrap();
    assert_eq!(block.name(), Some("Turn 4 changed 2 file(s)"));
    assert!(root.join("Built.class").exists());
    click(cx, "agents-undo");
    assert!(!root.join("Built.class").exists());
    assert!(!root.join("notes.txt").exists());
    let note = agents(&bench, cx).read_with(cx, |v, _| v.note()).unwrap();
    assert_eq!(note, "Turn 4 undone: 2 file(s) put back");

    // Stop ends it Done.
    let id = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    click(cx, &format!("agents-stop-{id}"));
    until(cx, 10, "the agent is done", |cx| {
        state(&bench, cx) == "Done"
    });
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0348` v3 AK-10 in the window: an agent that needs a sign-in offers its method, a click
/// signs in (the button is reserved for the person), the mode button switches to what the agent
/// reports, the row shows the title, and "+ File" attaches the open file to the next prompt only.
#[gpui::test]
fn agents_take_modes_models_sign_in_and_context(cx: &mut TestAppContext) {
    // Folders of its own: the other test of this file uses `folders()` at the same time.
    let base = std::env::temp_dir().join(format!("ferris-idea-agents-v3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, settings) = (base.join("ws"), base.join("settings"));
    for d in [&root, &settings] {
        std::fs::create_dir_all(d).unwrap();
    }
    let (root, settings) = (
        root.canonicalize().unwrap(),
        settings.canonicalize().unwrap(),
    );
    std::fs::write(root.join("notes.txt"), "hello\n").unwrap();
    let v3 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/fake-acp-agent-v3.sh"
    );
    std::fs::write(
        settings.join("agent-host.toml"),
        format!("[[agent]]\nid = \"v3\"\ncommand = \"/bin/sh\"\nargs = [\"{v3}\"]\n"),
    )
    .unwrap();
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("notes.txt"), window, cx);
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-tab-agents");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "agents-start-v3");
    until(cx, 10, "the agent waits for a sign-in", |cx| {
        node(cx, "agents-sign-in-0").is_some()
    });
    let sign_in = node(cx, "agents-sign-in-0").unwrap();
    assert!(
        sign_in
            .effects
            .as_deref()
            .unwrap_or(&[])
            .contains(&Effect::Trust)
    );
    click(cx, "agents-sign-in-0");
    until(cx, 10, "the session opens with its modes", |cx| {
        node(cx, "agents-mode").is_some()
    });
    assert_eq!(
        node(cx, "agents-mode").unwrap().raw_value(),
        Some("Mode: Ask")
    );
    click(cx, "agents-mode");
    until(cx, 10, "the agent reports the next mode", |cx| {
        node(cx, "agents-mode").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Mode: Code".into())
    });
    click(cx, "agents-attach-file");
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.context_labels()),
        vec!["notes.txt".to_owned()]
    );
    prompt(cx, "Summarise");
    until(cx, 10, "the answer comes", |cx| {
        texts(&bench, cx).contains("echo: Summarise")
    });
    assert!(
        texts(&bench, cx).contains("Context — notes.txt"),
        "{}",
        texts(&bench, cx)
    );
    assert!(agents(&bench, cx).read_with(cx, |v, _| v.context_labels().is_empty()));
    let row = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    let title = node(cx, &format!("agents-row-{row}")).unwrap();
    assert!(
        title.name().unwrap_or("").contains("Summarise"),
        "{title:?}"
    );
}

/// The names of every node drawn with a test id starting with `prefix`.
fn names_with(cx: &mut VisualTestContext, prefix: &str) -> Vec<(String, String)> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .map(|t| {
                t.iter()
                    .filter(|n| n.test_id().is_some_and(|i| i.starts_with(prefix)))
                    .filter(|n| n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.))
                    .map(|n| {
                        (
                            n.test_id().unwrap_or("").to_owned(),
                            n.name().unwrap_or("").to_owned(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// A workspace and settings folder of its own with `agents` as `agent-host.toml`.
fn own_folders(name: &str, agents: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("ferris-idea-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, settings) = (base.join("ws"), base.join("settings"));
    for d in [&root, &settings] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(root.join("notes.txt"), "hello\n").unwrap();
    std::fs::write(settings.join("agent-host.toml"), agents).unwrap();
    (
        root.canonicalize().unwrap(),
        settings.canonicalize().unwrap(),
    )
}

const FULL_ACCESS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-full-access.sh"
);

/// `SPEC-0357` v4 AK-12 (hand test 220, IMP-0589): the agent list stands above the selected
/// agent's card; the Add or start an agent area is open while no agent exists, closes on Start
/// and opens again on a click; a row has its badge and at most one action.
#[gpui::test]
fn the_tab_lists_agents_above_one_card_and_hides_the_start_area(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "agents-layout",
        &format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        ),
    );
    let bin = root.parent().unwrap().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("gemini"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(bin.join("gemini"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-tab-agents");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(vec![bin.clone()], cx));
    draw(cx);

    // No agent yet: the area is open with Start and Add.
    let area = node(cx, "agents-add-area").expect("the area's header is drawn");
    assert_eq!(area.raw_value(), Some("open"));
    assert!(node(cx, "agents-start-fake").is_some());
    assert!(node(cx, "agents-add-gemini").is_some());

    // Start: one row with its badge, the area closed, the card below the list.
    click(cx, "agents-start-fake");
    until(cx, 10, "the agent needs input", |cx| {
        state(&bench, cx) == "Needs input"
    });
    let id = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    assert_eq!(
        node(cx, "agents-add-area").unwrap().raw_value(),
        Some("closed")
    );
    assert!(
        node(cx, "agents-start-fake").is_none(),
        "the area is closed"
    );
    let row = node(cx, &format!("agents-row-{id}")).expect("the row is drawn");
    let badge = node(cx, &format!("agents-badge-{id}")).expect("the badge is a button");
    assert_eq!(
        badge.name(),
        Some(format!("Needs input: go to the task field of {id}").as_str())
    );
    assert!(
        node(cx, &format!("agents-row-stop-{id}")).is_none(),
        "the badge is the row's one action"
    );
    let card = node(cx, "agents-card-state").expect("the card's header is drawn");
    assert!(
        row.bounds().y < card.bounds().y,
        "the list is above the card"
    );
    let output = node(cx, "agents-prompt").unwrap();
    assert!(card.bounds().y < output.bounds().y);

    // Idle: Stop is the row's action; the area opens again on a click.
    prompt(cx, "hello");
    until(cx, 10, "the agent is idle", |cx| {
        state(&bench, cx) == "Idle"
    });
    assert!(node(cx, &format!("agents-row-stop-{id}")).is_some());
    assert!(node(cx, &format!("agents-badge-{id}")).is_none());
    click(cx, "agents-add-area");
    assert!(node(cx, "agents-start-fake").is_some(), "the area opened");
    click(cx, "agents-add-area");
    assert!(node(cx, "agents-start-fake").is_none(), "the area closed");

    click(cx, &format!("agents-row-stop-{id}"));
    until(cx, 10, "the agent is done", |cx| {
        state(&bench, cx) == "Done"
    });
    assert!(node(cx, &format!("agents-row-stop-{id}")).is_none());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0357` v4 AK-13 to AK-15 (hand test 220, IMP-0589, IMP-0590): the badge of an agent that
/// waits for a sign-in leads to the sign-in choices, framed under the card's header with the focus;
/// a question leads to the task field; agent JSON is shown in words with Details; a session that
/// starts in "Full Access" is switched to the agent's "Default", and Full Access stays the
/// person's choice.
#[gpui::test]
fn needs_input_leads_to_the_sign_in_and_the_answer(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "agents-needed",
        &format!(
            "[[agent]]\nid = \"codex\"\ncommand = \"/bin/sh\"\nargs = [\"{FULL_ACCESS}\"]\n\n[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-tab-agents");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "agents-start-codex");
    until(cx, 10, "the agent waits for a sign-in", |cx| {
        node(cx, "agents-sign-in-0").is_some()
    });
    let codex = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    click(cx, "agents-add-area");
    click(cx, "agents-start-fake");
    until(cx, 10, "the second agent is selected", |cx| {
        agents(&bench, cx).read_with(cx, |v, _| {
            v.rows().len() == 2 && v.selected() != Some(codex.clone())
        })
    });
    let fake = agents(&bench, cx).read_with(cx, |v, _| v.selected().unwrap());
    until(cx, 10, "the second agent needs input", |cx| {
        agents(&bench, cx).read_with(cx, |v, _| v.rows()[1].1 == "Needs input")
    });
    assert!(
        node(cx, "agents-sign-in-0").is_none(),
        "the sign-in choices are only in the needs-you block of their agent"
    );

    // AK-13: the badge goes to the sign-in, framed above the output, with the focus.
    let badge = node(cx, &format!("agents-badge-{codex}")).expect("the badge is a button");
    assert_eq!(
        badge.name(),
        Some(format!("Needs input: go to the sign-in of {codex}").as_str())
    );
    click(cx, &format!("agents-badge-{codex}"));
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.selected()),
        Some(codex.clone())
    );
    let block = node(cx, "agents-needed").expect("the needs-you block is drawn");
    assert_eq!(block.name(), Some("Sign in to continue"));
    let tab = node(cx, "ai-tab-agents").unwrap();
    let sign_in = node(cx, "agents-sign-in-0").unwrap();
    let (b, s) = (block.bounds(), sign_in.bounds());
    assert!(s.y >= b.y && s.y + s.h <= b.y + b.h + 1., "{b:?} {s:?}");
    assert!(
        b.y > tab.bounds().y && b.y + b.h < 900.,
        "the block is in view: {b:?}"
    );
    let prompt_field = node(cx, "agents-prompt").unwrap();
    assert!(b.y < prompt_field.bounds().y);
    let ax = agents(&bench, cx);
    assert!(cx.update(|window, cx| ax.read(cx).focus_in_needed(window)));
    assert_eq!(
        names_with(cx, "agents-sign-in-").len(),
        2,
        "two choices, drawn once"
    );
    // AK-14: the reason is the error's message, not its JSON.
    let words = names_with(cx, "agents-needed-text");
    assert!(
        words.iter().any(|(_, n)| n.contains("API key is missing"))
            && !words
                .iter()
                .any(|(_, n)| n.contains("{\"") || n.contains("Some(")),
        "{words:?}"
    );

    // AK-15: after the sign-in the session starts in Default, not Full Access.
    click(cx, "agents-sign-in-0");
    until(cx, 10, "the session runs in Default", |cx| {
        node(cx, "agents-mode").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Mode: Default".into())
    });
    let note = agents(&bench, cx)
        .read_with(cx, |v, _| v.note())
        .unwrap_or_default();
    assert!(
        note.contains("started in Default, which asks before changes"),
        "{note}"
    );

    // Up and Down in the list; a question leads to the task field.
    click(cx, &format!("agents-row-{codex}"));
    cx.simulate_keystrokes("down");
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.selected()),
        Some(fake.clone())
    );
    cx.simulate_keystrokes("up");
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.selected()),
        Some(codex.clone())
    );
    cx.simulate_keystrokes("down");
    until(
        cx,
        10,
        "the codex session waits for its first prompt",
        |cx| {
            node(cx, &format!("agents-badge-{codex}"))
                .is_some_and(|n| n.name().unwrap_or("").contains("task field"))
        },
    );
    click(cx, &format!("agents-badge-{codex}"));
    assert!(cx.update(|window, cx| ax.read(cx).focus_in_prompt(window, cx)));
    assert_eq!(
        node(cx, "agents-needed").unwrap().name(),
        Some("The agent waits for your answer")
    );

    // AK-14: an error answer and a model list in words, the raw text behind Details.
    cx.simulate_input("fail");
    cx.simulate_keystrokes("enter");
    until(cx, 10, "the error is shown", |cx| {
        names_with(cx, "agents-needed-text")
            .iter()
            .any(|(_, n)| n.contains("model_not_in_accessible_catalog"))
    });
    prompt(cx, "models");
    until(cx, 10, "the model list arrives", |cx| {
        texts(&bench, cx).contains("availableModels")
    });
    let entries = names_with(cx, "agents-entry-");
    assert!(
        entries
            .iter()
            .any(|(_, n)| n == "models: 7 models: m1, m2, m3, m4, m5 and 2 more"),
        "{entries:?}"
    );
    let drawn: Vec<(String, String)> = names_with(cx, "agents-");
    assert!(
        !drawn.iter().any(|(_, n)| n.contains("{\"")),
        "no raw JSON is drawn: {drawn:?}"
    );
    let details = names_with(cx, "agents-details-");
    let (toggle, _) = details.last().expect("Details is offered").clone();
    click(cx, &toggle);
    let seq = toggle.trim_start_matches("agents-details-");
    let raw = node(cx, &format!("agents-raw-{seq}")).expect("Details shows the raw text");
    assert!(raw.name().unwrap_or("").contains("{\"availableModels\""));
    click(cx, &toggle);
    assert!(node(cx, &format!("agents-raw-{seq}")).is_none());

    // Full Access only by the person's choice, labelled, and kept.
    click(cx, "agents-mode");
    until(cx, 10, "the agent reports Full Access", |cx| {
        node(cx, "agents-mode").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Mode: Full Access (no questions)".into())
    });
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_millis(300));
        draw(cx);
    }
    assert_eq!(
        node(cx, "agents-mode").unwrap().raw_value(),
        Some("Mode: Full Access (no questions)")
    );
    for id in [codex, fake] {
        click(cx, &format!("agents-row-{id}"));
        click(cx, &format!("agents-stop-{id}"));
    }
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
