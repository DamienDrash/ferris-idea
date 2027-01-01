//! The one conversation component of the AI Chat window (`SPEC-0363` r1b: AK-1, AK-2, AK-11,
//! AK-25 and the transcript rows of behaviours 40–42, Stop of behaviour 56): a fake ACP agent (a
//! shell script, no model, no network, no credentials) in the same frame as the chat, with real
//! clicks, keys, typing and the scroll wheel.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::agents_window::until;
use ferris_idea_core::KeyboardApproval;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

pub(crate) type Bench = Entity<WorkbenchView>;

const AGENT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-conversation.sh"
);

/// A workspace with `src/parser.rs` and a settings folder beside it with `agents`.
pub(crate) fn folders(name: &str, agents: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("ferris-idea-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, settings) = (base.join("ws"), base.join("settings"));
    for d in [&root.join("src"), &settings] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(root.join("src/parser.rs"), "pub fn parse() {}\n").unwrap();
    std::fs::write(settings.join("agent-host.toml"), agents).unwrap();
    (
        root.canonicalize().unwrap(),
        settings.canonicalize().unwrap(),
    )
}

pub(crate) fn agent(id: &str, name: &str) -> String {
    format!(
        "[[agent]]\nid = \"{id}\"\nname = \"{name}\"\ncommand = \"/bin/sh\"\nargs = [\"{AGENT}\"]\n"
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
        // A chat that is set up, so its field is drawn (SPEC-0363 v1.6 behaviour 2); nothing
        // here sends a chat question.
        ide.ai.endpoint = "http://127.0.0.1:9/v1".into();
        ide.ai.model = "test-llm".into();
        cx.set_global(CurrentIdeSettings(ide));
    });
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    (bench, cx)
}

pub(crate) fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Every drawn node in view: test id, name and visible bounds.
fn drawn(cx: &mut VisualTestContext) -> Vec<(String, String, ferris_idea_uidriver::tree::Rect)> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .map(|t| {
                t.iter()
                    .filter_map(|n| {
                        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
                        Some((
                            n.test_id().unwrap_or("").to_owned(),
                            n.name().unwrap_or("").to_owned(),
                            r,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

pub(crate) fn node(
    cx: &mut VisualTestContext,
    id: &str,
) -> Option<(String, ferris_idea_uidriver::tree::Rect)> {
    drawn(cx)
        .into_iter()
        .find(|(i, _, _)| i == id)
        .map(|(_, n, r)| (n, r))
}

fn named(cx: &mut VisualTestContext, prefix: &str) -> Vec<(String, String)> {
    drawn(cx)
        .into_iter()
        .filter(|(i, _, _)| i.starts_with(prefix))
        .map(|(i, n, _)| (i, n))
        .collect()
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let (_, r) = node(cx, id).unwrap_or_else(|| panic!("{id} is drawn and in view"));
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    draw(cx);
}

fn status(cx: &mut VisualTestContext) -> String {
    node(cx, "ai-status-line").map(|n| n.0).unwrap_or_default()
}

/// Starts configured agent `id` from + and waits for its first prompt.
pub(crate) fn start(bench: &Bench, cx: &mut VisualTestContext, id: &str) -> String {
    click(cx, "ai-new");
    bench
        .read_with(cx, |b, cx| {
            b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
        })
        .unwrap()
        .update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, &format!("ai-new-agent-{id}"));
    until(cx, 10, "the agent is ready", |cx| {
        status(cx).contains("is ready for your first message")
    });
    shown(bench, cx)
}

fn shown(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.ai_chat_view()
            .unwrap()
            .read(cx)
            .shown_session()
            .to_owned()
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

pub(crate) fn close_and_clean(cx: &mut VisualTestContext, root: &Path) {
    click(cx, "ai-more");
    click(cx, "ai-more-close");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0363` AK-1 and behaviours 40–42, 56: no tabs; + lists the chat, both agents and Find;
/// the agent's session is drawn by the same component (transcript, status line, composer); its
/// steps are tool rows in our words with a check or "failed", the thought collapsed, the plan a
/// checklist, no protocol names; ⌘F2 stops the running turn and the session stays.
#[gpui::test]
fn one_window_with_a_switcher_starts_agents_from_new(cx: &mut TestAppContext) {
    let (root, settings) = folders(
        "ai-window-one",
        &format!("{}{}", agent("codex", "Codex"), agent("gemini", "Gemini")),
    );
    let (bench, cx) = window(&root, &settings, cx);
    assert!(named(cx, "ai-tab-").is_empty(), "no tabs");
    click(cx, "ai-new");
    for id in [
        "ai-new-chat",
        "ai-new-agent-codex",
        "ai-new-agent-gemini",
        "ai-new-find",
    ] {
        assert!(node(cx, id).is_some(), "{id} in +");
    }
    cx.simulate_keystrokes("escape");
    let codex = start(&bench, cx, "codex");
    assert!(codex.starts_with("codex"), "{codex}");
    for id in ["ai-transcript", "ai-status-line", "ai-question", "ai-send"] {
        assert!(node(cx, id).is_some(), "{id} is drawn for the agent");
    }

    prompt(cx, "steps");
    until(cx, 10, "the turn ends", |cx| {
        status(cx).contains("is ready for your next message")
    });
    let tools = named(cx, "ai-tool-");
    let labels: Vec<&str> = tools.iter().map(|(_, n)| n.as_str()).collect();
    // A failed call never reads as done (hand test 221 finding g).
    assert_eq!(
        labels,
        ["Read src/parser.rs", "Could not run cargo test -p parser"]
    );
    let values: Vec<Option<String>> = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        tools
            .iter()
            .map(|(id, _)| {
                tree.iter()
                    .find(|n| n.test_id() == Some(id.as_str()))
                    .and_then(|n| n.raw_value().map(str::to_owned))
            })
            .collect()
    });
    assert_eq!(values, [Some("done".into()), Some("failed".into())]);
    let thought = named(cx, "ai-thought-");
    assert!(
        thought.len() == 1 && thought[0].1.contains("Thought for"),
        "{thought:?}"
    );
    assert!(named(cx, "ai-thought-text-").is_empty(), "collapsed");
    click(cx, &thought[0].0.clone());
    assert!(
        named(cx, "ai-thought-text-")
            .iter()
            .any(|(_, n)| n.contains("Where does the parser start?")),
        "the thought opens in place"
    );
    let plan = named(cx, "ai-plan-");
    assert_eq!(plan.len(), 1, "one plan per turn: {plan:?}");
    assert_eq!(plan[0].1, "Plan · 1 of 2 done");
    let all: Vec<String> = drawn(cx).into_iter().map(|(_, n, _)| n).collect();
    assert!(
        !all.iter()
            .any(|n| n.contains("tool_call") || n.contains("read_file")),
        "no protocol names: {all:?}"
    );

    // ⌘F2 in the window stops the running turn; the session stays and shows Stopped until the
    // next message (hand test 221 finding b).
    prompt(cx, "wait");
    until(cx, 10, "the agent runs the command", |cx| {
        status(cx).contains("is running sleep 600")
    });
    assert!(node(cx, "ai-stop").is_some(), "Stop while it runs");
    cx.simulate_keystrokes("cmd-f2");
    until(cx, 10, "the turn is stopped", |cx| {
        status(cx).starts_with("You stopped ")
    });
    let host = ferris_idea_core::agent_host::shared(&root);
    until(cx, 10, "the agent confirms the stop", |_| {
        host.snapshot(&codex)
            .is_ok_and(|s| s.state == ferris_idea_core::agent_host::AgentState::Idle)
    });
    assert!(
        status(cx).starts_with("You stopped "),
        "Stopped lasts after the agent confirmed: {}",
        status(cx)
    );
    assert!(node(cx, "ai-stop").is_none(), "no Stop while nothing runs");
    assert!(
        named(cx, "agents-entry-")
            .iter()
            .any(|(_, n)| n == "Stopped by you"),
        "the transcript says who stopped it"
    );
    assert_eq!(shown(&bench, cx), codex, "Stop never closes the session");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` v1.5 behaviours 32 and 43 (hand test 221 findings k and d): the question card shows
/// every answer the agent offers; a Markdown link in an answer is its label, never the raw
/// Markdown; one to a file of the project opens that file, a web address or a file outside the
/// project is plain text with its address and opens nothing.
#[gpui::test]
fn question_options_and_links_of_an_agent(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-agent-card", &agent("codex", "Codex"));
    let (bench, cx) = window(&root, &settings, cx);
    start(&bench, cx, "codex");
    prompt(cx, "ask-three");
    until(cx, 10, "the agent asks", |cx| {
        node(cx, "ai-dock-question").is_some()
    });
    let question = node(cx, "ai-dock-question").unwrap().0;
    for option in [
        "[1] (Recommended) ht222.txt",
        "[2] ht221-2.txt",
        "[3] second.txt",
    ] {
        assert!(question.contains(option), "{option} in {question:?}");
    }
    assert!(node(cx, "ai-dock-details").is_none(), "nothing left out");

    prompt(cx, "links");
    until(cx, 10, "the answer with links", |cx| {
        transcript_has(cx, "Created notes.txt.")
    });
    let all = all_names(cx);
    assert!(!all.contains("](") && !all.contains("[notes.txt]"), "{all}");
    assert!(
        transcript_has(
            cx,
            "See the guide (https://example.com/guide) and hosts (file:///etc/hosts)."
        ),
        "{all}"
    );
    let links = named(cx, "ai-link-");
    assert_eq!(
        links.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(),
        ["notes.txt"],
        "only the project file is a link"
    );
    click(cx, &links[0].0.clone());
    let (name, text) = active_tab(&bench, cx);
    assert_eq!((name.as_str(), text.as_str()), ("notes.txt", "hello\n"));
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(
        chat.read_with(cx, |c, _| c.pending_link().map(str::to_owned)),
        None
    );
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-2: with only a chat, no status line while idle, no mode control, no count, and
/// no text of the window says "agent", "mode" or "ACP"; one session has no groups.
#[gpui::test]
fn chat_only_shows_no_agent_machinery(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-window-chat-only", "");
    let (_bench, cx) = window(&root, &settings, cx);
    for id in ["ai-status-line", "ai-needs-count", "agents-mode", "ai-stop"] {
        assert!(node(cx, id).is_none(), "{id} is not drawn");
    }
    let words: Vec<String> = drawn(cx)
        .into_iter()
        .filter(|(i, _, _)| i.starts_with("ai-") || i.starts_with("agents-"))
        .map(|(_, n, _)| n.to_lowercase())
        .collect();
    assert!(
        !words
            .iter()
            .any(|n| n.contains("agent") || n.contains("mode") || n.contains("acp")),
        "{words:?}"
    );
    click(cx, "ai-session-switcher");
    assert!(named(cx, "ai-switcher-group-").is_empty(), "no groups");
    cx.simulate_keystrokes("escape");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0363` AK-11: an approval, a question and an error of the agent leave the keyboard focus
/// where it was, in the editor and in the composer.
#[gpui::test]
fn agent_events_never_move_the_focus(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-window-focus", &agent("codex", "Codex"));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "codex");
    let host = ferris_idea_core::agent_host::shared(&root);
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("src/parser.rs"), window, cx)
    });
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    cx.update(|window, cx| window.focus(&editor.read(cx).focus(), cx));
    let in_editor = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| editor.read(cx).focus().is_focused(window))
    };
    let in_composer = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| chat.read(cx).focus(cx).is_focused(window))
    };
    host.prompt(&id, "needs-approval").unwrap();
    until(cx, 10, "the approval is drawn", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    assert!(in_editor(cx), "an approval leaves the focus in the editor");
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "the turn ends", |cx| {
        status(cx).contains("is ready for your next message")
    });

    click(cx, "ai-question");
    assert!(in_composer(cx));
    host.prompt(&id, "needs-approval").unwrap();
    until(cx, 10, "the second approval is drawn", |cx| {
        node(cx, "ai-allow-2").is_some()
    });
    assert!(
        in_composer(cx),
        "an approval leaves the focus in the composer"
    );
    click(cx, "ai-dont-allow-2");
    until(cx, 10, "the turn ends", |cx| {
        status(cx).contains("is ready for your next message")
    });
    click(cx, "ai-question");
    host.prompt(&id, "error").unwrap();
    until(cx, 10, "the error is shown", |cx| {
        node(cx, "ai-dock").is_some()
    });
    assert!(in_composer(cx), "an error leaves the focus in the composer");
    close_and_clean(cx, &root);
}

/// The y of the node `id` in view.
fn y_of(cx: &mut VisualTestContext, id: &str) -> f32 {
    node(cx, id).unwrap_or_else(|| panic!("{id} in view")).1.y
}

fn wheel(cx: &mut VisualTestContext, dy: f32) {
    let (_, t) = node(cx, "ai-transcript").unwrap();
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(t.x + t.w / 2.), px(t.y + t.h / 2.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    draw(cx);
}

/// `SPEC-0363` AK-25: at the bottom the transcript follows; scrolled up, new entries do not move
/// it and Newest ↓ appears; with a full text open new output does not move it either.
#[gpui::test]
fn following_yields_to_the_reader(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-window-follow", &agent("codex", "Codex"));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "codex");
    let host = ferris_idea_core::agent_host::shared(&root);
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let following = |cx: &mut VisualTestContext| chat.read_with(cx, |v, _| v.following());
    let rows = |cx: &mut VisualTestContext| named(cx, "ai-tool-");
    let turns = |id: &str| host.snapshot(id).map(|s| s.turns).unwrap_or(0);
    let turn = |cx: &mut VisualTestContext, text: &str| {
        let before = turns(&id);
        host.prompt(&id, text).unwrap();
        until(cx, 10, "the turn ends", |cx| {
            turns(&id) > before && status(cx).contains("is ready for your next message")
        });
    };

    prompt(cx, "many");
    until(cx, 10, "sixty rows", |cx| {
        status(cx).contains("is ready for your next message")
    });
    let last = rows(cx)
        .last()
        .cloned()
        .expect("the newest row is in view")
        .1;
    assert_eq!(last, "Read src/file60.rs", "at the bottom the view follows");
    assert!(following(cx) && node(cx, "ai-newest").is_none());

    // Scrolled up: new rows do not move the view; Newest ↓ appears.
    wheel(cx, 600.);
    assert!(!following(cx), "scrolling up stops following");
    let first = rows(cx).first().cloned().unwrap().0;
    let y = y_of(cx, &first);
    turn(cx, "many");
    assert_eq!(y_of(cx, &first), y, "the reader's place stays");
    assert!(node(cx, "ai-newest").is_some(), "Newest ↓ is offered");
    click(cx, "ai-newest");
    assert!(following(cx));
    assert!(node(cx, "ai-newest").is_none());

    // A full text opened at the bottom: new output does not move it, also while the agent's
    // oldest entries leave the top (it keeps 500).
    turn(cx, "long");
    let toggle = named(cx, "agents-details-")[0].0.clone();
    click(cx, &toggle);
    let entry = toggle.replace("agents-details-", "agents-entry-");
    let y = y_of(cx, &entry);
    turn(cx, "many");
    assert_eq!(y_of(cx, &entry), y, "the open text stays where it is read");
    close_and_clean(cx, &root);
}

// The request dock (`SPEC-0363` r2: AK-12 to AK-18, AK-20).

const DOCK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-dock.sh"
);

/// The dock agent, signed in from the start (`signed`) or waiting for a sign-in.
pub(crate) fn dock_agent(signed: bool) -> String {
    format!(
        "[[agent]]\nid = \"dock\"\nname = \"Dock\"\ncommand = \"/bin/sh\"\nargs = [\"{DOCK}\"{}]\n",
        if signed { ", \"yes\"" } else { "" }
    )
}

pub(crate) fn host(root: &Path) -> std::sync::Arc<ferris_idea_core::agent_host::AgentHost> {
    ferris_idea_core::agent_host::shared(root)
}

fn pending(root: &Path, id: &str) -> Vec<u64> {
    host(root)
        .snapshot(id)
        .map(|s| s.pending_approvals.iter().map(|p| p.request).collect())
        .unwrap_or_default()
}

fn name_of(cx: &mut VisualTestContext, id: &str) -> String {
    node(cx, id).map(|n| n.0).unwrap_or_default()
}

/// Every name drawn, one per line.
fn all_names(cx: &mut VisualTestContext) -> String {
    drawn(cx)
        .into_iter()
        .map(|(_, n, _)| n)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The effects of the node `id` as the tree has them.
fn effects(cx: &mut VisualTestContext, id: &str) -> Option<Vec<semantics::Effect>> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .unwrap()
            .iter()
            .find(|n| n.test_id() == Some(id))
            .and_then(|n| n.effects.clone())
    })
}

/// Moves the dock's clock on. It stands still otherwise (only a round of `until` that has to wait
/// moves it too), so a slow machine never uses up a delay the test measures.
fn pass(cx: &mut VisualTestContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    draw(cx);
}

/// Passes the dock's arming (behaviour 28).
fn armed(cx: &mut VisualTestContext) {
    pass(cx, 800);
}

fn transcript_has(cx: &mut VisualTestContext, text: &str) -> bool {
    named(cx, "agents-entry-")
        .iter()
        .chain(named(cx, "ai-").iter())
        .any(|(_, n)| n.contains(text))
}

/// `SPEC-0363` AK-12: with the transcript scrolled to the top, the dock stands directly above the
/// status line and the composer, at most half the window high; a diff of 300 lines scrolls
/// inside it with the buttons in view; with nothing waiting it has no height.
#[gpui::test]
fn the_dock_stays_above_the_composer(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-place", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    prompt(cx, "many");
    until(cx, 10, "the rows are drawn", |cx| {
        status(cx).contains("is ready for your next message")
    });
    wheel(cx, 20_000.);
    host(&root).prompt(&id, "edit").unwrap();
    until(cx, 10, "the request is in the dock", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    let (_, dock) = node(cx, "ai-dock").unwrap();
    let (_, line) = node(cx, "ai-status-line").unwrap();
    let (_, field) = node(cx, "ai-question").unwrap();
    let (_, allow) = node(cx, "ai-allow-1").unwrap();
    assert!(dock.y + dock.h <= line.y + 1., "{dock:?} above {line:?}");
    assert!(line.y < field.y, "the status line above the composer");
    assert!(dock.h <= 450. + 1., "at most half the window: {dock:?}");
    assert!(
        allow.y >= dock.y && allow.y + allow.h <= dock.y + dock.h + 1.,
        "Allow once in view inside the dock: {allow:?} {dock:?}"
    );
    let (_, diff) = node(cx, "ai-dock-diff").unwrap();
    assert!(
        diff.h < 300. * 10.,
        "the 300-line diff is clipped inside the dock: {diff:?}"
    );
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "the dock leaves", |cx| {
        node(cx, "ai-dock").is_none()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-13: two requests page as "1 of 2" with ⌥→; a third one arriving while the
/// pointer is over the dock changes the count, not the shown request; each is decided alone.
#[gpui::test]
fn several_requests_page_and_hold(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-pages", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    host(&root).prompt(&id, "two").unwrap();
    until(cx, 10, "two requests", |cx| {
        name_of(cx, "ai-dock-pager") == "1 of 2"
    });
    assert!(name_of(cx, "ai-dock-calls-it").ends_with("calls it: First step"));
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    cx.update(|window, cx| chat.update(cx, |c, cx| c.focus_dock(window, cx)));
    cx.simulate_keystrokes("alt-right");
    draw(cx);
    assert_eq!(name_of(cx, "ai-dock-pager"), "2 of 2");
    assert!(name_of(cx, "ai-dock-calls-it").ends_with("calls it: Second step"));

    let (_, d) = node(cx, "ai-dock").unwrap();
    cx.simulate_mouse_move(
        point(px(d.x + d.w / 2.), px(d.y + 4.)),
        None,
        Modifiers::none(),
    );
    std::fs::write(root.join(".third"), "").unwrap();
    until(cx, 10, "the third is counted", |cx| {
        name_of(cx, "ai-dock-pager") == "2 of 3"
    });
    assert!(
        name_of(cx, "ai-dock-calls-it").ends_with("calls it: Second step"),
        "the shown request holds"
    );
    click(cx, "ai-dont-allow-2");
    until(cx, 10, "the second is decided alone", |_| {
        pending(&root, &id) == [1, 3]
    });
    until(cx, 5, "the dock shows the oldest left", |cx| {
        name_of(cx, "ai-dock-pager") == "1 of 2"
    });
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "one left", |_| pending(&root, &id) == [3]);
    until(cx, 5, "no pager for one request", |cx| {
        node(cx, "ai-dock-pager").is_none() && node(cx, "ai-dont-allow-3").is_some()
    });
    click(cx, "ai-dont-allow-3");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-14 and AK-16: an edit request in our words with the agent's title as "calls
/// it", the file with its counts, the diff with signs and numbers, the scope sentence and the
/// buttons by option kind whatever the agent's labels; no standing approval, the note about it
/// once per session. Don't allow, tell why answers at once and the reason is the agent's next
/// prompt.
#[gpui::test]
fn buttons_are_named_by_option_kind(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-buttons", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    host(&root).prompt(&id, "edit").unwrap();
    until(cx, 10, "the edit request", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    assert_eq!(name_of(cx, "ai-dock-heading"), "Dock wants to edit 1 file");
    assert_eq!(name_of(cx, "ai-dock"), "Dock wants to edit 1 file");
    assert_eq!(
        name_of(cx, "ai-dock-calls-it"),
        "Dock calls it: Write the parser"
    );
    assert_eq!(name_of(cx, "ai-dock-file-0"), "src/parser.rs +150 −150");
    assert_eq!(
        name_of(cx, "ai-dock-scope"),
        "Allow once covers this edit only. It asks again next time."
    );
    assert!(name_of(cx, "ai-allow-1").starts_with("Allow once"));
    assert_eq!(name_of(cx, "ai-dont-allow-1"), "Don't allow");
    assert_eq!(name_of(cx, "ai-dont-allow-why-1"), "Don't allow, tell why…");
    assert_eq!(
        name_of(cx, "ai-dock-standing"),
        "Dock also offers standing approvals; Ferris IDEA asks every time."
    );
    let rows: Vec<String> = cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .unwrap()
            .iter()
            .filter(|n| n.name().is_some_and(|m| m.starts_with("line ")))
            .filter_map(|n| n.name().map(str::to_owned))
            .collect()
    });
    assert!(
        rows.contains(&"line 1, removed: old line 1".to_owned())
            && rows.contains(&"line 1, added: new line 1".to_owned()),
        "{:?}",
        &rows[..rows.len().min(4)]
    );
    let names = all_names(cx);
    for label in ["Approve", "Deny", "Always"] {
        assert!(
            !names.lines().any(|l| l == label),
            "the agent's label {label} is no button"
        );
    }

    click(cx, "ai-dont-allow-why-1");
    assert!(node(cx, "ai-dont-allow-reason").is_some());
    cx.simulate_input("run only the unit tests");
    cx.simulate_keystrokes("enter");
    draw(cx);
    until(cx, 10, "the rejection is answered at once", |_| {
        pending(&root, &id).is_empty()
    });
    until(cx, 10, "the reason is the next prompt", |cx| {
        transcript_has(cx, "My reason: run only the unit tests")
    });
    assert!(transcript_has(
        cx,
        "You didn't allow: edit src/parser.rs — reason: run only the unit tests"
    ));
    until(cx, 10, "the reason's turn ends", |cx| {
        status(cx).contains("is ready for your next message")
    });

    // The note stands once per session.
    host(&root).prompt(&id, "edit").unwrap();
    until(cx, 10, "the second edit request", |cx| {
        node(cx, "ai-allow-2").is_some()
    });
    assert!(node(cx, "ai-dock-standing").is_none(), "once per session");
    click(cx, "ai-dont-allow-2");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-15 in the window and AK-17: a command request shows the whole command, the
/// folder, Copy command and the warning lines; a click on Allow once within 700 ms after the
/// shown request changed (a new request, a resize) does nothing, after it the click allows.
#[gpui::test]
fn allow_is_armed_after_the_request_changes(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-arming", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    host(&root).prompt(&id, "command").unwrap();
    until(cx, 10, "the command request", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    click(cx, "ai-allow-1");
    assert_eq!(
        pending(&root, &id),
        [1],
        "a click while arming does nothing"
    );
    assert!(name_of(cx, "ai-dock-note").contains("not active yet"));
    assert_eq!(
        name_of(cx, "ai-dock-heading"),
        "Dock wants to run a command"
    );
    assert_eq!(name_of(cx, "ai-dock-command"), "rm -r target");
    assert!(name_of(cx, "ai-dock-folder").ends_with(", the project folder"));
    assert_eq!(
        name_of(cx, "ai-dock-warning-0"),
        "Deletes files: rm -r target"
    );
    assert!(node(cx, "ai-copy-command-1").is_some());
    assert_eq!(
        name_of(cx, "ai-dock-scope"),
        "Allow once runs this exact command one time. It asks again for the next one."
    );
    armed(cx);
    cx.simulate_resize(gpui::size(px(1300.), px(900.)));
    draw(cx);
    click(cx, "ai-allow-1");
    assert_eq!(pending(&root, &id), [1], "a resize arms again");
    pass(cx, 699);
    click(cx, "ai-allow-1");
    assert_eq!(pending(&root, &id), [1], "699 ms are not enough");
    pass(cx, 1);
    click(cx, "ai-allow-1");
    until(cx, 10, "the request is allowed", |cx| {
        transcript_has(cx, "answered 902: yes")
    });
    assert!(transcript_has(cx, "You allowed once: rm -r target"));
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-18: Allow once and the sign-in methods carry the Trust effect and the UI driver's
/// press of them is refused as reserved; Don't allow and Copy command can be pressed; the line
/// "Only you can approve: click to allow." stands under Allow once.
#[gpui::test]
fn approving_stays_the_persons(cx: &mut TestAppContext) {
    use ferris_idea_uidriver::security::{Actor, Grants, authorize};
    let (root, settings) = folders("ai-dock-trust", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    host(&root).prompt(&id, "command").unwrap();
    until(cx, 10, "the command request", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    let (_, allow) = node(cx, "ai-allow-1").unwrap();
    let (hint, at) = node(cx, "ai-allow-hint").unwrap();
    assert_eq!(hint, "Only you can approve: click to allow.");
    assert!(at.y > allow.y, "the line stands under Allow once");
    let driver = Actor::External {
        client: "test".into(),
        session: "s".into(),
    };
    let grants = Grants::of(&["ui", "agents"]);
    let press = |cx: &mut VisualTestContext, test_id: &str| {
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let n = tree
                .iter()
                .find(|n| n.test_id() == Some(test_id))
                .unwrap()
                .clone();
            let click: ferris_idea_uidriver::action::Action =
                serde_json::from_value(serde_json::json!({"action": "click"})).unwrap();
            authorize(&driver, &click, Some(&n), &[], &grants).map_err(|e| e.code)
        })
    };
    assert_eq!(
        effects(cx, "ai-allow-1"),
        Some(vec![semantics::Effect::Trust])
    );
    assert_eq!(
        press(cx, "ai-allow-1"),
        Err(ferris_idea_uidriver::error::ErrorCode::Reserved)
    );
    assert!(press(cx, "ai-dont-allow-1").is_ok());
    assert!(press(cx, "ai-copy-command-1").is_ok());
    assert!(press(cx, "ai-dont-allow-why-1").is_ok());
    click(cx, "ai-dont-allow-1");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` v1.4 AK-40 (macOS, where the key is allowed): an agent the person gave the login
/// keychain (`keychain = true`) says so in its sign-in card and in the status line, in the warning
/// style (`SPEC-0348` v5.4 behaviour 42). The fake agent never touches the keychain.
#[cfg(target_os = "macos")]
#[gpui::test]
fn keychain_is_warned_in_the_card_and_the_status_line(cx: &mut TestAppContext) {
    let config = format!("{}[agent.sandbox]\nkeychain = true\n", dock_agent(false));
    let (root, settings) = folders("ai-keychain-warning", &config);
    let (bench, cx) = window(&root, &settings, cx);
    click(cx, "ai-new");
    bench
        .read_with(cx, |b, cx| {
            b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
        })
        .unwrap()
        .update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-dock");
    until(cx, 10, "the sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    assert_eq!(
        name_of(cx, "ai-keychain-warning"),
        "Dock may read your login keychain."
    );
    assert!(
        status(cx).starts_with("Dock · may read your login keychain · "),
        "{}",
        status(cx)
    );
    close_and_clean(cx, &root);
}

/// Presses `key` and lets it go: a button acts when the key goes up.
pub(crate) fn press_and_release(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    draw(cx);
}

/// `SPEC-0363` AK-58: the keyboard alone goes to every button of the sign-in and back, and signs in.
#[gpui::test]
fn sign_in_by_keys(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-sign-in-keys", &dock_agent(false));
    let (bench, cx) = window(&root, &settings, cx);
    cx.update(|_, cx| {
        let ide = &mut cx.global_mut::<CurrentIdeSettings>().0;
        ide.ai.sessions.keyboard_approval = KeyboardApproval::SpaceTwice;
    });
    click(cx, "ai-new");
    bench
        .read_with(cx, |b, cx| {
            b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
        })
        .unwrap()
        .update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-dock");
    until(cx, 10, "the sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    let on = crate::change_sets_window::keys_on;
    for key in ["tab", "shift-tab"] {
        let mut stops = Vec::new();
        for _ in 0..30 {
            cx.simulate_keystrokes(key);
            draw(cx);
            stops.extend(on(cx));
        }
        for id in [
            "ai-sign-in-0",
            "ai-sign-in-1",
            "ai-dock-details",
            "ai-sign-in-more",
            "ai-question",
        ] {
            assert!(
                stops.iter().any(|s| s == id),
                "{key} reaches {id}: {stops:?}"
            );
        }
    }
    let go = |cx: &mut VisualTestContext, id: &str| {
        for _ in 0..30 {
            if on(cx).as_deref() == Some(id) {
                return;
            }
            cx.simulate_keystrokes("tab");
            draw(cx);
        }
        panic!("Tab never reaches {id}");
    };
    go(cx, "ai-dock-details");
    press_and_release(cx, "enter");
    assert!(
        node(cx, "ai-sign-in-reason").is_some(),
        "Return opens Details"
    );
    go(cx, "ai-sign-in-0");
    // The button takes no key in the first second after the focus came (behaviour 30), and says so.
    pass(cx, 800);
    press_and_release(cx, "space");
    assert!(name_of(cx, "ai-dock-note").contains("not active yet"));
    pass(cx, 300);
    press_and_release(cx, "space");
    assert!(name_of(cx, "ai-dock-note").contains("Press Space again"));
    assert!(
        node(cx, "ai-sign-in-waiting").is_none(),
        "one Space only arms"
    );
    press_and_release(cx, "space");
    until(cx, 10, "it signs in", |cx| {
        node(cx, "ai-sign-in-waiting").is_some() || node(cx, "ai-sign-in-0").is_none()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-20: the sign-in shows its sentence, the methods as buttons (the first primary,
/// at most three, More ways), the description and the reason behind Details; a failure says
/// "didn't work" with Try again; a click shows the waiting phase with Cancel; success leaves the
/// dock.
#[gpui::test]
fn sign_in_in_phases(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-sign-in", &dock_agent(false));
    let (bench, cx) = window(&root, &settings, cx);
    click(cx, "ai-new");
    bench
        .read_with(cx, |b, cx| {
            b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
        })
        .unwrap()
        .update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, "ai-new-agent-dock");
    until(cx, 10, "the sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    let id = shown(&bench, cx);
    assert_eq!(name_of(cx, "ai-dock-heading"), "Dock needs you to sign in");
    assert_eq!(
        name_of(cx, "ai-sign-in-text"),
        "Choose how. Dock opens its own sign-in; Ferris IDEA never sees your password or key."
    );
    assert_eq!(
        name_of(cx, "ai-sign-in-0"),
        "Sign in: Log in with the browser"
    );
    assert_eq!(
        name_of(cx, "ai-sign-in-0-description"),
        "Opens your browser on the sign-in page"
    );
    assert_eq!(
        effects(cx, "ai-sign-in-0"),
        Some(vec![semantics::Effect::Trust])
    );
    assert!(node(cx, "ai-sign-in-3").is_none(), "at most three");
    assert_eq!(name_of(cx, "ai-sign-in-more"), "More ways (1)");
    click(cx, "ai-dock-details");
    assert!(name_of(cx, "ai-sign-in-reason").contains("Authentication required"));

    armed(cx);
    click(cx, "ai-sign-in-1");
    until(cx, 10, "the failure", |cx| {
        node(cx, "ai-sign-in-failed").is_some()
    });
    assert_eq!(
        name_of(cx, "ai-sign-in-failed"),
        "Signing in with Company account didn't work: the sign-in page was closed."
    );
    assert_eq!(
        name_of(cx, "ai-sign-in-0"),
        "Try again: Log in with the browser"
    );

    armed(cx);
    click(cx, "ai-sign-in-0");
    until(cx, 10, "the waiting phase", |cx| {
        node(cx, "ai-sign-in-waiting").is_some()
    });
    assert_eq!(
        name_of(cx, "ai-sign-in-waiting"),
        "Signing in with Log in with the browser… Finish it where Dock opened it."
    );
    // `SPEC-0363` v1.3 AK-39: the page the agent opened in its sandbox, for the person to open.
    until(cx, 10, "the address to open", |cx| {
        node(cx, "ai-sign-in-open-host").is_some()
    });
    assert_eq!(
        name_of(cx, "ai-sign-in-open-host"),
        "Dock wants to open: example.test"
    );
    assert_eq!(
        name_of(cx, "ai-sign-in-open"),
        "Open example.test in your browser"
    );
    assert_eq!(
        effects(cx, "ai-sign-in-open"),
        Some(vec![semantics::Effect::Trust])
    );
    assert!(node(cx, "ai-sign-in-copy-link").is_some());
    click(cx, "ai-dock-details");
    assert_eq!(
        name_of(cx, "ai-sign-in-open-url"),
        "https://example.test/sign-in?state=1"
    );
    click(cx, "ai-sign-in-cancel");
    until(cx, 10, "the methods again", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    assert!(name_of(cx, "ai-sign-in-failed").contains("you cancelled it"));
    // The agent's late answer is taken as it comes: the session opens and the dock leaves.
    std::fs::write(root.join(".signed"), "").unwrap();
    until(cx, 10, "signed in", |cx| {
        node(cx, "ai-dock").is_none() && status(cx).contains("is ready for your first message")
    });
    assert!(host(&root).snapshot(&id).unwrap().session_ready);
    close_and_clean(cx, &root);
}

const ERRORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-errors.sh"
);

fn errors_agent() -> String {
    format!(
        "[[agent]]\nid = \"errors\"\nname = \"Errors\"\ncommand = \"/bin/sh\"\nargs = [\"{ERRORS}\"]\n"
    )
}

/// The placeholder of the composer, as its node describes it.
fn placeholder(cx: &mut VisualTestContext) -> String {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .unwrap()
            .iter()
            .find(|n| n.test_id() == Some("ai-question"))
            .and_then(|n| n.node.description().map(str::to_owned))
            .unwrap_or_default()
    })
}

/// The text of the active editor tab and its file name.
fn active_tab(bench: &Bench, cx: &mut VisualTestContext) -> (String, String) {
    draw(cx);
    bench.read_with(cx, |b, cx| {
        let name = b
            .active_file()
            .and_then(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let text = b
            .active_editor_entity()
            .map(|e| e.read(cx).state.buffer.text())
            .unwrap_or_default();
        (name, text)
    })
}

/// `SPEC-0363` AK-21 and behaviours 32, 33: a question frames the composer with "Answer
/// Errors…"; Codex's plan error is one plain sentence with one fix, the failed prompt goes back
/// into the composer unsent and the transcript keeps a muted line; Details puts the masked raw
/// text, laid out, in place of the explanation, in view, and Hide details brings it back.
#[gpui::test]
fn errors_name_one_fix_and_details_replace_in_place(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-errors-details", &errors_agent());
    let (bench, cx) = window(&root, &settings, cx);
    start(&bench, cx, "errors");
    assert_eq!(placeholder(cx), "Message Errors…");
    prompt(cx, "ask");
    until(cx, 10, "the agent asks", |cx| {
        status(cx).contains("asks you a question")
    });
    assert_eq!(placeholder(cx), "Answer Errors…");

    prompt(cx, "plan");
    until(cx, 30, "the error is in the dock", |cx| {
        node(cx, "ai-dock-error-text").is_some()
    });
    assert_eq!(
        name_of(cx, "ai-dock-heading"),
        "Errors can't use gpt-6.2-sol with your ChatGPT account."
    );
    assert_eq!(
        name_of(cx, "ai-fix-edit_agent_configuration"),
        "Edit agent configuration",
        "one primary fix"
    );
    let explanation = name_of(cx, "ai-dock-error-text");
    assert!(
        !explanation.is_empty() && !explanation.contains('{'),
        "{explanation}"
    );
    assert!(node(cx, "ai-dock-error-raw").is_none());
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(
        chat.read_with(cx, |c, cx| c.question(cx)),
        "plan",
        "the prompt is back, unsent"
    );
    assert!(
        named(cx, "ai-failed-line-")
            .iter()
            .any(|(_, n)| n == "Errors couldn't answer (model not available)"),
        "the muted transcript line"
    );

    // Details replaces the explanation in place and is in view; Hide details brings it back.
    click(cx, "ai-dock-details");
    assert!(
        node(cx, "ai-dock-error-text").is_none(),
        "replaced, not below"
    );
    let raw = name_of(cx, "ai-dock-error-raw");
    assert!(
        raw.contains("\"status\": 400") && raw.contains("gpt-6.2-sol"),
        "{raw}"
    );
    assert_ne!(raw, explanation);
    assert_eq!(name_of(cx, "ai-dock-details"), "Hide details");
    assert!(node(cx, "ai-dock-copy").is_some());
    click(cx, "ai-dock-details");
    assert!(node(cx, "ai-dock-error-raw").is_none());
    assert_eq!(name_of(cx, "ai-dock-error-text"), explanation);
    assert_eq!(name_of(cx, "ai-dock-details"), "Details");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-24 and behaviours 33, 45: standard error never stands in the transcript; the
/// agent log tab from ⋯ has it cleaned and masked; a crash shows the cleaned ERROR line with
/// Restart session and Show agent log, the composer gives way to "This session has ended.", and
/// Restart session starts the same agent as a new session.
#[gpui::test]
fn transcript_rows_and_agent_log(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-errors-log", &errors_agent());
    let (bench, cx) = window(&root, &settings, cx);
    let first = start(&bench, cx, "errors");
    prompt(cx, "plan");
    until(cx, 30, "the error is in the dock", |cx| {
        node(cx, "ai-dock-error-text").is_some()
    });
    assert!(
        !all_names(cx).contains("request failed"),
        "no stderr in the transcript"
    );
    click(cx, "ai-more");
    click(cx, "ai-more-log");
    let (name, text) = active_tab(&bench, cx);
    assert_eq!(name, "Agent log — Errors");
    assert!(text.contains("Error: request failed with key"), "{text}");
    assert!(
        !text.contains("sk-FAKE") && !text.contains('\u{1b}'),
        "{text}"
    );

    bench.update_in(cx, |b, window, cx| b.show_ai_chat(false, window, cx));
    prompt(cx, "crash");
    until(cx, 30, "the crash is in the dock", |cx| {
        name_of(cx, "ai-dock-heading") == "Errors stopped unexpectedly (exit code 3)."
    });
    assert_eq!(
        name_of(cx, "ai-dock-error-text"),
        "Error: config file is broken."
    );
    assert_eq!(name_of(cx, "ai-fix-restart_session"), "Restart session");
    assert!(node(cx, "ai-ended").is_some() && node(cx, "ai-send").is_none());
    click(cx, "ai-fix-show_agent_log");
    let (_, text) = active_tab(&bench, cx);
    assert!(
        text.contains("Error: config file is broken. Fix it"),
        "{text}"
    );

    bench.update_in(cx, |b, window, cx| b.show_ai_chat(false, window, cx));
    click(cx, "ai-ended-restart");
    until(cx, 10, "a new session of the same agent", |cx| {
        shown(&bench, cx) != first && status(cx).contains("is ready for your first message")
    });
    if let Some(dir) = ferris_idea_core::user_cache_dir() {
        let _ = std::fs::remove_dir_all(dir.join("agent-logs").join(&first));
    }
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-26 and behaviours 46–48: a turn that edits one file through an edit call and
/// creates another by a command has a card listing both, the second "changed by a command";
/// ⌘D opens the turn read-only in the diff viewer with the banner and Back to the request and no
/// Accept; a file row opens that file; Undo puts both back.
#[gpui::test]
fn turn_cards_undo_and_diff_banner(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-turn-cards", &errors_agent());
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "errors");
    prompt(cx, "files");
    until(cx, 10, "the turn card", |cx| {
        node(cx, "ai-turn-1").is_some()
    });
    let heading = name_of(cx, "ai-turn-1");
    assert!(
        heading.starts_with("Turn 1 done · ") && heading.ends_with(" · 2 files changed"),
        "{heading}"
    );
    assert_eq!(
        name_of(cx, "ai-turn-1-file-0"),
        "src/parser.rs · modified +1 −0"
    );
    assert_eq!(
        name_of(cx, "ai-turn-1-file-1"),
        "tests/new.rs · added +2 −0 · changed by a command"
    );

    cx.simulate_keystrokes("cmd-d");
    let diff = bench
        .read_with(cx, |b, _| b.diff_view())
        .expect("⌘D opens the diff viewer");
    assert_eq!(
        diff.read_with(cx, |d, _| d.banner().map(str::to_owned)),
        Some("Changed by Errors in turn 1".into())
    );
    assert!(node(cx, "diff-back").is_some() && node(cx, "diff-accept").is_none());
    click(cx, "diff-back");
    assert!(bench.read_with(cx, |b, _| b.diff_view()).is_none());
    assert_eq!(shown(&bench, cx), id, "back to the session");

    click(cx, "ai-turn-1-file-1");
    let diff = bench
        .read_with(cx, |b, _| b.diff_view())
        .expect("a file row opens its diff");
    assert_eq!(
        diff.read_with(cx, |d, _| d.title().to_owned()),
        "tests/new.rs — turn 1"
    );
    click(cx, "diff-back");

    click(cx, "ai-turn-1-undo");
    until(cx, 10, "the turn is undone", |cx| {
        name_of(cx, "ai-turn-1") == "Turn 1 undone · 2 files put back"
    });
    assert!(!root.join("tests/new.rs").exists());
    assert_eq!(
        std::fs::read_to_string(root.join("src/parser.rs")).unwrap(),
        "pub fn parse() {}\n"
    );
    close_and_clean(cx, &root);
}

// ------------------------------------------------------------------------------ r3b: the queue

const QUEUE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-queue.sh"
);

fn queue_agent() -> String {
    format!(
        "[[agent]]\nid = \"q\"\nname = \"Quill\"\ncommand = \"/bin/sh\"\nargs = [\"{QUEUE}\"]\n"
    )
}

/// The prompts the fake agent got, in order.
fn prompts(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("prompts.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The names of the queue's items in order.
fn queued(cx: &mut VisualTestContext) -> Vec<String> {
    let mut items: Vec<(usize, String)> = named(cx, "ai-queue-item-")
        .into_iter()
        .filter_map(|(id, n)| Some((id.strip_prefix("ai-queue-item-")?.parse().ok()?, n)))
        .collect();
    items.sort();
    items.into_iter().map(|(_, n)| n).collect()
}

/// Types `text` into the composer and presses Enter.
fn enter_text(cx: &mut VisualTestContext, text: &str) {
    click(cx, "ai-question");
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    draw(cx);
}

/// Starts the queue agent with a turn that holds until `release`.
fn holding(bench: &Bench, cx: &mut VisualTestContext) -> String {
    let id = start(bench, cx, "q");
    prompt(cx, "hold");
    until(cx, 10, "the turn works", |cx| {
        name_of(cx, "ai-send") == "Queue"
    });
    id
}

/// Shows the workspace's chat in the AI Chat window, so the agent session is the other one.
fn show_chat(bench: &Bench, cx: &mut VisualTestContext) -> String {
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let id = chat.read_with(cx, |v, _| {
        v.sessions()
            .iter()
            .find(|s| s.kind == ferris_idea_core::ai_sessions::Kind::Chat)
            .map(|s| s.id.clone())
            .unwrap()
    });
    chat.update(cx, |v, cx| v.show_session(&id, None, cx));
    draw(cx);
    id
}

fn release(root: &Path) {
    std::fs::write(root.join("release"), "").unwrap();
}

fn announced(cx: &mut VisualTestContext) -> String {
    name_of(cx, "ai-queue-announce")
}

/// `SPEC-0363` AK-27 (behaviours 49–51, 67, 68): while the agent works Enter queues three prompts
/// in order; ⌥↑ on the third moves it to position 2, ⌥⇧↓ and the context menu's Move to top move
/// it to the ends, a drag moves the first to the end; Edit changes an item in place; ⌫ removes one
/// and ⌘Z puts it back; each change is announced; at Ready they go one per turn in this order.
#[gpui::test]
fn queue_add_reorder_edit_remove(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-queue-order", &queue_agent());
    let (bench, cx) = window(&root, &settings, cx);
    holding(&bench, cx);
    for t in ["one", "two", "three"] {
        enter_text(cx, t);
    }
    assert_eq!(queued(cx), ["1 of 3: one", "2 of 3: two", "3 of 3: three"]);
    assert_eq!(name_of(cx, "ai-queue"), "Queued messages, 3");
    assert_eq!(
        name_of(cx, "ai-queue-heading"),
        "Queued (3) · sends in this order"
    );

    // ⌥↑ on the third: position 2.
    click(cx, "ai-queue-item-3");
    cx.simulate_keystrokes("alt-up");
    draw(cx);
    assert_eq!(queued(cx), ["1 of 3: one", "2 of 3: three", "3 of 3: two"]);
    assert_eq!(announced(cx), "Moved to position 2 of 3");
    // ⌥⇧↓: to the bottom; the context menu: to the top.
    cx.simulate_keystrokes("alt-shift-down");
    draw(cx);
    assert_eq!(queued(cx), ["1 of 3: one", "2 of 3: two", "3 of 3: three"]);
    let (_, r) = node(cx, "ai-queue-item-3").unwrap();
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    cx.simulate_mouse_down(
        point(px(r.x + 40.), px(r.y + r.h / 2.)),
        gpui::MouseButton::Right,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        point(px(r.x + 40.), px(r.y + r.h / 2.)),
        gpui::MouseButton::Right,
        Modifiers::none(),
    );
    draw(cx);
    click(cx, "ai-queue-menu-top");
    assert_eq!(queued(cx), ["1 of 3: three", "2 of 3: one", "3 of 3: two"]);
    assert_eq!(announced(cx), "Moved to position 1 of 3");

    // A drag by the handle moves the first to the end.
    let (_, from) = node(cx, "ai-queue-handle-1").unwrap();
    let (_, to) = node(cx, "ai-queue-item-3").unwrap();
    let start = point(px(from.x + from.w / 2.), px(from.y + from.h / 2.));
    let end = point(px(to.x + to.w / 2.), px(to.y + to.h / 2.));
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        point(start.x, start.y + px(10.)),
        Some(gpui::MouseButton::Left),
        Modifiers::none(),
    );
    draw(cx);
    cx.simulate_mouse_move(end, Some(gpui::MouseButton::Left), Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(end, gpui::MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(queued(cx), ["1 of 3: one", "2 of 3: two", "3 of 3: three"]);
    assert_eq!(announced(cx), "Moved to position 3 of 3");

    // Edit in place: Enter keeps.
    click(cx, "ai-queue-edit-2");
    assert!(node(cx, "ai-queue-edit-field").is_some());
    cx.simulate_keystrokes("cmd-a");
    cx.simulate_input("two changed");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        queued(cx),
        ["1 of 3: one", "2 of 3: two changed", "3 of 3: three"]
    );

    // ⌫ removes the focused item; ⌘Z puts it back in its place.
    click(cx, "ai-queue-item-1");
    cx.simulate_keystrokes("backspace");
    draw(cx);
    assert_eq!(queued(cx), ["1 of 2: two changed", "2 of 2: three"]);
    assert_eq!(announced(cx), "Removed from the queue; ⌘Z puts it back");
    cx.simulate_keystrokes("cmd-z");
    draw(cx);
    assert_eq!(
        queued(cx),
        ["1 of 3: one", "2 of 3: two changed", "3 of 3: three"]
    );
    assert_eq!(announced(cx), "Put back at position 1 of 3");
    assert_eq!(
        prompts(&root),
        ["hold"],
        "nothing went while the agent works"
    );

    // At Ready they go one per turn, in this order.
    release(&root);
    until(cx, 15, "every queued prompt went", |_| {
        prompts(&root).len() == 4
    });
    assert_eq!(prompts(&root), ["hold", "one", "two changed", "three"]);
    until(cx, 10, "the list leaves", |cx| {
        node(cx, "ai-queue").is_none()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-27 (behaviour 52): while the session needs approval nothing queued is sent and
/// the heading says so; after Escape stopped a turn the queue is paused until Resume.
#[gpui::test]
fn queue_waits_while_needing_the_person_and_paused(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-queue-waits", &queue_agent());
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "q");
    host(&root).prompt(&id, "needs-approval").unwrap();
    until(cx, 10, "the approval", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    enter_text(cx, "after");
    assert_eq!(queued(cx), ["1 of 1: after"]);
    assert_eq!(
        name_of(cx, "ai-queue-heading"),
        "Waiting until you answer Quill"
    );
    std::thread::sleep(Duration::from_millis(800));
    draw(cx);
    assert_eq!(prompts(&root), ["needs-approval"]);
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "the queued prompt went after the answer", |_| {
        prompts(&root).len() == 2
    });
    assert_eq!(prompts(&root)[1], "after");

    until(cx, 10, "ready", |cx| {
        status(cx).contains("is ready for your next message")
    });
    prompt(cx, "hold");
    until(cx, 10, "the turn works", |cx| {
        name_of(cx, "ai-send") == "Queue"
    });
    enter_text(cx, "later");
    // Escape with the focus in the composer stops the turn; the queue pauses.
    cx.simulate_keystrokes("escape");
    until(cx, 10, "the turn is stopped", |_| {
        host(&root)
            .snapshot(&id)
            .is_ok_and(|s| s.last_stop_reason.as_deref() == Some("cancelled"))
    });
    until(cx, 10, "paused", |cx| {
        name_of(cx, "ai-queue-heading") == "Paused after Stop"
    });
    std::thread::sleep(Duration::from_millis(800));
    draw(cx);
    assert_eq!(prompts(&root).last().map(String::as_str), Some("hold"));
    assert!(!prompts(&root).contains(&"later".to_owned()));
    click(cx, "ai-queue-resume");
    until(cx, 10, "sent after Resume", |_| {
        prompts(&root).last().map(String::as_str) == Some("later")
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-29 (behaviour 55): Escape closes the switcher first, then the tell-why field;
/// on a session that needs approval it stops nothing; it stops a working turn; with an empty
/// field it removes the newest chip; then it gives the focus to the editor with the window still
/// shown; ⇧Escape hides it.
#[gpui::test]
fn escape_rule_order(cx: &mut TestAppContext) {
    use ferris_idea_ui::tool_windows::ToolWindow;
    let (root, settings) = folders("ai-queue-escape", &queue_agent());
    let (bench, cx) = window(&root, &settings, cx);
    let chat_id = shown(&bench, cx);
    let id = start(&bench, cx, "q");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();

    click(cx, "ai-session-switcher");
    assert!(node(cx, "ai-popup").is_some());
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(node(cx, "ai-popup").is_none(), "1. the popup closes");
    assert_eq!(shown(&bench, cx), id);

    host(&root).prompt(&id, "needs-approval").unwrap();
    until(cx, 10, "the approval", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    click(cx, "ai-dont-allow-why-1");
    assert!(node(cx, "ai-dont-allow-reason").is_some());
    click(cx, "ai-question");
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(
        node(cx, "ai-dont-allow-reason").is_none(),
        "2. the inline step closes, wherever the focus is"
    );
    assert_eq!(pending(&root, &id), [1]);
    cx.simulate_keystrokes("escape");
    // Escape went past Stop to the last step: the editor has the focus.
    until(cx, 10, "the editor gets the focus", |cx| {
        !cx.update(|window, cx| chat.read(cx).focus(cx).is_focused(window))
    });
    assert_eq!(
        pending(&root, &id),
        [1],
        "a session waiting for you is not stopped"
    );
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "ready", |cx| {
        status(cx).contains("is ready for your next message")
    });

    prompt(cx, "hold");
    until(cx, 10, "the turn works", |cx| {
        name_of(cx, "ai-send") == "Queue"
    });
    cx.simulate_keystrokes("escape");
    until(cx, 10, "3. the turn is stopped", |_| {
        host(&root)
            .snapshot(&id)
            .is_ok_and(|s| s.last_stop_reason.as_deref() == Some("cancelled"))
    });

    // 4. In an empty composer, the newest chip goes.
    chat.update_in(cx, |v, window, cx| {
        v.show_session(&chat_id, Some(window), cx);
        v.attach(
            ferris_idea_ai::Attachment {
                label: "src/parser.rs".into(),
                language: "rust".into(),
                code: "pub fn parse() {}\n".into(),
                ..Default::default()
            },
            cx,
        );
    });
    click(cx, "ai-question");
    assert_eq!(chat.read_with(cx, |v, _| v.chips().len()), 1);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(chat.read_with(cx, |v, _| v.chips().is_empty()));

    // 5. The editor gets the focus; the window stays. ⇧Escape hides it.
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(!cx.update(|window, cx| chat.read(cx).focus(cx).is_focused(window)));
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::AiChat)));
    click(cx, "ai-question");
    cx.simulate_keystrokes("shift-escape");
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::AiChat)));
    host(&root).stop(&id).ok();
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0363` AK-16 in the window (behaviours 27, 52): Don't allow, tell why… answers at once;
/// the reason goes to the head of the queue, before what was queued, and is the agent's next
/// prompt.
#[gpui::test]
fn dont_allow_tell_why_sends_reason(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-queue-reason", &queue_agent());
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "q");
    host(&root).prompt(&id, "needs-approval").unwrap();
    until(cx, 10, "the approval", |cx| {
        node(cx, "ai-allow-1").is_some()
    });
    enter_text(cx, "afterwards");
    click(cx, "ai-dont-allow-why-1");
    cx.simulate_input("only the unit tests");
    cx.simulate_keystrokes("enter");
    draw(cx);
    until(cx, 10, "the rejection is answered at once", |_| {
        pending(&root, &id).is_empty()
    });
    until(cx, 15, "the reason, then the queued prompt", |_| {
        prompts(&root).len() == 3
    });
    assert_eq!(
        prompts(&root),
        [
            "needs-approval",
            "I did not allow your last request. My reason: only the unit tests",
            "afterwards"
        ]
    );
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-8, behaviours 16–18 and 21: while the chat is shown, two agent sessions with a
/// request each are counted in the header and on the stripe button, the banner names the oldest by
/// its sentence and "1 more"; nothing moves the focus; F2 in the window shows the oldest with its
/// dock, F2 again the other, ⇧F2 back; F2 in the editor is not taken; once decided, count, badge
/// and banner leave.
#[gpui::test]
fn needs_you_count_banner_and_f2(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-needs-you", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let first = start(&bench, cx, "dock");
    let second = start(&bench, cx, "dock");
    assert_ne!(first, second);
    let chat_id = show_chat(&bench, cx);
    assert!(
        node(cx, "ai-needs-you-banner").is_none(),
        "nothing needs you yet"
    );
    assert!(node(cx, "stripe-badge-ai_chat").is_none());
    click(cx, "ai-question");
    host(&root).prompt(&first, "command").unwrap();
    until(cx, 10, "the first needs you", |cx| {
        node(cx, "ai-needs-you-banner").is_some()
    });
    std::thread::sleep(Duration::from_millis(1100));
    host(&root).prompt(&second, "command").unwrap();
    until(cx, 10, "both need you", |cx| {
        name_of(cx, "ai-needs-count") == "2 sessions need you"
    });
    let banner = name_of(cx, "ai-needs-you-banner");
    assert!(
        banner.starts_with("Dock") && banner.ends_with(" · 1 more"),
        "{banner}"
    );
    assert_eq!(
        name_of(cx, "stripe-badge-ai_chat"),
        "AI Chat — 2 sessions need you"
    );
    assert_eq!(shown(&bench, cx), chat_id, "the chat stays shown");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert!(
        cx.update(|window, cx| chat.read(cx).focus(cx).is_focused(window)),
        "the requests did not move the focus"
    );
    cx.simulate_keystrokes("f2");
    draw(cx);
    assert_eq!(shown(&bench, cx), first, "F2 shows the oldest");
    assert!(node(cx, "ai-dont-allow-1").is_some(), "its dock is shown");
    let banner = name_of(cx, "ai-needs-you-banner");
    assert!(
        !banner.contains("more"),
        "the shown session's own request is not in the banner: {banner}"
    );
    cx.simulate_keystrokes("f2");
    draw(cx);
    assert_eq!(shown(&bench, cx), second, "F2 again shows the other");
    cx.simulate_keystrokes("shift-f2");
    draw(cx);
    assert_eq!(shown(&bench, cx), first, "⇧F2 goes back");

    // F2 in the editor keeps its meaning.
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("src/parser.rs"), window, cx)
    });
    draw(cx);
    cx.simulate_keystrokes("f2");
    draw(cx);
    assert_eq!(shown(&bench, cx), first, "F2 in the editor is not taken");
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    assert!(cx.update(|window, cx| editor.read(cx).focus().is_focused(window)));

    for id in [&first, &second] {
        chat.update_in(cx, |v, window, cx| v.show_session(id, Some(window), cx));
        draw(cx);
        click(cx, "ai-dont-allow-1");
    }
    until(cx, 10, "the count leaves", |cx| {
        node(cx, "ai-needs-count").is_none()
            && node(cx, "stripe-badge-ai_chat").is_none()
            && node(cx, "ai-needs-you-banner").is_none()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-9 and AK-10, behaviours 19 and 20: with the window hidden and the project
/// window not focused, a new request shows "1 session needs you" in the status bar and posts one
/// notification named after the session, with no action; a click on the entry opens the window
/// on that session; the decided request withdraws the notification and the entry.
#[gpui::test]
fn status_bar_entry_while_hidden(cx: &mut TestAppContext) {
    use ferris_idea_core::ai_notify::Recording;
    let (root, settings) = folders("ai-needs-you-hidden", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    let recording = std::sync::Arc::new(Recording::default());
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    chat.update(cx, |v, _| {
        v.set_notifier(recording.clone());
        v.set_ide_focused(false);
    });
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    assert!(node(cx, "ai-needs-you-widget").is_none());
    host(&root).prompt(&id, "command").unwrap();
    until(cx, 10, "the status bar entry", |cx| {
        node(cx, "ai-needs-you-widget").is_some()
    });
    assert_eq!(name_of(cx, "ai-needs-you-widget"), "1 session needs you");
    let shown_now = recording.shown();
    assert_eq!(shown_now.len(), 1, "{shown_now:?}");
    assert_eq!(shown_now[0].session, id);
    assert!(shown_now[0].title.starts_with("Dock"), "{shown_now:?}");
    assert!(
        shown_now[0].body.contains("approval") || shown_now[0].body.contains("run"),
        "{shown_now:?}"
    );
    click(cx, "ai-needs-you-widget");
    assert!(bench.read_with(cx, |b, _| b.ai_chat_view().is_some()));
    assert_eq!(shown(&bench, cx), id);
    assert!(
        node(cx, "ai-needs-you-widget").is_none(),
        "the window is shown"
    );
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "the notification is withdrawn", |_| {
        recording.shown().is_empty()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0388` behaviour 39 (P2): Settings › AI Sessions › "Notify when a session needs me" takes
/// effect without a restart: off, a request posts nothing; on, the next one posts one notification.
#[gpui::test]
fn the_notice_settings_take_effect(cx: &mut TestAppContext) {
    use ferris_idea_core::ai_notify::Recording;
    let (root, settings) = folders("ai-notice-settings", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let set = |cx: &mut VisualTestContext, needs_me: bool, turn_end: bool| {
        cx.update(|_, cx| {
            let s = &mut cx.global_mut::<CurrentIdeSettings>().0.ai.sessions;
            (s.notify_needs_me, s.notify_turn_end) = (needs_me, turn_end);
        });
    };
    set(cx, false, false);
    let id = start(&bench, cx, "dock");
    let recording = std::sync::Arc::new(Recording::default());
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    chat.update(cx, |v, _| {
        v.set_notifier(recording.clone());
        v.set_ide_focused(false);
    });
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    host(&root).prompt(&id, "command").unwrap();
    // The entry and the notification come from the same look at the sessions.
    until(cx, 10, "the status bar entry", |cx| {
        node(cx, "ai-needs-you-widget").is_some()
    });
    assert!(recording.shown().is_empty(), "off: {:?}", recording.shown());
    click(cx, "ai-needs-you-widget");
    click(cx, "ai-dont-allow-1");
    until(cx, 10, "the request is decided", |_| {
        pending(&root, &id).is_empty()
    });
    // The refused turn still runs until the agent ends it; a prompt before that is refused.
    until(cx, 10, "the refused turn ends", |cx| {
        status(cx).contains("is ready for your next message")
    });
    assert!(recording.shown().is_empty(), "off: {:?}", recording.shown());
    // The session's next request, with the setting on.
    set(cx, true, false);
    host(&root).prompt(&id, "command").unwrap();
    until(cx, 10, "on: one notification", |_| {
        recording.shown().len() == 1
    });
    assert_eq!(recording.shown()[0].session, id);
    close_and_clean(cx, &root);
}

/// `SPEC-0388` behaviour 39: "Notify when a turn ends" takes effect without a restart: off, a turn
/// that ends posts nothing; on, the next one posts one notification, which stays while the project
/// window has no focus and goes when the person is back.
#[gpui::test]
fn the_turn_end_notice_follows_its_setting(cx: &mut TestAppContext) {
    use ferris_idea_core::ai_notify::Recording;
    let (root, settings) = folders("ai-turn-end-notice", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let set = |cx: &mut VisualTestContext, turn_end: bool| {
        cx.update(|_, cx| {
            let s = &mut cx.global_mut::<CurrentIdeSettings>().0.ai.sessions;
            (s.notify_needs_me, s.notify_turn_end) = (true, turn_end);
        });
    };
    set(cx, false);
    let id = start(&bench, cx, "dock");
    let recording = std::sync::Arc::new(Recording::default());
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    chat.update(cx, |v, _| {
        v.set_notifier(recording.clone());
        v.set_ide_focused(false);
    });
    let turns = |cx: &mut VisualTestContext| {
        chat.read_with(cx, |v, _| {
            let s = v.sessions().iter().find(|s| s.id == id);
            s.map_or(0, |s| s.turns)
        })
    };
    let before = turns(cx);
    host(&root).prompt(&id, "hello").unwrap();
    until(cx, 10, "the first turn ends", |cx| turns(cx) > before);
    assert!(recording.shown().is_empty(), "off: {:?}", recording.shown());

    set(cx, true);
    let before = turns(cx);
    host(&root).prompt(&id, "hello again").unwrap();
    until(cx, 10, "the second turn ends", |cx| turns(cx) > before);
    let told = recording.shown();
    assert_eq!(told.len(), 1, "on: {told:?}");
    assert_eq!(told[0].session, id);
    // Further looks leave it: nobody has seen the turn yet.
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_secs(1));
        draw(cx);
    }
    assert_eq!(recording.shown().len(), 1, "the notice stays");
    chat.update(cx, |v, _| v.set_ide_focused(true));
    until(cx, 10, "the person is back", |_| {
        recording.shown().is_empty()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-31 and AK-32, behaviours 59–61 and 65: "Open inbox (N)" in the switcher opens
/// the inbox over the editor area; a session's request is in Decide now, cannot be dismissed and
/// carries no Allow; Enter opens it in the AI Chat window; Escape closes the inbox.
#[gpui::test]
fn inbox_lists_and_opens(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-inbox", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    show_chat(&bench, cx);
    host(&root).prompt(&id, "command").unwrap();
    until(cx, 10, "the session needs you", |cx| {
        node(cx, "ai-needs-you-banner").is_some()
    });
    click(cx, "ai-session-switcher");
    until(cx, 10, "the switcher counts the inbox", |cx| {
        name_of(cx, "ai-switcher-inbox") == "Open inbox (1)"
    });
    click(cx, "ai-switcher-inbox");
    let row = format!("inbox-row-session:{id}");
    until(cx, 10, "the inbox lists the request", |cx| {
        node(cx, &row).is_some()
    });
    assert_eq!(name_of(cx, "inbox-group-decide_now"), "Decide now (1)");
    assert!(
        name_of(cx, &row).starts_with("Dock"),
        "{}",
        name_of(cx, &row)
    );
    assert!(node(cx, &format!("inbox-dismiss-session:{id}")).is_none());
    assert!(
        !all_names(cx).lines().any(|n| n.starts_with("Allow")),
        "no Allow in the inbox"
    );
    let inbox = bench.read_with(cx, |b, _| b.inbox_view()).unwrap();
    inbox.update(cx, |v, cx| v.dismiss_item(&format!("session:{id}"), cx));
    draw(cx);
    assert!(node(cx, &row).is_some(), "Decide now cannot be dismissed");
    // Keys: the first row is the group's heading, the second the request.
    cx.update(|window, cx| window.focus(&inbox.read(cx).focus(), cx));
    cx.simulate_keystrokes("down enter");
    draw(cx);
    assert_eq!(shown(&bench, cx), id, "Enter shows the session");
    assert!(node(cx, "ai-dont-allow-1").is_some());
    cx.update(|window, cx| window.focus(&inbox.read(cx).focus(), cx));
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(bench.read_with(cx, |b, _| b.inbox_view().is_none()));
    click(cx, "ai-dont-allow-1");
    close_and_clean(cx, &root);
}

/// The keyboard approval setting in effect (Settings writes it the same way).
fn set_keyboard(cx: &mut VisualTestContext, k: ferris_idea_core::KeyboardApproval) {
    cx.update(|_, cx| {
        cx.global_mut::<CurrentIdeSettings>()
            .0
            .ai
            .sessions
            .keyboard_approval = k
    });
    draw(cx);
}

/// Asks the dock agent for its command and answers the Allow once's test id, focused.
fn command_request(
    bench: &Bench,
    root: &Path,
    id: &str,
    cx: &mut VisualTestContext,
) -> (String, u64) {
    until(cx, 10, "the agent is ready", |_| {
        host(root)
            .snapshot(id)
            .is_ok_and(|s| s.pending_approvals.is_empty())
            && host(root).prompt(id, "command").is_ok()
    });
    until(cx, 10, "the command request", |_| {
        !pending(root, id).is_empty()
    });
    let n = pending(root, id)[0];
    let allow = format!("ai-allow-{n}");
    until(cx, 10, "Allow once is drawn", |cx| {
        node(cx, &allow).is_some()
    });
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let focused = chat.update_in(cx, |v, window, cx| {
        v.focus_trust_control(&allow, window, cx)
    });
    assert!(focused, "{allow} takes the focus");
    draw(cx);
    (allow, n)
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    draw(cx);
}

/// `SPEC-0363` AK-19: under Pointer only Space and Enter on Allow once do nothing and say why;
/// under Space twice a Space within the first second, Enter, key repeat and the UI driver's
/// Space do nothing, a real Space arms, Escape disarms, a second Space within 2 s allows; under
/// System check Space opens the (scripted) presence check naming the action, and only a confirmed
/// check allows — a refused and a cancelled one do not.
#[gpui::test]
fn keyboard_approval_settings(cx: &mut TestAppContext) {
    use ferris_idea_ai::presence_check::{PresenceOutcome, ScriptedPresenceCheck};
    use ferris_idea_core::KeyboardApproval;
    let (root, settings) = folders("ai-dock-keys", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");

    // Pointer only (the default).
    let (allow, n) = command_request(&bench, &root, &id, cx);
    pass(cx, 1100);
    for k in ["space", "space", "enter"] {
        press(cx, k);
    }
    assert_eq!(pending(&root, &id), [n]);
    assert_eq!(
        name_of(cx, "ai-dock-note"),
        "Allow needs a click. Keys cannot approve in this setting."
    );
    assert_eq!(
        name_of(cx, "ai-allow-hint"),
        "Only you can approve: click to allow."
    );

    // Space twice.
    set_keyboard(cx, KeyboardApproval::SpaceTwice);
    assert_eq!(
        name_of(cx, "ai-allow-hint"),
        "Only you can approve: click, or press Space twice."
    );
    assert!(name_of(cx, &allow).contains("press Space twice"));
    press(cx, "enter");
    assert!(name_of(cx, "ai-dock-note").contains("Enter never approves"));
    // The UI driver's keys are synthesised: refused however often (SPEC-0319 v13).
    for _ in 0..2 {
        semantics::synthesizing(|| cx.simulate_keystrokes("space"));
        draw(cx);
    }
    assert!(name_of(cx, "ai-dock-note").contains("sent by a program"));
    // Key repeat never counts.
    for _ in 0..2 {
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("space").unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
        draw(cx);
    }
    assert_eq!(pending(&root, &id), [n]);
    press(cx, "space");
    assert!(name_of(cx, "ai-dock-note").contains("Press Space again"));
    press(cx, "escape");
    assert_eq!(pending(&root, &id), [n], "Escape disarms");
    press(cx, "space");
    pass(cx, 2000);
    press(cx, "space");
    assert_eq!(pending(&root, &id), [n], "after 2 s Space arms again");
    press(cx, "escape");
    press(cx, "space");
    press(cx, "space");
    until(cx, 10, "the request is allowed by Space twice", |_| {
        pending(&root, &id).is_empty()
    });
    assert!(transcript_has(cx, "You allowed once: rm -r target"));

    // A Space within the first second after the request appeared does nothing.
    let (_, n) = command_request(&bench, &root, &id, cx);
    press(cx, "space");
    assert!(name_of(cx, "ai-dock-note").contains("not active yet"));
    press(cx, "space");
    assert_eq!(pending(&root, &id), [n]);
    click(cx, &format!("ai-dont-allow-{n}"));

    // System check through the platform port: refused, cancelled, then confirmed.
    let check = std::sync::Arc::new(ScriptedPresenceCheck::new([
        PresenceOutcome::Refused,
        PresenceOutcome::Cancelled,
        PresenceOutcome::Confirmed,
    ]));
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let port = check.clone();
    chat.update(cx, |v, _| v.set_presence_check(port));
    set_keyboard(cx, KeyboardApproval::SystemCheck);
    let (_, n) = command_request(&bench, &root, &id, cx);
    pass(cx, 1100);
    press(cx, "space");
    until(cx, 10, "the refused check", |cx| {
        name_of(cx, "ai-dock-note").contains("not passed")
    });
    assert_eq!(pending(&root, &id), [n]);
    press(cx, "space");
    until(cx, 10, "the cancelled check", |cx| {
        name_of(cx, "ai-dock-note").contains("cancelled")
    });
    assert_eq!(pending(&root, &id), [n]);
    press(cx, "space");
    until(cx, 10, "the confirmed check allows", |_| {
        pending(&root, &id).is_empty()
    });
    assert_eq!(
        check.asked(),
        vec!["Ferris IDEA: allow Dock to run rm -r target once"; 3]
    );
    close_and_clean(cx, &root);
}

/// The raw value of node `id`.
fn value_of(cx: &mut VisualTestContext, id: &str) -> Option<String> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))?
            .iter()
            .find(|n| n.test_id() == Some(id))
            .and_then(|n| n.raw_value().map(str::to_owned))
    })
}

const FULL_ACCESS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-full-access.sh"
);

/// Starts configured agent `id` that needs a sign-in, signs in and waits for the session.
fn start_signed_in(bench: &Bench, cx: &mut VisualTestContext, id: &str) -> String {
    click(cx, "ai-new");
    bench
        .read_with(cx, |b, cx| {
            b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
        })
        .unwrap()
        .update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    click(cx, &format!("ai-new-agent-{id}"));
    until(cx, 10, "the sign-in", |cx| {
        node(cx, "ai-sign-in-0").is_some()
    });
    armed(cx);
    click(cx, "ai-sign-in-0");
    until(cx, 10, "the session opens", |cx| {
        node(cx, "agents-mode").is_some() || node(cx, "agents-model").is_some()
    });
    shown(bench, cx)
}

/// `SPEC-0363` v1.8 AK-44: with the keyboard alone the Mode control is reached from the composer,
/// its list opened, moved in and left; a mode without questions shows its confirmation, whose
/// Switch no key presses; a mode that asks is switched to.
#[gpui::test]
fn the_mode_list_by_keyboard(cx: &mut TestAppContext) {
    let (root, settings) = folders(
        "ai-mode-keys",
        &format!(
            "[[agent]]\nid = \"codex\"\nname = \"Codex\"\ncommand = \"/bin/sh\"\nargs = [\"{FULL_ACCESS}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    let id = start_signed_in(&bench, cx, "codex");
    let asks = Some("Asks before changes (Default)");
    until(cx, 10, "the session starts in the safest mode", |cx| {
        value_of(cx, "agents-mode").as_deref() == asks
    });
    click(cx, "ai-question");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "agents-mode-0").is_some(), "Return opens the list");
    // From the mode in force down to Full Access, which asks first.
    press(cx, "down");
    press(cx, "enter");
    assert!(name_of(cx, "agents-mode-confirm").starts_with("Codex will change files and run"));
    // Tab goes round the button, the rows and Cancel; Switch is no stop.
    for _ in 0..5 {
        press(cx, "tab");
    }
    press(cx, "escape");
    assert!(node(cx, "agents-mode-confirm").is_none(), "one step back");
    assert!(node(cx, "agents-mode-0").is_some());
    press(cx, "escape");
    assert!(node(cx, "agents-mode-0").is_none());
    press(cx, "space");
    press(cx, "down");
    press(cx, "space");
    assert!(node(cx, "agents-mode-switch").is_some());
    press(cx, "enter");
    assert!(
        node(cx, "agents-mode-switch").is_none(),
        "Cancel has the focus"
    );
    assert_eq!(
        host(&root).snapshot(&id).unwrap().current_mode.as_deref(),
        Some("auto"),
        "no key switched"
    );
    // The first row again: Read only.
    press(cx, "enter");
    until(cx, 10, "the chosen mode is reported", |cx| {
        value_of(cx, "agents-mode").as_deref() == Some("Read only")
    });
    assert!(node(cx, "agents-mode-0").is_none(), "the list closes");
    press(cx, "shift-tab");
    cx.simulate_input("typed");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(chat.read_with(cx, |v, cx| v.question(cx)), "typed");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-46: an agent's message is drawn without its Markdown marks; its web link is no link
/// and its code block has no button. AK-45: a shortened text opens and closes by keys alone.
#[gpui::test]
fn an_agents_markdown_is_drawn(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-agent-markdown", &agent("codex", "Codex"));
    let (bench, cx) = window(&root, &settings, cx);
    start(&bench, cx, "codex");
    prompt(cx, "markdown");
    let shown =
        "Result\nIt is done, see docs (https://example.com):\n• first\n• second\nfn main() {}";
    until(cx, 10, "the message is drawn formatted", |cx| {
        named(cx, "agents-entry-").iter().any(|(_, n)| n == shown)
    });
    assert_eq!(named(cx, "ai-agent-code").len(), 1);
    for id in ["ai-link-", "ai-code-"] {
        assert_eq!(named(cx, id), [], "nothing to press");
    }

    prompt(cx, "long");
    until(cx, 10, "the long answer is shortened", |cx| {
        !named(cx, "agents-details-").is_empty()
    });
    let toggle = named(cx, "agents-details-")[0].0.clone();
    let entry = toggle.replace("agents-details-", "agents-entry-");
    until(cx, 10, "the turn ends", |cx| {
        status(cx).contains("is ready for your next message")
    });
    click(cx, "ai-question");
    press(cx, "shift-tab");
    press(cx, "enter");
    assert!(name_of(cx, &entry).ends_with("line 40 of the answer"));
    press(cx, "enter");
    assert!(name_of(cx, &entry).ends_with(" …"));
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-45: how the agent was started is one closed row; it opens and closes by click, and
/// by keys alone from the message field and back to it.
#[gpui::test]
fn start_details_by_mouse_and_by_keyboard(cx: &mut TestAppContext) {
    let (root, settings) = folders(
        "ai-start-details",
        &format!(
            "[[agent]]\nid = \"codex\"\nname = \"Codex\"\ncommand = \"/bin/sh\"\nargs = [\"{FULL_ACCESS}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    start_signed_in(&bench, cx, "codex");
    let rows = named(cx, "ai-start-");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].1, "▸ Start details");
    let lines = named(cx, "agents-entry-");
    assert!(
        lines
            .iter()
            .all(|(_, l)| !l.contains("inside the sandbox") && l != "session open"),
        "{lines:?}"
    );
    let (row, _) = rows[0].clone();
    let text = row.replace("ai-start-", "ai-start-text-");
    click(cx, &row);
    let said = name_of(cx, &text);
    assert!(
        said.contains("inside the sandbox") && said.ends_with("session open"),
        "{said}"
    );
    click(cx, &row);
    assert!(node(cx, &text).is_none(), "closed by click");

    click(cx, "ai-question");
    // The newest row that opens is the sign-in's error; Home is the first one.
    press(cx, "shift-tab");
    press(cx, "home");
    press(cx, "enter");
    assert!(node(cx, &text).is_some(), "Return opens the row");
    press(cx, "space");
    assert!(node(cx, &text).is_none(), "Space closes it");
    // ⇧Tab goes on round the header's ⋯, + and switcher, then Model and Mode (AK-48, AK-50).
    for _ in 0..5 {
        press(cx, "shift-tab");
    }
    press(cx, "enter");
    assert!(node(cx, "agents-mode-0").is_some(), "Mode is next");
    press(cx, "escape");
    press(cx, "shift-tab");
    press(cx, "shift-tab");
    press(cx, "tab");
    cx.simulate_input("typed");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(chat.read_with(cx, |v, cx| v.question(cx)), "typed");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-22: the Mode list shows our labels with the agent's names; Full Access asks
/// first, naming the project folder; the UI driver cannot press Switch; the person's click
/// switches, the toolbar and the status line say "no questions"; a new session of the same agent
/// starts in the safest mode again.
#[gpui::test]
fn no_questions_lasts_for_the_session(cx: &mut TestAppContext) {
    use ferris_idea_uidriver::security::{Actor, Grants, authorize};
    let (root, settings) = folders(
        "ai-no-questions",
        &format!(
            "[[agent]]\nid = \"codex\"\nname = \"Codex\"\ncommand = \"/bin/sh\"\nargs = [\"{FULL_ACCESS}\"]\n"
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    let first = start_signed_in(&bench, cx, "codex");
    until(cx, 10, "the session starts in the safest mode", |cx| {
        value_of(cx, "agents-mode").as_deref() == Some("Asks before changes (Default)")
    });
    click(cx, "agents-mode");
    assert_eq!(name_of(cx, "agents-mode-0"), "Read only");
    assert_eq!(
        name_of(cx, "agents-mode-1"),
        "Asks before changes (Default)"
    );
    assert_eq!(
        name_of(cx, "agents-mode-2"),
        "⚠ Edits and commands without asking (Full Access) — no questions"
    );
    click(cx, "agents-mode-2");
    let confirm = name_of(cx, "agents-mode-confirm");
    assert!(
        confirm.starts_with("Codex will change files and run commands in ")
            && confirm
                .ends_with(" without asking you, until you switch back or this session ends."),
        "{confirm}"
    );
    assert_eq!(
        value_of(cx, "agents-mode").as_deref(),
        Some("Asks before changes (Default)"),
        "nothing switches before Switch"
    );
    let refused = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let n = tree
            .iter()
            .find(|n| n.test_id() == Some("agents-mode-switch"))
            .unwrap()
            .clone();
        let click: ferris_idea_uidriver::action::Action =
            serde_json::from_value(serde_json::json!({"action": "click"})).unwrap();
        let driver = Actor::External {
            client: "test".into(),
            session: "s".into(),
        };
        authorize(
            &driver,
            &click,
            Some(&n),
            &[],
            &Grants::of(&["ui", "agents"]),
        )
        .map_err(|e| e.code)
    });
    assert_eq!(
        refused,
        Err(ferris_idea_uidriver::error::ErrorCode::Reserved)
    );
    click(cx, "agents-mode-switch");
    until(cx, 10, "the session runs without questions", |cx| {
        value_of(cx, "agents-mode").as_deref()
            == Some("Edits and commands without asking (Full Access) — no questions")
    });
    assert_eq!(name_of(cx, "agents-mode"), "Mode of the agent");
    assert!(
        status(cx).starts_with("Codex · no questions · "),
        "{}",
        status(cx)
    );

    // A new session of the same agent starts in the safest mode again.
    let second = start_signed_in(&bench, cx, "codex");
    assert_ne!(first, second);
    until(cx, 10, "the new session starts in the safest mode", |cx| {
        value_of(cx, "agents-mode").as_deref() == Some("Asks before changes (Default)")
    });
    assert!(!status(cx).contains("no questions"));
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-23 (agent part): an agent with a model list shows it as a list and a choice
/// switches the model; an agent without one shows "Model: set by Codex ⓘ" whose explanation
/// names `~/.codex/config.toml` with Open Codex settings and Copy path.
#[gpui::test]
fn model_pickers(cx: &mut TestAppContext) {
    let v3 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/fake-acp-agent-v3.sh"
    );
    let (root, settings) = folders(
        "ai-model-pickers",
        &format!(
            "[[agent]]\nid = \"v3\"\ncommand = \"/bin/sh\"\nargs = [\"{v3}\"]\n{}",
            agent("codex", "Codex")
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    start_signed_in(&bench, cx, "v3");
    until(cx, 10, "the model control", |cx| {
        node(cx, "agents-model").is_some()
    });
    assert_eq!(
        value_of(cx, "agents-model").as_deref(),
        Some("Model: Small")
    );
    click(cx, "agents-model");
    assert_eq!(name_of(cx, "agents-model-0"), "Small");
    assert_eq!(name_of(cx, "agents-model-1"), "Large");
    click(cx, "agents-model-1");
    until(cx, 10, "the agent reports the model", |cx| {
        value_of(cx, "agents-model").as_deref() == Some("Model: Large")
    });
    assert!(node(cx, "agents-model-0").is_none(), "the list closes");

    start(&bench, cx, "codex");
    assert!(node(cx, "agents-model").is_none());
    assert_eq!(name_of(cx, "agents-model-chosen"), "Model: set by Codex ⓘ");
    assert!(node(cx, "agents-model-help").is_none());
    click(cx, "agents-model-chosen");
    let help = name_of(cx, "agents-model-help");
    assert!(
        help.contains("Codex does not offer a model choice")
            && help.contains("~/.codex/config.toml")
            && help.contains("applies to the next session"),
        "{help}"
    );
    assert_eq!(
        name_of(cx, "agents-model-open-settings"),
        "Open Codex settings"
    );
    assert!(node(cx, "agents-model-copy-path").is_some());
    close_and_clean(cx, &root);
}

/// ⇧Tab from the Model control to the message field, over Mode where the session has one.
fn to_field(cx: &mut VisualTestContext) {
    if node(cx, "agents-mode").is_some() {
        press(cx, "shift-tab");
    }
    press(cx, "shift-tab");
}

/// `SPEC-0363` AK-47: the Model control by keys alone, from the composer and back: the list opened,
/// left, and used to change the model; the explanation of an agent that sets its model itself, its
/// buttons and its end. `model_pickers` does the same by mouse.
#[gpui::test]
fn the_model_control_by_keyboard(cx: &mut TestAppContext) {
    let v3 = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/fake-acp-agent-v3.sh"
    );
    let (root, settings) = folders(
        "ai-model-keys",
        &format!(
            "[[agent]]\nid = \"v3\"\ncommand = \"/bin/sh\"\nargs = [\"{v3}\"]\n{}",
            agent("codex", "Codex")
        ),
    );
    let (bench, cx) = window(&root, &settings, cx);
    start_signed_in(&bench, cx, "v3");
    let model = |cx: &mut VisualTestContext| value_of(cx, "agents-model").unwrap_or_default();
    until(cx, 10, "the model in force", |cx| {
        model(cx) == "Model: Small"
    });
    click(cx, "ai-question");
    if node(cx, "agents-mode").is_some() {
        press(cx, "tab");
    }
    press(cx, "tab");
    press(cx, "enter");
    assert!(
        node(cx, "agents-model-1").is_some(),
        "Return opens the list"
    );
    press(cx, "down");
    press(cx, "escape");
    assert!(node(cx, "agents-model-0").is_none(), "Escape closes it");
    assert_eq!(model(cx), "Model: Small", "and chooses nothing");
    press(cx, "space");
    press(cx, "down");
    press(cx, "enter");
    until(cx, 10, "the agent reports the model", |cx| {
        model(cx) == "Model: Large"
    });
    assert!(node(cx, "agents-model-0").is_none(), "the list closes");
    // Its focus is on the control: Return opens it again, on the model in force.
    press(cx, "down");
    press(cx, "up");
    press(cx, "enter");
    until(cx, 10, "the first model again", |cx| {
        model(cx) == "Model: Small"
    });
    to_field(cx);
    cx.simulate_input("typed");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    assert_eq!(chat.read_with(cx, |v, cx| v.question(cx)), "typed");

    start(&bench, cx, "codex");
    click(cx, "ai-question");
    if node(cx, "agents-mode").is_some() {
        press(cx, "tab");
    }
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "agents-model-help").is_some(), "Return explains");
    press(cx, "enter");
    assert!(node(cx, "agents-model-help").is_none(), "and closes it");
    press(cx, "down");
    press(cx, "down");
    press(cx, "enter");
    let copied = cx
        .read_from_clipboard()
        .and_then(|i| i.text())
        .unwrap_or_default();
    assert!(copied.ends_with("/.codex/config.toml"), "{copied}");
    press(cx, "escape");
    assert!(node(cx, "agents-model-help").is_none(), "Escape closes it");
    to_field(cx);
    cx.simulate_input("again");
    assert_eq!(chat.read_with(cx, |v, cx| v.question(cx)), "again");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-48: by keys alone an agent is started from +, prompted without a click and closed
/// from ⋯; the chat's Attach list opens, closes and chooses. By mouse alone the same start leaves
/// the keys in the message field.
#[gpui::test]
fn plus_and_more_by_keyboard(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-menu-keys", &agent("codex", "Codex"));
    let (bench, cx) = window(&root, &settings, cx);
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let question = |cx: &mut VisualTestContext| chat.read_with(cx, |v, cx| v.question(cx));
    click(cx, "ai-question");
    cx.simulate_input("not sent");
    // The chat's Attach is the stop before the field.
    press(cx, "shift-tab");
    press(cx, "enter");
    assert!(node(cx, "ai-add-file").is_some(), "Return opens Attach");
    press(cx, "down");
    press(cx, "escape");
    assert!(node(cx, "ai-add-file").is_none(), "Escape closes it");
    press(cx, "down");
    press(cx, "enter");
    assert!(node(cx, "ai-add-file").is_none(), "a choice closes it");
    cx.simulate_input("!");
    assert_eq!(question(cx), "not sent!");
    // + is the stop after it and the switcher (AK-50).
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "space");
    assert!(
        node(cx, "ai-new-agent-codex").is_some(),
        "Space opens the list"
    );
    press(cx, "escape");
    assert!(node(cx, "ai-new-chat").is_none());
    press(cx, "down");
    chat.read_with(cx, |v, _| v.agents_view())
        .unwrap()
        .update(cx, |v, cx| v.with_folders(Vec::new(), cx));
    draw(cx);
    let items: Vec<String> = named(cx, "ai-new-").into_iter().map(|n| n.0).collect();
    let at = items
        .iter()
        .filter(|id| *id != "ai-new-problem")
        .position(|id| id == "ai-new-agent-codex")
        .unwrap();
    for _ in 0..at {
        press(cx, "down");
    }
    semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    draw(cx);
    assert!(
        node(cx, "ai-new-agent-codex").is_some(),
        "a program's Return starts nothing"
    );
    press(cx, "enter");
    until(cx, 10, "the agent is ready", |cx| {
        status(cx).contains("is ready for your first message")
    });
    let first = shown(&bench, cx);
    cx.simulate_input("typed");
    assert_eq!(question(cx), "typed", "the keys are in the field");
    // Round to ⋯ and its Close session.
    for _ in 0..6 {
        if node(cx, "ai-more-close").is_some() {
            break;
        }
        press(cx, "tab");
        press(cx, "down");
        if node(cx, "ai-more-close").is_none() {
            press(cx, "escape");
        }
    }
    assert!(node(cx, "ai-more-close").is_some(), "⋯ opens by key");
    press(cx, "down");
    press(cx, "enter");
    until(cx, 10, "the session is closed", |_| {
        host(&root).snapshot(&first).map_or(true, |s| s.exited)
    });

    // The mouse alone, up to the typing.
    let second = start(&bench, cx, "codex");
    assert_ne!(first, second);
    cx.simulate_input("again");
    assert_eq!(question(cx), "again");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-49: the message field wraps, grows to its limit, then scrolls with the caret in
/// view, in a wide and in a narrow window; ↑, ↓ and a click reach the rows; ⇧Return and a paste make
/// lines and send nothing; Return sends the text as it was typed.
#[gpui::test]
fn the_message_field_wraps_and_grows(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-field-wraps", &queue_agent());
    let (bench, cx) = window(&root, &settings, cx);
    start(&bench, cx, "q");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let question = |cx: &mut VisualTestContext| chat.read_with(cx, |v, cx| v.question(cx));
    let height = |cx: &mut VisualTestContext| node(cx, "ai-question").unwrap().1.h;
    let view = |cx: &mut VisualTestContext| {
        draw(cx);
        chat.read_with(cx, |v, cx| v.message_view(cx)).unwrap()
    };
    click(cx, "ai-question");
    let one = height(cx);
    let line = ferris_idea_workbench::fonts::editor_line_height();
    let words = "word ".repeat(40);
    cx.simulate_input(&words);
    let wide = height(cx);
    assert!(wide > one + line * 0.9, "{one} {wide}");
    assert_eq!(question(cx), words, "wrapping writes nothing");
    let caret = view(cx).1;
    assert!(caret >= 1);

    // ↑ goes by rows within the one line; the first row's ↑ stays in the text.
    press(cx, "up");
    assert_eq!(view(cx).1, caret - 1);
    press(cx, "down");
    assert_eq!(view(cx).1, caret);
    // A click in the first row, then in the second.
    let (_, r) = node(cx, "ai-question").unwrap();
    for row in 0..2 {
        cx.simulate_click(
            point(px(r.x + 60.), px(r.y + (row as f32 + 0.5) * line)),
            Modifiers::none(),
        );
        assert_eq!(view(cx).1, row);
    }

    // ⇧Return breaks the line; a paste keeps its lines; past the limit the field scrolls.
    press(cx, "cmd-a");
    press(cx, "backspace");
    cx.simulate_input("ab");
    press(cx, "left");
    press(cx, "shift-enter");
    assert_eq!(question(cx), "a\nb");
    press(cx, "cmd-down");
    let pasted: String = (0..20).map(|n| format!("\nline {n}")).collect();
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(pasted.clone()));
    press(cx, "cmd-a");
    press(cx, "cmd-v");
    assert_eq!(question(cx), pasted);
    let limit = height(cx);
    assert!((limit - 8. * line).abs() < line, "{limit}");
    let (first, caret) = view(cx);
    assert!(first > 0, "it scrolled");
    assert_eq!(caret, 7, "the last row in view");
    for _ in 0..20 {
        press(cx, "up");
    }
    assert_eq!(view(cx), (0, 0), "↑ scrolls back");
    assert!(prompts(&root).is_empty(), "nothing was sent");

    // Narrow: more rows for the same text, the caret still in view.
    press(cx, "cmd-a");
    press(cx, "backspace");
    let words = "word ".repeat(12);
    cx.simulate_input(&words);
    let before = height(cx);
    let chat_width = node(cx, "ai-question").unwrap().1.w;
    cx.simulate_resize(gpui::size(px(560.), px(900.)));
    draw(cx);
    let narrow = node(cx, "ai-question").unwrap().1;
    assert!(narrow.w < chat_width, "{} {chat_width}", narrow.w);
    assert!(narrow.h > before, "{before} {}", narrow.h);
    assert!(view(cx).1 >= 1, "the caret is in view");
    assert_eq!(question(cx), words);
    press(cx, "enter");
    assert_eq!(question(cx), "", "Return sends");
    until(cx, 10, "the prompt arrives", |_| {
        prompts(&root).iter().any(|p| p.contains(words.trim()))
    });
    close_and_clean(cx, &root);
}

/// Tab from the message field to the session switcher, over Mode and Model where they are drawn.
fn to_switcher(cx: &mut VisualTestContext) {
    click(cx, "ai-question");
    for id in ["agents-mode", "agents-model", "agents-model-chosen"] {
        if node(cx, id).is_some() {
            press(cx, "tab");
        }
    }
    press(cx, "tab");
}

/// `SPEC-0363` AK-50: by keys alone the switcher is reached from the message field, opened, left,
/// filtered and used to show another session, whose message is then typed; its New agent session
/// goes on in +. By mouse alone the same choice leaves the keys in the message field.
#[gpui::test]
fn the_session_switcher_by_keyboard(cx: &mut TestAppContext) {
    let (root, settings) = folders(
        "ai-switcher-keys",
        &format!("{}{}", agent("codex", "Codex"), agent("gemini", "Gemini")),
    );
    let (bench, cx) = window(&root, &settings, cx);
    let codex = start(&bench, cx, "codex");
    let gemini = start(&bench, cx, "gemini");
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let question = |cx: &mut VisualTestContext| chat.read_with(cx, |v, cx| v.question(cx));
    to_switcher(cx);
    press(cx, "enter");
    let row = format!("ai-session-{codex}");
    assert!(node(cx, &row).is_some(), "Return opens the list");
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(node(cx, &row).is_some(), "the held Return chooses nothing");
    press(cx, "escape");
    assert!(node(cx, "ai-popup").is_none(), "Escape closes it");
    assert_eq!(shown(&bench, cx), gemini);
    press(cx, "down");
    cx.simulate_input("codex");
    press(cx, "enter");
    assert_eq!(shown(&bench, cx), codex, "Return shows the session");
    cx.simulate_input("typed");
    assert_eq!(question(cx), "typed", "the keys are in the field");

    to_switcher(cx);
    press(cx, "space");
    cx.simulate_input("zzz");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "ai-new-chat").is_some(), "New agent session is +");
    press(cx, "enter");
    assert!(node(cx, "ai-popup").is_none(), "its first item is chosen");
    assert_ne!(shown(&bench, cx), codex, "the new chat is shown");

    // The mouse alone, up to the typing.
    click(cx, "ai-session-switcher");
    click(cx, &format!("ai-session-{gemini}"));
    assert_eq!(shown(&bench, cx), gemini);
    cx.simulate_input("again");
    assert_eq!(question(cx), "again");
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-51: by keys alone Find Agents is opened from +, a program added and the dialog
/// closed; the Return that opened it, a held one and one a program sent add nothing.
/// `agents_are_found_started_prompted_approved_refused_and_undone` adds by mouse.
#[gpui::test]
fn find_agents_by_keyboard(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (root, settings) = folders("ai-find-keys", &agent("codex", "Codex"));
    let bin = root.parent().unwrap().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("gemini"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(bin.join("gemini"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let (bench, cx) = window(&root, &settings, cx);
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let configured = || std::fs::read_to_string(settings.join("agent-host.toml")).unwrap();
    let before = configured();
    to_switcher(cx);
    press(cx, "tab");
    press(cx, "enter");
    chat.read_with(cx, |v, _| v.agents_view())
        .unwrap()
        .update(cx, |v, cx| v.with_folders(vec![bin.clone()], cx));
    let items: Vec<String> = named(cx, "ai-new-").into_iter().map(|n| n.0).collect();
    for _ in 0..items.iter().position(|id| id == "ai-new-find").unwrap() {
        press(cx, "down");
    }
    press(cx, "enter");
    assert!(node(cx, "ai-find-add-gemini").is_some(), "the dialog opens");
    press(cx, "enter");
    press(cx, "tab");
    semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(configured(), before, "nothing is added yet");
    press(cx, "enter");
    assert!(configured().contains("id = \"gemini\""), "Return adds it");
    assert!(node(cx, "ai-find-add-gemini").is_none());
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "ai-find-agents").is_none(), "Close by key");
    cx.simulate_input("typed");
    assert_eq!(chat.read_with(cx, |v, cx| v.question(cx)), "typed");

    // Escape leads back to +.
    click(cx, "ai-new");
    click(cx, "ai-new-find");
    press(cx, "escape");
    assert!(node(cx, "ai-find-agents").is_none(), "Escape closes it");
    press(cx, "enter");
    assert!(node(cx, "ai-new-chat").is_some(), "+ has the keys");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// A program's keys `keys`, then the person's Return on the button they led to: it does nothing.
fn led_there(cx: &mut VisualTestContext, keys: &str, button: &str) {
    semantics::synthesizing(|| cx.simulate_keystrokes(keys));
    draw(cx);
    let on = crate::change_sets_window::keys_on(cx);
    assert_eq!(on.as_deref(), Some(button), "a program moves the focus");
    press(cx, "enter");
}

/// The window says why the person's key did nothing.
fn led_said(cx: &mut VisualTestContext) {
    let said = name_of(cx, "ai-led");
    assert!(said.contains("A program moved the focus"), "{said}");
}

/// `SPEC-0363` AK-57: a program opens Find Agents by key and moves the focus to Add; the person's Return,
/// meant for something else, adds nothing. After the person's own Tab it adds.
#[gpui::test]
fn a_program_does_not_lead_a_return_to_add(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (root, settings) = folders("ai-find-led", &agent("codex", "Codex"));
    let bin = root.parent().unwrap().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("gemini"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(bin.join("gemini"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let (bench, cx) = window(&root, &settings, cx);
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let configured = || std::fs::read_to_string(settings.join("agent-host.toml")).unwrap();
    let before = configured();
    to_switcher(cx);
    press(cx, "tab");
    press(cx, "enter");
    chat.read_with(cx, |v, _| v.agents_view())
        .unwrap()
        .update(cx, |v, cx| v.with_folders(vec![bin.clone()], cx));
    // An item of + that starts an agent, led to by a program, starts none either.
    let items: Vec<String> = named(cx, "ai-new-").into_iter().map(|n| n.0).collect();
    let at = |id: &str| items.iter().position(|i| i == id).unwrap();
    let (codex, find) = (at("ai-new-agent-codex"), at("ai-new-find"));
    led_there(cx, &vec!["down"; codex].join(" "), "ai-new-agent-codex");
    assert!(node(cx, "ai-new-agent-codex").is_some(), "the list stays");
    led_said(cx);
    press(cx, "escape");
    press(cx, "enter");
    for _ in 0..find {
        press(cx, "down");
    }
    press(cx, "enter");
    assert!(node(cx, "ai-find-add-gemini").is_some(), "the dialog opens");
    led_there(cx, "tab", "ai-find-add-gemini");
    assert_eq!(configured(), before, "nothing is added");
    led_said(cx);
    press(cx, "tab");
    assert!(node(cx, "ai-led").is_none(), "the line goes with the focus");
    press(cx, "shift-tab");
    press(cx, "enter");
    assert!(configured().contains("id = \"gemini\""), "Return adds it");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// `SPEC-0363` AK-57: where Space twice allows, a program that moved the focus to Allow once gets no
/// answer out of the person's Spaces.
#[gpui::test]
fn a_program_does_not_lead_a_space_to_allow(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-dock-led", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    set_keyboard(cx, ferris_idea_core::KeyboardApproval::SpaceTwice);
    let (allow, n) = command_request(&bench, &root, &id, cx);
    let button = Some(allow.as_str());
    semantics::synthesizing(|| cx.simulate_keystrokes("shift-tab tab"));
    draw(cx);
    let on = crate::change_sets_window::keys_on(cx);
    assert_eq!(on.as_deref(), button, "a program moves the focus");
    pass(cx, 1100);
    press(cx, "space");
    press(cx, "space");
    assert_eq!(pending(&root, &id), [n], "nothing is allowed");
    led_said(cx);
    press(cx, "shift-tab");
    press(cx, "tab");
    pass(cx, 1100);
    press(cx, "space");
    press(cx, "space");
    until(cx, 10, "the person's own way there allows", |_| {
        pending(&root, &id).is_empty()
    });
    close_and_clean(cx, &root);
}

/// `SPEC-0363` AK-53: while a request waits, Tab goes from the message field through Model, the
/// switcher, + and ⋯ to the request's buttons and back to the field; nothing on the way answers
/// it, and Allow once still needs what the settings say.
#[gpui::test]
fn tab_reaches_model_and_plus_while_a_request_waits(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-waiting-keys", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    let (_, n) = command_request(&bench, &root, &id, cx);
    pass(cx, 1100);
    click(cx, "ai-question");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "agents-model-help").is_some(), "Tab reaches Model");
    press(cx, "enter");
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "ai-new-chat").is_some(), "Tab reaches +");
    press(cx, "escape");
    press(cx, "tab");
    press(cx, "enter");
    assert!(node(cx, "ai-more-close").is_some(), "Tab reaches ⋯");
    press(cx, "escape");
    // On over the request's buttons, Allow once the last of them, to the field.
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let in_field = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| chat.read(cx).focus(cx).is_focused(window))
    };
    let mut buttons = 0;
    press(cx, "tab");
    while !in_field(cx) && buttons < 12 {
        buttons += 1;
        press(cx, "tab");
    }
    assert!(
        (2..12).contains(&buttons),
        "{buttons} buttons, then the field"
    );
    press(cx, "shift-tab");
    press(cx, "space");
    assert_eq!(
        name_of(cx, "ai-dock-note"),
        "Allow needs a click. Keys cannot approve in this setting."
    );
    press(cx, "tab");
    cx.simulate_input("typed");
    assert_eq!(chat.read_with(cx, |v, cx| v.question(cx)), "typed");
    assert_eq!(pending(&root, &id), [n], "still unanswered");
    close_and_clean(cx, &root);
}

/// `SPEC-0061` v33 AK-59: the header's buttons close the popup they opened, and a click on another
/// of them opens its own at once.
#[gpui::test]
fn the_header_buttons_close_their_popup(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-popup-buttons", &agent("one", "One"));
    let (_, cx) = window(&root, &settings, cx);
    let mut wrong = Vec::new();
    let buttons = ["ai-session-switcher", "ai-new", "ai-more"];
    for (i, button) in buttons.into_iter().enumerate() {
        for round in ["first", "second"] {
            click(cx, button);
            assert!(node(cx, "ai-popup").is_some(), "{button} opens, {round}");
            click(cx, button);
            if node(cx, "ai-popup").is_some() {
                wrong.push(format!("{button} did not close its popup, {round} time"));
                cx.simulate_keystrokes("escape");
            }
        }
        click(cx, button);
        let before = named(cx, "ai-");
        click(cx, buttons[(i + 1) % 3]);
        assert!(node(cx, "ai-popup").is_some(), "the next button's popup");
        assert_ne!(named(cx, "ai-"), before, "{button} gave way");
        cx.simulate_keystrokes("escape");
        assert!(node(cx, "ai-popup").is_none());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // No session was started that would have to be closed.
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
