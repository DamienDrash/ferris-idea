//! Agents in the AI Chat tool window (`SPEC-0357` AK-1 to AK-4, OBS-0121 gaps A7–A11; since
//! `SPEC-0363` r1 started from + and chosen in the session switcher): a fake ACP agent (a shell
//! script, no model, no network, no credentials) started, prompted, approved and refused through
//! cards with their diff, a turn's changes undone, ACP programs found and added — with real
//! clicks, keys and typing.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

pub(crate) fn window(
    root: &Path,
    settings: &Path,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        // Agents start only with "Use AI features" on (SPEC-0368 v2.5 behaviour 1).
        let mut ide = ferris_idea_core::IdeSettings::default();
        ide.ai.enabled = true;
        cx.set_global(CurrentIdeSettings(ide));
    });
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    cx.run_until_parked();
    (bench, cx)
}

pub(crate) fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Waits up to `secs` for `done`, moving the window's clock on between two looks. Moving it runs
/// the timers that fell due and draws the window for each, which takes seconds on a loaded machine;
/// what came meanwhile counts, so the limit is asked only after a look, never right after a wait.
pub(crate) fn until(
    cx: &mut VisualTestContext,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let late = Instant::now() >= end;
        draw(cx);
        if done(cx) {
            return;
        }
        assert!(!late, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(300));
    }
}

/// [`until`] sees what came during its last wait, however long the machine took for it.
#[gpui::test]
fn a_wait_looks_at_what_came_during_it(cx: &mut TestAppContext) {
    let (root, settings) = own_folders("agents-until", "");
    let (_bench, cx) = window(&root, &settings, cx);
    let came = std::rc::Rc::new(std::cell::Cell::new(false));
    let (set, executor) = (came.clone(), cx.executor());
    cx.update(|_, cx| {
        cx.spawn(async move |_| {
            executor.timer(Duration::from_millis(200)).await;
            // A redraw that takes longer than the whole limit, as on a loaded machine.
            std::thread::sleep(Duration::from_millis(1200));
            set.set(true);
        })
        .detach();
    });
    until(cx, 1, "what came during the wait", |_| came.get());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// The node with test id `name` in the semantic tree of the frame just drawn.
pub(crate) fn node(
    cx: &mut VisualTestContext,
    name: &str,
) -> Option<ferris_idea_uidriver::tree::UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter()
            .filter(|n| n.test_id() == Some(name))
            .find(|n| n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.))
            .cloned()
    })
}

pub(crate) fn click(cx: &mut VisualTestContext, name: &str) {
    let n = node(cx, name).unwrap_or_else(|| panic!("{name} is drawn and in view"));
    let r = n.visible_bounds.unwrap();
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    draw(cx);
}

/// Starts configured agent `id` from + (`SPEC-0363` behaviour 3).
fn start(cx: &mut VisualTestContext, id: &str) {
    click(cx, "ai-new");
    click(cx, &format!("ai-new-agent-{id}"));
}

/// Shows session `id` from the switcher (`SPEC-0363` behaviour 13).
fn show(cx: &mut VisualTestContext, id: &str) {
    click(cx, "ai-session-switcher");
    click(cx, &format!("ai-session-{id}"));
}

pub(crate) fn agents(bench: &Bench, cx: &mut VisualTestContext) -> Entity<AgentsView> {
    bench.read_with(cx, |b, cx| {
        b.ai_chat_view()
            .and_then(|v| v.read(cx).agents_view())
            .expect("the Agents tab is made")
    })
}

fn prompt(cx: &mut VisualTestContext, text: &str) {
    click(cx, "ai-question");
    // A failed prompt stands in the field again (`SPEC-0363` behaviour 33): the next one replaces it.
    cx.simulate_keystrokes("cmd-a backspace");
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    draw(cx);
}

/// Ends the shown agent session from ⋯ (`SPEC-0363` behaviour 4; was its card's Stop).
pub(crate) fn close(cx: &mut VisualTestContext) {
    click(cx, "ai-more");
    click(cx, "ai-more-close");
}

fn texts(bench: &Bench, cx: &mut VisualTestContext) -> String {
    agents(bench, cx).read_with(cx, |v, _| v.texts().join("\n"))
}

pub(crate) fn state(bench: &Bench, cx: &mut VisualTestContext) -> String {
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
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(vec![bin.clone()], cx));
    click(cx, "ai-new-find");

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
    let add = node(cx, "ai-find-add-gemini").expect("Add is drawn");
    assert_eq!(add.effects, Some(vec![Effect::Trust]));
    click(cx, "ai-find-add-gemini");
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
    click(cx, "ai-find-close");
    click(cx, "ai-new");
    assert!(
        node(cx, "ai-new-agent-gemini").is_some(),
        "the added agent can be started"
    );
    click(cx, "ai-new-find");
    assert!(node(cx, "ai-find-add-gemini").is_none());
    click(cx, "ai-find-close");

    // AK-1: Start, prompt, answer, Idle.
    start(cx, "fake");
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
        node(cx, "ai-allow-1").is_some()
    });
    let card = node(cx, "ai-dock-calls-it").unwrap();
    assert!(card.name().unwrap().contains("Edit notes.txt"), "{card:?}");
    let allow = node(cx, "ai-allow-1").expect("Allow once is drawn");
    assert_eq!(
        allow.effects,
        Some(vec![Effect::Trust]),
        "approving is reserved for the person"
    );
    let reject = node(cx, "ai-dont-allow-1").expect("Reject is drawn");
    assert_eq!(reject.effects, Some(vec![Effect::None]));
    until(cx, 5, "the header counts the session", |cx| {
        node(cx, "ai-needs-count").and_then(|n| n.name().map(str::to_owned))
            == Some("1 session needs you".into())
    });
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
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "the repeated request is shown", |cx| {
        node(cx, "ai-allow-2").is_some()
    });
    let marked = agents(&bench, cx).read_with(cx, |v, _| v.texts().join("\n"));
    assert!(
        marked.contains("you refused a similar request in this turn (request 1)"),
        "{marked}"
    );
    click(cx, "ai-dont-allow-2");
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
        node(cx, "ai-allow-3").is_some()
    });
    cx.executor().advance_clock(Duration::from_millis(800));
    click(cx, "ai-allow-3");
    until(cx, 10, "the approved turn ends", |cx| {
        texts(&bench, cx).contains("message: approved")
    });

    // AK-3: the turn's changes and Undo.
    std::fs::remove_file(root.join("notes.txt")).unwrap();
    prompt(cx, "write-files");
    // The turn card of SPEC-0363 behaviour 46 (was `agents-changes` / `agents-undo`).
    until(cx, 10, "the turn card", |cx| {
        node(cx, "ai-turn-4").is_some()
    });
    let card = node(cx, "ai-turn-4").unwrap();
    let heading = card.name().unwrap_or_default();
    assert!(
        heading.starts_with("Turn 4 done") && heading.ends_with("2 files changed"),
        "{heading}"
    );
    assert!(root.join("Built.class").exists());
    click(cx, "ai-turn-4-undo");
    assert!(!root.join("Built.class").exists());
    assert!(!root.join("notes.txt").exists());
    let note = agents(&bench, cx).read_with(cx, |v, _| v.note()).unwrap();
    assert_eq!(note, "Turn 4 undone: 2 file(s) put back");

    // Stop ends it Done.
    close(cx);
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
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-v3");
    until(cx, 10, "the agent waits for a sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    let sign_in = node(cx, "ai-sign-in-0").unwrap();
    assert!(
        sign_in
            .effects
            .as_deref()
            .unwrap_or(&[])
            .contains(&Effect::Trust)
    );
    cx.executor().advance_clock(Duration::from_millis(800));
    click(cx, "ai-sign-in-0");
    until(cx, 10, "the session opens with its modes", |cx| {
        node(cx, "agents-mode").is_some()
    });
    assert_eq!(
        node(cx, "agents-mode").unwrap().raw_value(),
        Some("Asks before changes (Ask)")
    );
    // A list, never a cycling button (SPEC-0363 behaviour 36).
    click(cx, "agents-mode");
    click(cx, "agents-mode-1");
    until(cx, 10, "the agent reports the chosen mode", |cx| {
        node(cx, "agents-mode").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Code".into())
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
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    until(cx, 5, "the session takes its title", |cx| {
        chat.read_with(cx, |v, _| {
            v.sessions()
                .iter()
                .find(|s| s.id == row)
                .and_then(|s| s.title.clone())
                .is_some_and(|t| t.contains("Summarise"))
        })
    });

    // SPEC-0368 v2.8 behaviour 30 (AK-22): the model the agent reports as used replaces the
    // offer's name in the header, in the warning style with its reason, without control codes;
    // another session's report is not taken.
    assert_eq!(
        node(cx, "agents-model").unwrap().raw_value(),
        Some("Model: Small")
    );
    prompt(cx, "which-model");
    until(cx, 10, "the header shows the model used", |cx| {
        node(cx, "agents-model").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Model: large-2 · chosen: large".into())
    });
    assert_eq!(
        node(cx, "agents-model").unwrap().node.description(),
        Some(ferris_idea_workbench::agents_view::MODEL_NOT_CHOSEN)
    );

    // SPEC-0368 v2.12 behaviour 29 (AK-38): this agent runs on no plan and reported nothing, so
    // nothing is said; what it reports is drawn above the status line, another session's is not.
    assert!(node(cx, "ai-usage").is_none());
    prompt(cx, "my-usage");
    until(cx, 10, "the turn's use is drawn", |cx| {
        node(cx, "ai-usage").is_some()
    });
    let said: Vec<String> = names_with(cx, "ai-usage-")
        .into_iter()
        .map(|n| n.1)
        .collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(
        said[0].ends_with("large-2 · 12,345 tokens in · 512 out · about $0.0123 at API prices"),
        "{said:?}"
    );
    assert_eq!(said[1], "An estimate. Your plan is not billed per token.");
    // The day and time are this machine's.
    assert!(
        said[2].starts_with("Weekly limit: close to the limit · 73 % used · resets "),
        "{said:?}"
    );
    let bounds =
        |cx: &mut VisualTestContext, id: &str| node(cx, id).unwrap().visible_bounds.unwrap();
    assert!(!overlap(
        bounds(cx, "ai-usage"),
        bounds(cx, "ai-status-line")
    ));
}

/// `SPEC-0357` v4 behaviour 30: a mode the person chooses is never changed back, also when it is
/// chosen in the moment between the session's opening and the view's look at its start mode. The
/// clock stands still in between, so the view cannot look before the choice.
#[gpui::test]
fn a_mode_chosen_at_once_is_not_changed_back(cx: &mut TestAppContext) {
    let v3 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/fake-acp-agent-v3.sh"
    );
    let (root, settings) = own_folders(
        "agents-mode-at-once",
        &format!("[[agent]]\nid = \"v3\"\ncommand = \"/bin/sh\"\nargs = [\"{v3}\"]\n"),
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-v3");
    until(cx, 10, "the agent waits for a sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    cx.executor().advance_clock(Duration::from_millis(800));
    click(cx, "ai-sign-in-0");
    let host = ferris_idea_core::agent_host::shared(&root);
    let id = host.list()[0].id.clone();
    // The host itself is waited for: no look of the view comes in between.
    let ten = Duration::from_secs(10);
    assert!(
        host.wait(&id, ten, |s| s.session_ready)
            .unwrap()
            .session_ready
    );
    click(cx, "agents-mode");
    click(cx, "agents-mode-1");
    let code =
        |s: &ferris_idea_core::agent_host::AgentSnapshot| s.current_mode.as_deref() == Some("code");
    assert!(code(&host.wait(&id, ten, code).unwrap()));
    // Now the view looks. A switch back would be asked for in this look; the agent answers in
    // order, so the model's answer comes after the one to any such switch.
    cx.executor().advance_clock(Duration::from_millis(300));
    draw(cx);
    host.set_model(&id, "large").unwrap();
    let large = |s: &ferris_idea_core::agent_host::AgentSnapshot| {
        s.current_model.as_deref() == Some("large")
    };
    let s = host.wait(&id, ten, large).unwrap();
    assert!(large(&s));
    assert_eq!(s.current_mode.as_deref(), Some("code"), "the choice stands");
    close(cx);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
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
pub(crate) fn own_folders(name: &str, agents: &str) -> (PathBuf, PathBuf) {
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

/// `SPEC-0363` AK-1 in part (r1; was `SPEC-0357` v4 AK-12): + lists the chat, the configured
/// agent and Find agents; starting an agent shows its session in the window below the header,
/// named in the switcher by its status sentence; the status line says the same with its age; the
/// switcher lists the chat and the agent; Stop leaves it Stopped.
#[gpui::test]
fn the_plus_menu_starts_agents_and_the_switcher_shows_them(cx: &mut TestAppContext) {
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
    assert!(node(cx, "ai-tab-agents").is_none(), "no tabs");
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(vec![bin.clone()], cx));
    click(cx, "ai-new");
    click(cx, "ai-new");
    assert!(node(cx, "ai-new-chat").is_some());
    assert!(node(cx, "ai-new-agent-fake").is_some());
    let find = node(cx, "ai-new-find").expect("Find agents is offered");
    assert_eq!(find.name(), Some("Find Agents on This Computer… (1)"));

    click(cx, "ai-new-agent-fake");
    until(cx, 10, "the agent waits for its first prompt", |cx| {
        state(&bench, cx) == "Needs input"
    });
    let id = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(chat.read_with(cx, |v, _| v.shown_session().to_owned()), id);
    until(cx, 5, "the switcher names the session", |cx| {
        node(cx, "ai-session-switcher").and_then(|n| n.name().map(str::to_owned))
            == Some("Fake agent is ready for your first message".into())
    });
    assert!(
        node(cx, "ai-needs-count").is_none(),
        "a fresh session needs nobody"
    );
    let switcher = node(cx, "ai-session-switcher").unwrap();
    let line = node(cx, "ai-status-line").expect("the status line is drawn");
    assert!(switcher.bounds().y < line.bounds().y);
    assert!(
        line.name()
            .unwrap_or("")
            .starts_with("Fake agent is ready for your first message · "),
        "{line:?}"
    );
    assert!(line.bounds().y < node(cx, "ai-question").unwrap().bounds().y);

    prompt(cx, "hello");
    until(cx, 10, "the agent is idle", |cx| {
        state(&bench, cx) == "Idle"
    });
    click(cx, "ai-session-switcher");
    let chat_id = chat.read_with(cx, |v, _| {
        v.sessions()
            .iter()
            .find(|s| s.id.starts_with("chat-"))
            .unwrap()
            .id
            .clone()
    });
    assert!(node(cx, &format!("ai-session-{chat_id}")).is_some());
    let row = node(cx, &format!("ai-session-{id}")).expect("the agent's row");
    assert_eq!(
        row.name(),
        Some("Fake agent is ready for your next message")
    );
    cx.simulate_keystrokes("escape");
    assert!(node(cx, "ai-popup").is_none(), "Escape closes the switcher");

    close(cx);
    until(cx, 10, "the agent is stopped", |cx| {
        node(cx, "ai-session-switcher").and_then(|n| n.name().map(str::to_owned))
            == Some("You stopped Fake agent".into())
    });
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
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-codex");
    until(cx, 10, "the agent waits for a sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    let codex = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    start(cx, "fake");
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
        node(cx, "ai-sign-in-0").is_none(),
        "the sign-in choices are only in the needs-you block of their agent"
    );

    // AK-13 (now SPEC-0363 behaviour 13): its switcher row in Needs you goes to the sign-in,
    // framed above the output, with the focus.
    click(cx, "ai-session-switcher");
    let row = node(cx, &format!("ai-session-{codex}")).expect("the row is drawn");
    assert_eq!(row.name(), Some("codex needs you to sign in"));
    let group = node(cx, "ai-switcher-group-0").expect("the groups are drawn");
    assert_eq!(group.name(), Some("Needs you"));
    click(cx, &format!("ai-session-{codex}"));
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.selected()),
        Some(codex.clone())
    );
    let block = node(cx, "ai-dock").expect("the dock is drawn");
    assert_eq!(block.name(), Some("codex needs you to sign in"));
    let tab = node(cx, "ai-session-switcher").unwrap();
    let sign_in = node(cx, "ai-sign-in-0").unwrap();
    let (b, s) = (block.bounds(), sign_in.bounds());
    assert!(s.y >= b.y && s.y + s.h <= b.y + b.h + 1., "{b:?} {s:?}");
    assert!(
        b.y > tab.bounds().y && b.y + b.h < 900.,
        "the block is in view: {b:?}"
    );
    let prompt_field = node(cx, "ai-question").unwrap();
    assert!(b.y < prompt_field.bounds().y);
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert!(cx.update(|window, cx| chat.read(cx).focus_in_dock(window, cx)));
    assert_eq!(
        names_with(cx, "ai-sign-in-")
            .iter()
            .filter(|(i, _)| i["ai-sign-in-".len()..].parse::<usize>().is_ok())
            .count(),
        2,
        "two choices, drawn once"
    );
    // AK-14: the reason stands behind Details (SPEC-0363 behaviour 31), its JSON laid out.
    click(cx, "ai-dock-details");
    let words = names_with(cx, "ai-sign-in-reason");
    assert!(
        words.iter().any(|(_, n)| n.contains("API key is missing"))
            && !words.iter().any(|(_, n)| n.contains("{\"")),
        "{words:?}"
    );

    // AK-15: after the sign-in the session starts in Default, not Full Access.
    cx.executor().advance_clock(Duration::from_millis(800));
    click(cx, "ai-sign-in-0");
    until(cx, 10, "the session runs in Default", |cx| {
        node(cx, "agents-mode").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Asks before changes (Default)".into())
    });
    let note = agents(&bench, cx)
        .read_with(cx, |v, _| v.note())
        .unwrap_or_default();
    assert!(
        note.contains("started in Default, which asks before changes"),
        "{note}"
    );

    // Typing in the switcher filters, Enter shows the session (SPEC-0363 behaviour 13); a
    // question leads to the task field.
    click(cx, "ai-session-switcher");
    cx.simulate_keystrokes("f a k e");
    assert!(
        node(cx, &format!("ai-session-{codex}")).is_none(),
        "filtered out"
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.selected()),
        Some(fake.clone())
    );
    click(cx, "ai-session-switcher");
    cx.simulate_keystrokes("c o d e x");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        agents(&bench, cx).read_with(cx, |v, _| v.selected()),
        Some(codex.clone())
    );
    until(
        cx,
        10,
        "the codex session waits for its first prompt",
        |cx| {
            node(cx, "ai-status-line")
                .is_some_and(|n| n.name().is_some_and(|n| n.contains("ready for your first")))
        },
    );
    click(cx, "ai-question");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert!(cx.update(|window, cx| chat.read(cx).focus(cx).is_focused(window)));

    // AK-14: an error answer and a model list in words, the raw text behind Details.
    cx.simulate_input("fail");
    cx.simulate_keystrokes("enter");
    until(cx, 60, "the error is shown", |cx| {
        names_with(cx, "ai-dock-heading")
            .iter()
            .any(|(_, n)| n.contains("can't use this model"))
    });
    // The raw text stands behind Details (`SPEC-0363` behaviour 33).
    click(cx, "ai-dock-details");
    assert!(
        names_with(cx, "ai-dock-error-raw")
            .iter()
            .any(|(_, n)| n.contains("model_not_in_accessible_catalog"))
    );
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
    let (toggle, _) = details.last().expect("Show full text is offered").clone();
    click(cx, &toggle);
    let seq = toggle.trim_start_matches("agents-details-");
    let full = node(cx, &format!("agents-entry-{seq}")).expect("the full text is drawn");
    assert!(
        full.name().unwrap_or("").contains("\"availableModels\": ["),
        "the full text replaces the summary: {full:?}"
    );
    assert_eq!(full.raw_value(), Some("full text"));
    click(cx, &toggle);
    let back = node(cx, &format!("agents-entry-{seq}")).unwrap();
    assert_eq!(back.raw_value(), Some("summary"));

    // Full Access only by the person's choice after the confirmation, labelled, and kept.
    click(cx, "agents-mode");
    click(cx, "agents-mode-2");
    click(cx, "agents-mode-switch");
    until(cx, 10, "the agent reports Full Access", |cx| {
        node(cx, "agents-mode").and_then(|n| n.raw_value().map(str::to_owned))
            == Some("Edits and commands without asking (Full Access) — no questions".into())
    });
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_millis(300));
        draw(cx);
    }
    assert_eq!(
        node(cx, "agents-mode").unwrap().raw_value(),
        Some("Edits and commands without asking (Full Access) — no questions")
    );
    for id in [codex, fake] {
        show(cx, &id);
        close(cx);
    }
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

const CODEX_PLAN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-codex-plan.sh"
);

/// Whether `a` and `b` overlap by more than a pixel.
fn overlap(a: ferris_idea_uidriver::tree::Rect, b: ferris_idea_uidriver::tree::Rect) -> bool {
    a.x < b.x + b.w - 1. && b.x < a.x + a.w - 1. && a.y < b.y + b.h - 1. && b.y < a.y + a.h - 1.
}

/// `SPEC-0357` v4.1 AK-16 to AK-18 and AK-20 (hand test 220 repeated with 1.5.1): stderr with
/// colour codes and JSON is shown in words; an agent without a model list says that it chooses
/// its model and why; a model the plan does not include is named with what to do; Show full text
/// replaces the summary in view and Show less brings it back; a long error wraps in its block and
/// nothing overlaps the options row.
#[gpui::test]
fn agent_text_is_clean_the_model_choice_explained_and_nothing_overlaps(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "agents-ht220-fix",
        &format!(
            "[[agent]]\nid = \"codex\"\nname = \"Codex stand-in\"\ncommand = \"/bin/sh\"\nargs = [\"{CODEX_PLAN}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-codex");
    until(cx, 10, "the session is open", |cx| {
        node(cx, "agents-mode").is_some() && state(&bench, cx) == "Needs input"
    });
    let id = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());

    // AK-16, since SPEC-0363 behaviour 45: the stderr line never appears in the transcript.
    until(cx, 10, "the stderr line arrives", |cx| {
        texts(&bench, cx).contains("stderr: ")
    });
    let entries = names_with(cx, "agents-entry-");
    assert!(
        !entries.iter().any(|(_, n)| n.contains("no model list")),
        "{entries:?}"
    );
    let drawn = names_with(cx, "agents-");
    assert!(
        !drawn
            .iter()
            .any(|(_, n)| n.contains('\u{1b}') || n.contains("[0m") || n.contains("{\"")),
        "{drawn:?}"
    );

    // AK-18: no list of models: the row says who chooses, and why on request.
    assert!(node(cx, "agents-model").is_none());
    let chosen = node(cx, "agents-model-chosen").expect("the model line is drawn");
    assert_eq!(chosen.name(), Some("Model: set by Codex stand-in ⓘ"));
    assert!(node(cx, "agents-model-help").is_none());
    click(cx, "agents-model-chosen");
    let help = node(cx, "agents-model-help").expect("the explanation is drawn");
    let h = help.name().unwrap_or("");
    assert!(
        h.contains("its own settings") && h.contains("~/.codex/config.toml"),
        "{h}"
    );
    click(cx, "agents-model-chosen");
    assert!(node(cx, "agents-model-help").is_none());

    // AK-17: Show full text puts all forty lines in the summary's place, in view.
    prompt(cx, "long");
    until(cx, 10, "the long answer arrives", |cx| {
        texts(&bench, cx).contains("line 40 of the answer")
    });
    let (entry, summary) = names_with(cx, "agents-entry-")
        .into_iter()
        .find(|(_, n)| n.starts_with("line 1 of the answer"))
        .expect("the answer is drawn");
    assert!(
        summary.ends_with(" …") && !summary.contains("line 40"),
        "{summary}"
    );
    let seq = entry.trim_start_matches("agents-entry-").to_owned();
    let toggle = format!("agents-details-{seq}");
    assert_eq!(
        node(cx, &toggle).unwrap().name(),
        Some("Show full text (28 more lines)")
    );
    click(cx, &toggle);
    let full = node(cx, &entry).expect("the full text is drawn in view");
    let f = full.name().unwrap_or("");
    assert!(
        f.contains("line 40 of the answer") && !f.contains(" …"),
        "{f}"
    );
    assert_eq!(full.raw_value(), Some("full text"));
    let transcript = node(cx, "ai-transcript").expect("the transcript is drawn");
    let (o, v) = (transcript.bounds(), full.visible_bounds.unwrap());
    assert!(
        v.y >= o.y - 1. && v.h > 40.,
        "the full text starts in view: {o:?} {v:?}"
    );
    assert_eq!(node(cx, &toggle).unwrap().name(), Some("Show less"));
    click(cx, &toggle);
    let back = node(cx, &entry).expect("the summary is drawn again");
    assert_eq!(back.name(), Some(summary.as_str()));
    assert_eq!(back.raw_value(), Some("summary"));

    // AK-18: the plan does not include the model: named, with what to do.
    prompt(cx, "fail");
    until(cx, 10, "the plan problem is shown", |cx| {
        node(cx, "agents-model-problem").is_some()
    });
    let problem = node(cx, "agents-model-problem").unwrap();
    let p = problem.name().unwrap_or("");
    assert!(
        p.contains("gpt-6.2-sol")
            && p.contains("your plan")
            && p.contains("Model: set by")
            && p.contains("start the agent again"),
        "{p}"
    );

    // AK-20: a long error that ends "line 30 column 25" wraps in the block; nothing overlaps.
    prompt(cx, "badjson");
    until(cx, 10, "the long error is shown", |cx| {
        node(cx, "ai-dock-error-text").is_some()
    });
    // Its raw text behind Details (`SPEC-0363` behaviour 33).
    click(cx, "ai-dock-details");
    assert!(
        names_with(cx, "ai-dock-error-raw")
            .iter()
            .any(|(_, n)| n.contains("line 30 column 25"))
    );
    let block = node(cx, "ai-dock").expect("the dock").bounds();
    // The block scrolls inside: what is drawn of the error stays within it.
    let words = node(cx, "ai-dock-error-raw")
        .unwrap()
        .visible_bounds
        .unwrap();
    let options = node(cx, "agents-options").unwrap().bounds();
    let mode = node(cx, "agents-mode").unwrap().bounds();
    let status = node(cx, "ai-status-line").unwrap().bounds();
    assert!(
        words.h > 20.,
        "the error wraps onto several lines: {words:?}"
    );
    assert!(
        // (within the block's 2-pixel frame)
        words.y >= block.y && words.y + words.h <= block.y + block.h + 3.,
        "{words:?} {block:?}"
    );
    assert!(
        block.y >= options.y + options.h - 1.,
        "{block:?} {options:?}"
    );
    assert!(
        block.y + block.h <= status.y + 1.,
        "the dock above the status line"
    );
    assert!(
        mode.y >= options.y && mode.y + mode.h <= options.y + options.h + 1.,
        "{mode:?} {options:?}"
    );
    let tab = node(cx, "agents-note").map(|n| n.bounds());
    for (name, r) in names_with_bounds(cx, "agents-") {
        if name.starts_with("agents-entry-") || name.starts_with("agents-details-") {
            assert!(
                !overlap(r, options),
                "{name} {r:?} overlaps the options {options:?}"
            );
            assert!(
                !overlap(r, block),
                "{name} {r:?} overlaps the block {block:?}"
            );
        }
        if let Some(t) = tab
            && name != "agents-note"
        {
            assert!(!overlap(r, t), "{name} {r:?} overlaps the note {t:?}");
        }
    }
    let prompt_line = node(cx, "ai-status-line")
        .and_then(|n| n.name().map(str::to_owned))
        .unwrap_or_default();
    assert!(
        !prompt_line.contains('\n') && prompt_line.chars().count() < 260,
        "{prompt_line}"
    );

    let _ = id;
    close(cx);
    until(cx, 10, "the agent is done", |cx| {
        state(&bench, cx) == "Done"
    });
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// The visible bounds of every node drawn with a test id starting with `prefix`.
fn names_with_bounds(
    cx: &mut VisualTestContext,
    prefix: &str,
) -> Vec<(String, ferris_idea_uidriver::tree::Rect)> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .map(|t| {
                t.iter()
                    .filter(|n| n.test_id().is_some_and(|i| i.starts_with(prefix)))
                    .filter_map(|n| {
                        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
                        Some((n.test_id().unwrap_or("").to_owned(), r))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// `SPEC-0363` AK-1 and behaviour 13 (r1): the switcher groups the sessions — Needs you,
/// Running, Chats and idle, Earlier — names each row by its status sentence, holds the rows in
/// place while it is open, takes their new places when opened again, filters by typing and shows
/// the session on Enter.
#[gpui::test]
fn switcher_groups_rows_and_holds_them_under_focus(cx: &mut TestAppContext) {
    let agent = |id: &str, name: &str| {
        format!(
            "[[agent]]\nid = \"{id}\"\nname = \"{name}\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        )
    };
    let (root, settings) = own_folders(
        "ai-switcher",
        &format!(
            "max_agents = 4\n{}{}{}",
            agent("alpha", "Alpha"),
            agent("beta", "Beta"),
            agent("gamma", "Gamma")
        ),
    );
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/claude-code-sessions.json"),
        r#"[{"session":"5e5e-earlier","title":"Rename the parser","mode":"plan","model":"sonnet"}]"#,
    )
    .unwrap();
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    agents(&bench, cx).update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    cx.simulate_keystrokes("escape");
    let mut ids = Vec::new();
    for id in ["alpha", "beta", "gamma"] {
        start(cx, id);
        until(cx, 10, "the agent waits for its first prompt", |cx| {
            agents(&bench, cx).read_with(cx, |v, _| {
                v.rows().len() == ids.len() + 1 && v.rows().iter().all(|r| r.1 == "Needs input")
            })
        });
        let new = agents(&bench, cx).read_with(cx, |v, _| v.selected().unwrap());
        ids.push(new);
    }
    let (alpha, beta, gamma) = (ids[0].clone(), ids[1].clone(), ids[2].clone());
    show(cx, &alpha);
    prompt(cx, "needs-approval");
    until(cx, 10, "Alpha asks for approval", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    show(cx, &beta);
    prompt(cx, "garbage");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let group_of = |cx: &mut VisualTestContext, id: &str| {
        chat.read_with(cx, |v, _| {
            v.sessions()
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.group().title())
        })
    };
    until(cx, 10, "Beta runs", |cx| {
        group_of(cx, &beta) == Some("Running")
    });
    assert_eq!(group_of(cx, &alpha), Some("Needs you"));
    assert_eq!(group_of(cx, &gamma), Some("Chats and idle"));

    // The groups in their order, each row named by its sentence.
    click(cx, "ai-session-switcher");
    let groups: Vec<String> = (0..4)
        .filter_map(|i| node(cx, &format!("ai-switcher-group-{i}")))
        .filter_map(|n| n.name().map(str::to_owned))
        .collect();
    assert_eq!(
        groups,
        [
            "Needs you",
            "Running",
            "Chats and idle",
            "Earlier Claude Code sessions"
        ]
    );
    let row = |cx: &mut VisualTestContext, id: &str| {
        node(cx, &format!("ai-session-{id}")).unwrap_or_else(|| panic!("row {id}"))
    };
    assert!(
        row(cx, &alpha)
            .name()
            .unwrap_or("")
            .starts_with("Alpha is waiting for your approval"),
        "{:?}",
        row(cx, &alpha)
    );
    assert_eq!(
        row(cx, &gamma).name(),
        Some("Gamma is ready for your first message")
    );
    assert_eq!(
        row(cx, "earlier-5e5e-earlier").name(),
        Some("Claude Code finished this session in an earlier run")
    );
    let order = |cx: &mut VisualTestContext| {
        let mut ys: Vec<(f32, String)> = [&alpha, &beta, &gamma]
            .iter()
            .map(|id| (row(cx, id).bounds().y, (*id).clone()))
            .collect();
        ys.sort_by(|a, b| a.0.total_cmp(&b.0));
        ys.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    assert_eq!(order(cx), [alpha.clone(), beta.clone(), gamma.clone()]);

    // Gamma starts working while the switcher is open: its row stays where it was.
    ferris_idea_core::agent_host::shared(&root)
        .prompt(&gamma, "garbage")
        .expect("the prompt is sent");
    until(cx, 10, "Gamma runs", |cx| {
        group_of(cx, &gamma) == Some("Running")
    });
    assert_eq!(order(cx), [alpha.clone(), beta.clone(), gamma.clone()]);
    cx.simulate_keystrokes("escape");
    assert!(node(cx, "ai-popup").is_none());
    click(cx, "ai-session-switcher");
    let groups: Vec<String> = (0..4)
        .filter_map(|i| node(cx, &format!("ai-switcher-group-{i}")))
        .filter_map(|n| n.name().map(str::to_owned))
        .collect();
    assert_eq!(
        groups,
        [
            "Needs you",
            "Running",
            "Chats and idle",
            "Earlier Claude Code sessions"
        ]
    );
    assert!(
        row(cx, &gamma).bounds().y < node(cx, "ai-switcher-group-2").unwrap().bounds().y,
        "opened again, Gamma is among the running sessions"
    );

    // Typing filters; Enter shows the one left.
    cx.simulate_keystrokes("a l p h a");
    assert!(node(cx, &format!("ai-session-{beta}")).is_none());
    cx.simulate_keystrokes("enter");
    assert_eq!(
        chat.read_with(cx, |v, _| v.shown_session().to_owned()),
        alpha
    );
    assert!(node(cx, "ai-popup").is_none());
    for id in [&alpha, &beta, &gamma] {
        show(cx, id);
        close(cx);
    }
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// SPEC-0368 v2.5 behaviour 1, SPEC-0363 v1.6 behaviour 3, SPEC-0357 v5.4 behaviour 2a: with "Use
/// AI features" off a configured agent stays in the + menu with "AI features are off"; a click
/// opens Settings with the switch selected and starts nothing.
#[gpui::test]
fn with_ai_features_off_nothing_starts(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "agents-off",
        &format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default())));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    let row = node(cx, "ai-new-agent-fake").expect("the configured agent stays listed");
    assert_eq!(row.name(), Some("Fake agent"));
    assert_eq!(row.raw_value(), Some("AI features are off"));
    click(cx, "ai-new-agent-fake");
    draw(cx);
    assert_eq!(
        bench.read_with(cx, |b, cx| b
            .settings_dialog()
            .map(|v| v.read(cx).selected())),
        Some(0),
        "Settings opens with Use AI features selected"
    );
    let started = Instant::now() + Duration::from_millis(600);
    while Instant::now() < started {
        draw(cx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        agents(&bench, cx).read_with(cx, |v, _| v.rows().is_empty()),
        "no agent started"
    );
    assert!(
        ferris_idea_core::agent_host::shared(&root)
            .list()
            .is_empty(),
        "nothing reached the agent host"
    );
}

/// SPEC-0357 v5.4 behaviour 2a, SPEC-0138 v9 behaviour 1: switching Use AI features off tells the
/// running agent session in its transcript and stops it; the host then refuses a start with
/// `ai_off`; switched on again, the agent starts.
#[gpui::test]
fn switching_ai_features_off_stops_running_agents(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "agents-switched-off",
        &format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    start(cx, "fake");
    until(cx, 10, "the agent waits for its first prompt", |cx| {
        state(&bench, cx) == "Needs input"
    });
    let host = ferris_idea_core::agent_host::shared(&root);
    assert_eq!(host.running(), 1);

    let on = cx.update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx));
    let mut off = on.clone();
    off.ai.enabled = false;
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(off)));
    until(cx, 10, "the agent is stopped", |_| host.running() == 0);
    until(cx, 5, "the transcript says why", |cx| {
        texts(&bench, cx).contains(ferris_idea_core::agent_host::AI_OFF_STOPPED)
    });
    assert!(host.ai_off());

    // Nothing starts while it is off, whoever asks.
    let loaded =
        ferris_idea_core::agent_host::load_host_config(&settings.join("agent-host.toml"), &root);
    let def = loaded
        .config
        .get("fake")
        .cloned()
        .expect("the agent is configured");
    let plan = ferris_idea_core::agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    let err = host.start(&def, plan, 2).unwrap_err();
    assert!(err.starts_with("ai_off: "), "{err}");

    // On again: agents start.
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(on)));
    draw(cx);
    assert!(!host.ai_off());
    start(cx, "fake");
    until(cx, 10, "a new agent starts", |_| host.running() == 1);
    close(cx);
}

/// Scrolls the settings page down by `by` pixels over the row `over`.
pub(crate) fn scroll_settings(cx: &mut VisualTestContext, over: &str, by: f32) {
    let r = node(cx, over)
        .unwrap_or_else(|| panic!("{over} is drawn"))
        .visible_bounds
        .unwrap();
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(r.x + 10.), px(r.y + r.h / 2.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-by))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    draw(cx);
}

/// Rolls the AI page to its end and back until `row` is seen whole: how long the page is depends on
/// how its texts wrap.
pub(crate) fn roll_to_agent(cx: &mut VisualTestContext, row: &str) {
    scroll_settings(cx, "settings-ai-0", 3000.);
    let whole = |cx: &mut VisualTestContext| {
        node(cx, row).is_some_and(|n| n.visible_bounds.is_some_and(|v| v.h >= n.bounds().h))
    };
    for _ in 0..50 {
        if whole(cx) {
            return;
        }
        scroll_settings(cx, "settings-page-area", -40.);
    }
    panic!("{row} is on the page, seen whole");
}

/// SPEC-0138 v9 behaviour 1, Agents: the AI settings list each configured agent with its state,
/// then Find Agents on This Computer…, which opens the AI Chat window's Find dialog, and Edit
/// Agent Configuration, which opens `agent-host.toml`.
#[gpui::test]
fn settings_agents_section_lists_and_opens(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "settings-agents",
        &format!(
            "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    let open = |bench: &Bench, cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.open_settings(ferris_idea_workbench::settings_model::Page::Ai, window, cx)
        });
        crate::ai_assistant_handtests::ai_page_settled(bench, cx);
        roll_to_agent(cx, "settings-ai-agents-agent-fake");
    };
    open(&bench, cx);
    let agent = node(cx, "settings-ai-agents-agent-fake").expect("the agent is listed");
    assert_eq!(agent.name(), Some("Fake agent"));
    // Its record and limits in words (`SPEC-0348` v9.3 behaviour 59).
    assert_eq!(agent.raw_value(), Some("ACP agent"));
    assert!(node(cx, "settings-ai-agents-problem").is_none());

    click(cx, "settings-ai-agents-edit-config");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));
    assert_eq!(
        bench.read_with(cx, |b, _| b.active_file()),
        Some(settings.join("agent-host.toml"))
    );

    open(&bench, cx);
    click(cx, "settings-ai-agents-find");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));
    until(cx, 5, "the Find dialog is open", |cx| {
        node(cx, "ai-find-agents").is_some()
    });
}

const HEADLESS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/fake-headless-cli.sh"
);

/// `SPEC-0348` v9.3 AK-27 (behaviour 59): Settings › AI › Agents names a headless CLI by its
/// record and network; its + row opens Run once, whose Run is reserved for the person and starts
/// nothing with an empty prompt; with a prompt typed, Run starts it with that prompt and shows its
/// session.
#[gpui::test]
fn a_headless_cli_runs_once_from_plus_with_its_prompt(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "headless-plus",
        &format!(
            "[[agent]]\nid = \"cli\"\nname = \"Quick CLI\"\ncommand = \"/bin/sh\"\nargs = [\"{HEADLESS}\"]\n[agent.adapter.headless]\nhosts = [\"api.example.com\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(ferris_idea_workbench::settings_model::Page::Ai, window, cx)
    });
    crate::ai_assistant_handtests::ai_page_settled(&bench, cx);
    roll_to_agent(cx, "settings-ai-agents-agent-cli");
    let row = node(cx, "settings-ai-agents-agent-cli").expect("the agent is listed");
    assert_eq!(
        row.raw_value(),
        Some("Headless CLI, runs one prompt · HTTPS to api.example.com")
    );
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));

    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    let row = node(cx, "ai-new-agent-cli").expect("the headless CLI is listed");
    assert_eq!(row.raw_value(), Some("Runs one prompt"));
    click(cx, "ai-new-agent-cli");
    let dialog = node(cx, "ai-headless").expect("Run once is open");
    assert_eq!(dialog.name(), Some("Run Quick CLI once"));
    let run = node(cx, "ai-headless-run").expect("Run is drawn");
    // It cannot ask before it acts: an agent operating the window cannot press Run.
    let answer = {
        use ferris_idea_uidriver::security::{Actor, Grants, authorize};
        let driver = Actor::External {
            client: "test".into(),
            session: "s".into(),
        };
        let press: ferris_idea_uidriver::action::Action =
            serde_json::from_value(serde_json::json!({"action": "click"})).unwrap();
        authorize(
            &driver,
            &press,
            Some(&run),
            &[],
            &Grants::of(&["ui", "run"]),
        )
        .map_err(|e| e.code)
    };
    assert_eq!(
        answer,
        Err(ferris_idea_uidriver::error::ErrorCode::Reserved),
        "{run:?}"
    );
    click(cx, "ai-headless-run");
    assert!(
        agents(&bench, cx).read_with(cx, |v, _| v.rows().is_empty()),
        "an empty prompt starts nothing"
    );

    // The field has the focus: typing goes there, and Enter sends nothing.
    cx.simulate_input("hello there");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert!(node(cx, "ai-headless").is_some(), "Enter does not run it");
    assert!(agents(&bench, cx).read_with(cx, |v, _| v.rows().is_empty()));
    click(cx, "ai-headless-run");
    let (rows, note) = agents(&bench, cx).read_with(cx, |v, _| (v.rows().len(), v.note()));
    assert_eq!(rows, 1, "Run started it: {note:?}");
    until(cx, 10, "the headless CLI ran its prompt", |cx| {
        state(&bench, cx) == "Done"
    });
    assert!(node(cx, "ai-headless").is_none(), "the dialog closed");
    assert!(
        texts(&bench, cx).contains("prompt: hello there"),
        "{}",
        texts(&bench, cx)
    );
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let id = agents(&bench, cx).read_with(cx, |v, _| v.rows()[0].0.clone());
    assert_eq!(chat.read_with(cx, |v, _| v.shown_session().to_owned()), id);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0363` AK-54: Run once by keys alone: Tab goes from the prompt to Cancel and Run and round;
/// a held Return and one a program sent run nothing, nor does Run without a prompt.
/// `a_headless_cli_runs_once_from_plus_with_its_prompt` does the same by mouse.
#[gpui::test]
fn a_headless_cli_runs_once_by_keyboard(cx: &mut TestAppContext) {
    let (root, settings) = own_folders(
        "headless-keys",
        &format!(
            "[[agent]]\nid = \"cli\"\nname = \"Quick CLI\"\ncommand = \"/bin/sh\"\nargs = [\"{HEADLESS}\"]\n[agent.adapter.headless]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    let press = |cx: &mut VisualTestContext, keys: &str| {
        cx.simulate_keystrokes(keys);
        draw(cx);
    };
    let started =
        |cx: &mut VisualTestContext| agents(&bench, cx).read_with(cx, |v, _| !v.rows().is_empty());
    click(cx, "ai-new");
    click(cx, "ai-new-agent-cli");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "ai-headless").is_none(), "Cancel by key");
    click(cx, "ai-new");
    click(cx, "ai-new-agent-cli");
    press(cx, "shift-tab");
    press(cx, "enter");
    assert!(node(cx, "ai-headless").is_some(), "Run needs a prompt");
    // The prompt has the keys again; Space is text there.
    cx.simulate_input("hello there");
    press(cx, "tab");
    press(cx, "tab");
    semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    draw(cx);
    assert!(!started(cx), "nothing runs yet");
    press(cx, "tab");
    cx.simulate_input("!");
    press(cx, "shift-tab");
    press(cx, "enter");
    assert!(started(cx), "Return runs it");
    assert!(node(cx, "ai-headless").is_none(), "the dialog closed");
    until(cx, 10, "the headless CLI ran its prompt", |cx| {
        state(&bench, cx) == "Done"
    });
    let said = texts(&bench, cx);
    assert!(said.contains("prompt: hello there!"), "{said}");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// Waits up to ten seconds for `done`, without a window (the host runs on its own threads).
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out: {what}");
}

/// `SPEC-0348` v9.8 AK-32 (behaviour 67): Settings › AI › Agents shows the budget across agents as
/// the host keeps it: the total's cap and sum, a conductor's cap and sum and the latest refusal,
/// read only; `agent-host.toml` stays as it was.
#[gpui::test]
fn settings_agents_section_shows_the_budget_across_agents(cx: &mut TestAppContext) {
    use ferris_idea_core::agent_host::{self as host, AgentState};
    let agents = format!(
        "[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{FAKE}\"]\n[agent.adapter]\ndeclares = [\"usage\"]\n"
    );
    let (root, settings) = own_folders("settings-budget", &agents);
    let file = settings.join("agent-host.toml");
    // The person's file read once without a cap makes the sums file at 0 (behaviour 66); then
    // the person sets the caps.
    host::load_host_config(&file, &root);
    std::fs::write(
        &file,
        format!(
            "[budget]\ntotal_micros = 10000\nper_conductor_micros = 4000\nsession_calls = 50\n\n{agents}"
        ),
    )
    .unwrap();
    let before = std::fs::read(&file).unwrap();

    // An agent an MCP caller started reports 4500 millionths of a US dollar; its next prompt is
    // over the caller's cap and refused.
    let shared = host::shared(&root);
    let loaded = host::load_host_config(&file, &root);
    let def = loaded.config.get("fake").expect("the fake agent").clone();
    let plan = host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    let id = shared.start(&def, plan, 4).unwrap();
    let state = |id: &str| shared.snapshot(id).map(|s| s.state).ok();
    wait_for("the agent waits", || {
        state(&id) == Some(AgentState::WaitingForInput)
    });
    shared.conducted_by(&id, "mcp:one");
    shared.prompt(&id, "usage-usd").unwrap();
    wait_for("the turn's use is counted", || {
        shared.budget_view()["spent_micros"] == 4500
    });
    // The use is counted when the turn's answer comes, before the host has recorded what the
    // turn changed; until then the agent is working and takes no prompt for that reason. The
    // prompt goes once the turn has ended, so only the budget can refuse it.
    wait_for("the turn has ended", || {
        state(&id) == Some(AgentState::Idle)
    });
    let refused = shared.prompt(&id, "hello").unwrap_err();
    assert!(refused.contains("used up"), "{refused}");

    let (bench, cx) = window(&root, &settings, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(ferris_idea_workbench::settings_model::Page::Ai, window, cx)
    });
    crate::ai_assistant_handtests::ai_page_settled(&bench, cx);
    let value = |cx: &mut VisualTestContext, id: &str| {
        crate::ai_assistant_handtests::roll_settings_to(cx, id);
        node(cx, id)
            .unwrap_or_else(|| panic!("{id} is shown"))
            .raw_value()
            .map(str::to_owned)
            .unwrap_or_default()
    };
    assert_eq!(
        value(cx, "settings-ai-agents-budget-total"),
        "$0.0045 of $0.01 spent"
    );
    let conductor = node(cx, "settings-ai-agents-budget-conductor-mcp:one").expect("the conductor");
    assert_eq!(conductor.name(), Some("mcp:one"));
    assert_eq!(conductor.raw_value(), Some("$0.0045 of $0.004 spent"));
    let last = value(cx, "settings-ai-agents-budget-refusal");
    assert!(
        last.contains(&format!("prompt of {id}")) && last.contains("`mcp:one` started is used up"),
        "{last}"
    );
    // SPEC-0367 v2 AK-7: the stop, the rate limit and the session budgets beside it.
    assert_eq!(value(cx, "settings-ai-agents-stop"), "Not set");
    assert_eq!(
        value(cx, "settings-ai-agents-rate"),
        "120 changes per minute for each MCP client"
    );
    assert_eq!(
        value(cx, "settings-ai-agents-session-caps"),
        "50 tool calls"
    );
    assert_eq!(std::fs::read(&file).unwrap(), before, "read only");
    let _ = shared.stop(&id);
}
