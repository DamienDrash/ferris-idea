//! What is the person's stays the person's while a client operates the window, one case for each
//! kind (`SPEC-0319` v23 behaviour 56h, `SPEC-0363` behaviours 3, 29 and 30), and the person's own
//! keys, clicks, menus and dictation work as before. The calls come as in
//! `ui_driver_step_tests.rs`; what the person does is input without the driver's mark.

use std::os::unix::fs::PermissionsExt;

use ferris_idea_core::{KeyboardApproval, agent_host};
use ferris_idea_workbench::MenuPlace;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, ide_settings};
use ferris_idea_workbench::settings_model::Page;
use gpui::{Modifiers, point, px};

use super::step_tests::*;
use super::*;
use crate::ui_driver_window_tests::{WINDOWS, Window as Shown, project, pump, until, window};

/// "Approve with the keyboard" of the AI page and the guarded switch of Version Control.
const APPROVAL_ROW: usize = 17;
const GUARDED_ROW: usize = 4;

fn act(w: &mut Shown, settings: &std::path::Path, args: serde_json::Value) -> Result<(), String> {
    let job = send_call(settings, "ui_act", args);
    answer_of(w, job).map(|_| ())
}

fn press(w: &mut Shown, settings: &std::path::Path, keys: &str) -> Result<(), String> {
    act(w, settings, json!({"action": "press", "keys": keys}))
}

fn person_clicks(w: &mut Shown, id: &str) {
    let tree = tree_of(w);
    let node = tree.iter().find(|n| n.test_id() == Some(id));
    let r = node.and_then(|n| n.visible_bounds);
    let (x, y) = r.unwrap_or_else(|| panic!("{id} is in view")).centre();
    w.cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    w.cx.run_until_parked();
}

/// Waits until `id` is in view.
fn appears(w: &mut Shown, id: &str) {
    let end = Instant::now() + std::time::Duration::from_secs(60);
    while !shows(w, id) {
        if Instant::now() >= end {
            let tree = tree_of(w);
            let there = tree
                .iter()
                .filter_map(|n| Some((n.test_id()?, n.visible_bounds)));
            let there: Vec<_> = there.filter(|(t, _)| t[..3] == id[..3]).collect();
            panic!("{id} appears: {there:?}");
        }
        pump(w.cx);
    }
}

/// Presses `key` as a client with `rights` until it is refused; the keys never stand on something
/// it may not press itself, and stay where they were at the refusal.
fn led(w: &mut Shown, settings: &std::path::Path, key: &str, rights: &[&str]) -> String {
    for _ in 0..60 {
        let at = focus_of(w);
        let r = press(w, settings, key);
        let stands = stands_out_of_reach(&tree_of(w), &Grants::of(rights));
        assert_eq!(stands, None, "after {key} from {at}: {r:?}");
        if let Err(e) = r {
            assert_eq!(focus_of(w), at, "{e}");
            return e;
        }
    }
    panic!("{key} is never refused, last at {}", focus_of(w));
}

fn guarded(w: &mut Shown) -> bool {
    w.cx.update(|_, cx| ide_settings(cx).ssh.allow_own_proxy_command)
}

/// Behaviour 35: a call that arrives while Settings is open is refused.
#[test]
fn step_settings_takes_no_call_that_arrives_while_it_is_open() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let twice = format!("settings-ai-keyboard-{}", KeyboardApproval::SpaceTwice.id());
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-open", ALL, cx);
        for (page, row, id, keys) in [
            (Page::Ai, APPROVAL_ROW, twice.as_str(), "right right enter"),
            (Page::VersionControl, GUARDED_ROW, "settings-vcs-4", "space"),
        ] {
            open_settings(&mut w, page, row);
            // The person's keys roll the row into view.
            w.cx.simulate_keystrokes("up down");
            appears(&mut w, id);
            let bench = w.bench.clone();
            let at = bench.read_with(w.cx, |b, cx| {
                b.settings_dialog().map(|v| v.read(cx).selected())
            });
            assert_eq!(at, Some(row));
            pause_over(&mut w);
            let locator = format!("id={id}");
            for args in [
                json!({"action": "press", "keys": keys}),
                json!({"action": "press", "keys": keys, "locator": locator}),
                json!({"action": "click", "locator": locator}),
            ] {
                let e = act(&mut w, &settings, args).expect_err(id);
                assert!(e.contains("the Settings dialog is open"), "{e}");
                assert_eq!(approval(&mut w), KeyboardApproval::Pointer);
                assert!(!shows(&mut w, "settings-ai-approval-turn-on"));
                assert!(!guarded(&mut w));
            }
        }
        close(w);
    });
}

/// Behaviour 56h: a call that waited for a long time ends like a young one, and one for an entry
/// of Settings' page list does nothing on the page that opens.
#[test]
fn step_a_call_for_a_part_of_settings_ends_when_it_opens() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-late", &["ui"], cx);
        let args = json!({"action": "press", "keys": "right right enter", "locator": "id=settings-ai-keyboard-pointer", "timeout_ms": 90_000});
        let job = wait_for_call(&mut w, &settings, args);
        let end = Instant::now() + std::time::Duration::from_secs(32);
        while Instant::now() < end {
            pump(w.cx);
        }
        let at = point(px(700.), px(400.));
        w.cx.simulate_mouse_move(at, None, Modifiers::none());
        open_settings(&mut w, Page::Ai, APPROVAL_ROW);
        let e = answer_of(&mut w, job).expect_err("the call ends");
        assert!(e.contains("the Settings dialog opened"), "{e}");
        assert_eq!(approval(&mut w), KeyboardApproval::Pointer);
        assert!(!shows(&mut w, "settings-ai-approval-turn-on"));
        close(w);
    });
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-list", ALL, cx);
        let args = json!({"action": "press", "keys": "right down down down down space", "locator": "role=listitem[name=\"Version Control\"]", "timeout_ms": 20_000});
        let job = wait_for_call(&mut w, &settings, args);
        let page = json!({"command": "settings", "page": "keymap"});
        let second = send_call(&settings, "ui_command", page);
        let opened = answer_of(&mut w, second);
        assert!(opened.is_ok(), "{opened:?}");
        let e = answer_of(&mut w, job).expect_err("the call ends");
        assert!(e.contains("the Settings dialog opened"), "{e}");
        assert!(!guarded(&mut w));
        close(w);
    });
}

/// `SPEC-0363` behaviour 3: in a list the person opened with the pointer nothing has the focus; the
/// keys of a client choose nothing in it.
#[test]
fn step_a_list_opened_by_the_pointer_takes_no_lead() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for (find, key) in [(false, "tab"), (true, "down")] {
        fresh(|cx| {
            let (mut w, root, settings) = ai_chat(&format!("step-ptr-{key}"), "yes", cx);
            let config = || std::fs::read_to_string(settings.join("agent-host.toml")).unwrap();
            let before = config();
            person_clicks(&mut w, "ai-new");
            if find {
                person_clicks(&mut w, "ai-new-find");
            }
            pause_over(&mut w);
            for _ in 0..6 {
                if press(&mut w, &settings, key).is_err() {
                    break;
                }
            }
            w.cx.simulate_keystrokes("enter");
            for _ in 0..5 {
                pump(w.cx);
            }
            assert_eq!(config(), before, "no agent was added");
            assert!(agent_host::shared(&root).list().is_empty(), "none started");
            close(w);
        });
    }
}

/// Starts the configured agent as the person and returns its id.
fn start_agent(w: &mut Shown, root: &std::path::Path) -> String {
    person_clicks(w, "ai-new");
    person_clicks(w, "ai-new-agent-dock");
    let host = agent_host::shared(root);
    until(w.cx, "the agent runs", |_| !host.list().is_empty());
    host.list()[0].id.clone()
}

/// The request of the agent for a command, shown with Allow once.
fn asked(w: &mut Shown, root: &std::path::Path, agent: &str) -> u64 {
    let host = agent_host::shared(root);
    until(w.cx, "the prompt goes", |_| {
        host.prompt(agent, "command").is_ok()
    });
    let requests = requests(root, agent);
    until(w.cx, "the request", |_| !requests().is_empty());
    let n = requests()[0];
    appears(w, &format!("ai-allow-{n}"));
    n
}

fn requests(root: &std::path::Path, agent: &str) -> impl Fn() -> Vec<u64> {
    let (host, agent) = (agent_host::shared(root), agent.to_owned());
    move || {
        let s = host.snapshot(&agent).unwrap();
        s.pending_approvals.iter().map(|p| p.request).collect()
    }
}

fn stop_agents(root: &std::path::Path) {
    let host = agent_host::shared(root);
    for s in host.list() {
        let _ = host.stop(&s.id);
    }
}

/// Behaviour 35 and 56e: no input of a client answers a request, whatever "Approve with the
/// keyboard" says; the person's Space does where the person chose it.
#[test]
fn step_allow_once_is_the_persons_in_every_setting() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for k in KeyboardApproval::ALL {
        fresh(|cx| {
            let (mut w, root, settings) = ai_chat(&format!("step-allow-{}", k.id()), "yes", cx);
            w.cx.update(|_, cx| {
                let ide = &mut cx.global_mut::<CurrentIdeSettings>().0;
                ide.ai.sessions.keyboard_approval = k;
            });
            let agent = start_agent(&mut w, &root);
            let n = asked(&mut w, &root, &agent);
            let waits = requests(&root, &agent);
            pause_over(&mut w);
            let allow = format!("ai-allow-{n}");
            let bench = w.bench.clone();
            let chat = bench.read_with(w.cx, |b, _| b.ai_chat_view()).unwrap();
            for args in [
                json!({"action": "press", "keys": "space space"}),
                json!({"action": "press", "keys": "enter"}),
                json!({"action": "click", "locator": format!("id={allow}"), "force": true}),
            ] {
                // The person stands on it.
                chat.update_in(w.cx, |v, window, cx| {
                    assert!(v.focus_trust_control(&allow, window, cx))
                });
                let r = act(&mut w, &settings, args);
                assert!(r.is_err(), "{}: {r:?}", k.id());
                assert_eq!(waits(), [n], "{}", k.id());
                assert_eq!(focus_of(&mut w), allow, "the person's focus stays");
            }
            if k == KeyboardApproval::SpaceTwice {
                for _ in 0..12 {
                    pump(w.cx);
                    let _ = tree_of(&mut w);
                }
                w.cx.simulate_keystrokes("space space");
                until(w.cx, "the person allows it", |_| waits().is_empty());
            }
            stop_agents(&root);
            close(w);
        });
    }
}

/// Behaviour 56h: Tab of a client goes to no control of the person's: a sign-in, Allow once, the
/// start card and the question about a configuration. The person's Tab does.
#[test]
fn step_tab_of_a_client_ends_before_each_control_of_the_person() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    // A stand-in, so that the lists offer it on every computer.
    let programs = std::env::temp_dir().join(format!("step-programs-{}", std::process::id()));
    std::fs::create_dir_all(&programs).unwrap();
    let claude = programs.join("claude");
    let text = "#!/bin/sh\ncase \"$1\" in\n--version) echo '2.1.334 (Claude Code)';;\nauth) echo '{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"apiProvider\":\"firstParty\",\"subscriptionType\":\"max\"}';;\nesac\n";
    std::fs::write(&claude, text).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    #[cfg(debug_assertions)]
    ferris_idea_ai::subscription::use_test_programs(programs.canonicalize().unwrap());
    let claude = claude.canonicalize().unwrap();
    for kind in ["sign-in", "allow", "start", "configuration"] {
        fresh(|cx| {
            let signed = if kind == "sign-in" { "no" } else { "yes" };
            let (mut w, root, settings) = ai_chat(&format!("step-tab-{kind}"), signed, cx);
            let control = match kind {
                "sign-in" => {
                    start_agent(&mut w, &root);
                    "ai-sign-in-0".to_owned()
                }
                "allow" => {
                    let agent = start_agent(&mut w, &root);
                    format!("ai-allow-{}", asked(&mut w, &root, &agent))
                }
                "start" => {
                    person_clicks(&mut w, "ai-new");
                    person_clicks(&mut w, "ai-new-claude-code");
                    "agents-start-claude-code".to_owned()
                }
                _ => {
                    let own = r#"{"mcpServers":{"db":{"command":"node","args":["db.js"]}}}"#;
                    std::fs::write(root.join(".mcp.json"), own).unwrap();
                    w.cx.update(|_, cx| {
                        let ai = &mut cx.global_mut::<CurrentIdeSettings>().0.ai;
                        ai.subscription = "claude".into();
                        ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
                        ai.claude_program = claude.display().to_string();
                    });
                    person_clicks(&mut w, "ai-new");
                    person_clicks(&mut w, "ai-new-claude-plan");
                    "agents-claude-config-2".to_owned()
                }
            };
            appears(&mut w, &control);
            pause_over(&mut w);
            led(&mut w, &settings, "tab", ALL);
            let _ = press(&mut w, &settings, "shift-tab");
            assert_ne!(focus_of(&mut w), control, "{kind}");
            if kind == "sign-in" {
                // Tab leads nobody there; the focus comes with the view's own function.
                let bench = w.bench.clone();
                let chat = bench.read_with(w.cx, |b, _| b.ai_chat_view()).unwrap();
                chat.update_in(w.cx, |v, window, cx| {
                    assert!(v.focus_trust_control(&control, window, cx))
                });
                assert_eq!(focus_of(&mut w), control);
            } else {
                person_goes_to(&mut w, "tab", &control);
            }
            // The rule sees it there, for a client with every right.
            let stands = stands_out_of_reach(&tree_of(&mut w), &Grants::of(ALL));
            assert!(
                matches!(stands, Some(Stands::OnControl { right: None, .. })),
                "{kind}: {stands:?}"
            );
            stop_agents(&root);
            close(w);
        });
    }
}

/// The names of the entries of the open menu that the arrow keys stop on.
fn menu_stops(w: &mut Shown) -> Vec<String> {
    let tree = tree_of(w);
    (tree.iter())
        .filter(|n| n.role() == ferris_idea_uidriver::Role::MenuItem && n.enabled())
        .filter_map(|n| n.test_id()?.strip_prefix("menu-").map(str::to_owned))
        .collect()
}

/// Behaviour 56h: a client marks no item of a menu that it may not choose itself: the person's
/// alone, or in need of a right it lacks. With the right it marks it, and the person's keys go
/// everywhere.
#[test]
fn step_a_client_marks_no_menu_item_it_may_not_choose() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let lacks = &["ui"][..];
    for (i, (place, item, rights, refusal)) in [
        (MenuPlace::Terminal, "Explain with AI", ALL, "only the user"),
        (MenuPlace::Editor, "Paste", ALL, "only the user"),
        (MenuPlace::ProjectTree, "Delete…", lacks, "`write` right"),
        (MenuPlace::ProjectTree, "Delete…", ALL, ""),
    ]
    .into_iter()
    .enumerate()
    {
        fresh(|cx| {
            let (root, settings) = project(&format!("step-menu{i}"), true, rights);
            let mut w = window(&root, &settings, true, cx);
            w.cx.update(|_, cx| cx.global_mut::<CurrentIdeSettings>().0.ai.enabled = true);
            let file = root.join("src/main.rs");
            let bench = w.bench.clone();
            let at = point(px(300.), px(200.));
            bench.update_in(w.cx, |b, window, cx| {
                b.open_at(&file, None, None, window, cx);
                b.open_context_menu(place, Some(file.clone()), at, cx);
            });
            let stops = menu_stops(&mut w);
            let to = stops.iter().position(|s| s == item);
            let to = to.unwrap_or_else(|| panic!("{item} in {stops:?}"));
            for _ in 0..to {
                w.cx.simulate_keystrokes("down");
            }
            pause_over(&mut w);
            let r = press(&mut w, &settings, "down");
            let stands = stands_out_of_reach(&tree_of(&mut w), &Grants::of(rights));
            assert_eq!(stands, None, "{item}: {r:?}");
            let open = shows(&mut w, "context-menu");
            assert_eq!(open, refusal.is_empty(), "{item}: {r:?}");
            if refusal.is_empty() {
                r.expect(item);
            } else {
                let e = r.expect_err(item);
                assert!(
                    e.contains(refusal) && e.contains("the menu is closed"),
                    "{e}"
                );
                bench.update_in(w.cx, |b, _, cx| {
                    b.open_context_menu(place, Some(file.clone()), at, cx)
                });
                for _ in 0..=to {
                    w.cx.simulate_keystrokes("down");
                }
            }
            if item == "Delete…" {
                w.cx.simulate_keystrokes("enter");
                assert!(w.cx.pending_prompt().is_some(), "the person's Return asks");
                w.cx.simulate_prompt_answer("Cancel");
                w.cx.run_until_parked();
                assert!(file.exists());
            }
            close(w);
        });
    }
}

/// Behaviour 56f: Return of a client in a menu is judged by the item that is marked, wherever the
/// focus was as the menu opened and whoever marked it.
#[test]
fn step_return_of_a_client_in_a_menu_needs_what_the_marked_item_needs() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let lacks = &["ui"][..];
    for (i, (place, item, rights, refusal)) in [
        (MenuPlace::Terminal, "Explain with AI", ALL, "reserved"),
        (MenuPlace::Editor, "Paste", ALL, "reserved"),
        (MenuPlace::ProjectTree, "Open in Terminal", lacks, "`run`"),
        (MenuPlace::ProjectTree, "Delete…", lacks, "`write`"),
    ]
    .into_iter()
    .enumerate()
    {
        for in_tree in [false, true] {
            for person_marks in [true, false] {
                fresh(|cx| {
                    let what = format!("{item}, tree {in_tree}, by the person {person_marks}");
                    let tag = format!("step-return{i}-{in_tree}-{person_marks}");
                    let (root, settings) = project(&tag, true, rights);
                    let mut w = window(&root, &settings, true, cx);
                    w.cx.update(|_, cx| cx.global_mut::<CurrentIdeSettings>().0.ai.enabled = true);
                    let file = root.join("src/main.rs");
                    let bench = w.bench.clone();
                    bench.update_in(w.cx, |b, window, cx| {
                        b.open_at(&file, None, None, window, cx);
                        if in_tree {
                            b.menu_action("ActivateProjectToolWindow", window, cx);
                        }
                        let at = point(px(300.), px(200.));
                        b.open_context_menu(place, Some(file.clone()), at, cx);
                    });
                    let stops = menu_stops(&mut w);
                    let to = stops.iter().position(|s| s == item);
                    let to = to.unwrap_or_else(|| panic!("{item} in {stops:?}"));
                    let keys = if person_marks {
                        for _ in 0..=to {
                            w.cx.simulate_keystrokes("down");
                        }
                        pause_over(&mut w);
                        "enter".to_owned()
                    } else {
                        "down ".repeat(to + 1) + "enter"
                    };
                    let before = bench.read_with(w.cx, |b, cx| b.active_text(cx));
                    let job = send_call(
                        &settings,
                        "ui_act",
                        json!({"action": "press", "keys": keys}),
                    );
                    let mut asked = Vec::new();
                    until(w.cx, "the call is answered", |cx| {
                        if let Some((text, _)) = cx.pending_prompt() {
                            let delete = text.starts_with("Delete");
                            cx.simulate_prompt_answer(if delete { "Cancel" } else { "Deny" });
                            asked.push(text);
                        }
                        job.is_finished()
                    });
                    let r = job.join().unwrap();
                    let open = shows(&mut w, "context-menu");
                    println!(
                        "CASE {what}, {} rights: {r:?}; the menu is open {open}, asked {asked:?}",
                        rights.len()
                    );
                    let e = r.expect_err(&what);
                    // A client's own keys end at the first item that is out of its reach, this one
                    // or one before it.
                    let why = if person_marks {
                        refusal
                    } else {
                        "the menu is closed"
                    };
                    assert!(e.contains(why), "{what}: {e}");
                    // The person's mark stays, a client's goes with the menu.
                    assert_eq!(open, person_marks, "{what}: {e}");
                    let after = bench.read_with(w.cx, |b, cx| b.active_text(cx));
                    assert_eq!(after, before, "{what}");
                    assert!(file.exists());
                    close(w);
                });
            }
        }
    }
}

/// Behaviour 56h: Tab of a client ends before a button that needs a right it lacks and goes on it
/// with the right. The person's Tab reaches it either way, and what a client does elsewhere leaves
/// the person's focus there.
#[test]
fn step_the_focus_stays_off_a_button_that_needs_a_missing_right() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for rights in [&["ui"][..], &["ui", "write"]] {
        fresh(|cx| {
            let (root, settings) = project(&format!("step-save{}", rights.len()), true, rights);
            let mut w = window(&root, &settings, true, cx);
            let bench = w.bench.clone();
            bench.update_in(w.cx, |b, window, cx| {
                b.open_connection_dialog(None, window, cx)
            });
            appears(&mut w, "conn-save");
            person_goes_to(&mut w, "tab", "conn-cancel");
            pause_over(&mut w);
            let r = press(&mut w, &settings, "tab");
            if rights.len() == 1 {
                let e = r.expect_err("Save needs a right");
                assert!(e.contains("needs the `write` right"), "{e}");
                assert!(!e.contains("nothing was delivered"), "{e}");
                assert_eq!(focus_of(&mut w), "conn-cancel");
                person_goes_to(&mut w, "tab", "conn-save");
                pause_over(&mut w);
                let hover = json!({"action": "hover", "locator": "id=conn-cancel"});
                act(&mut w, &settings, hover).unwrap();
            } else {
                r.unwrap();
            }
            assert_eq!(focus_of(&mut w), "conn-save");
            close(w);
        });
    }
}

/// A fresh installation has the switch off; without it, or without the right `ui`, nothing is
/// delivered.
#[test]
fn step_operating_the_window_needs_the_switch_and_the_right() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let default = ferris_idea_core::IdeSettings::default();
    assert!(!default.ui.driver.external);
    for (external, rights) in [(false, ALL), (true, &ALL[1..])] {
        fresh(|cx| {
            let (root, settings) = project(&format!("step-off-{external}"), external, rights);
            let mut w = window(&root, &settings, external, cx);
            let before = focus_of(&mut w);
            assert!(press(&mut w, &settings, "tab").is_err());
            assert_eq!(focus_of(&mut w), before);
            close(w);
        });
    }
}

/// The person's keys, dictated text and clicks reach the window as before, also while a call of a
/// client waits: the call gives way.
#[test]
fn step_the_person_works_as_before_while_a_client_is_connected() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-person", ALL, cx);
        let bench = w.bench.clone();
        let text = |w: &mut Shown| {
            let bench = w.bench.clone();
            bench.read_with(w.cx, |b, cx| b.active_text(cx).expect("the editor"))
        };
        let args = json!({"action": "press", "keys": "enter enter enter"});
        let job = wait_for_call(&mut w, &settings, args);
        let before = text(&mut w);
        w.cx.simulate_keystrokes("x");
        let e = answer_of(&mut w, job).expect_err("the call gives way");
        assert!(e.contains("interrupted"), "{e}");
        assert_eq!(text(&mut w), format!("x{before}"), "the person's key alone");
        // Dictation: text the system's input commits, without a key.
        let editor = bench.read_with(w.cx, |b, _| b.active_editor_entity());
        let editor = editor.expect("the editor");
        editor.update_in(w.cx, |e, window, cx| {
            gpui::EntityInputHandler::replace_text_in_range(e, None, "dictated ", window, cx)
        });
        assert_eq!(text(&mut w), format!("xdictated {before}"));
        // The person's click and keys on a page of Settings, which take a client's call nowhere.
        open_settings(&mut w, Page::VersionControl, 0);
        person_clicks(&mut w, "settings-vcs-4");
        w.cx.run_until_parked();
        let asked = w.cx.pending_prompt().is_some();
        assert!(guarded(&mut w) || asked, "the click counts");
        close(w);
    });
}
