//! Each step of an automated sequence is checked again before it is carried out (`SPEC-0319` v23
//! behaviour 56h): Settings that opens, a question for the person and a right taken back
//! while a call waits end it, and the answer says what was delivered. The calls come from a scripted
//! MCP client over the window's own HTTP server, as in `ui_driver_window_tests.rs`.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

use ferris_idea_core::KeyboardApproval;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, ide_settings};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{MenuPlace, WorkbenchView};
use gpui::{TestAppContext, px};
use serde_json::Value;

use super::*;
use crate::ui_driver_window_tests::{
    WINDOWS, Window as Shown, agent, project, pump, until, window,
};

pub(super) const ALL: &[&str] = &[
    "ui",
    "run",
    "http",
    "debug",
    "remote",
    "ssh",
    "trust",
    "write",
    "vcs-write",
    "settings",
    "agents",
    "vault",
];

pub(super) type Job = JoinHandle<Result<Value, String>>;

pub(super) fn send_call(settings: &Path, tool: &'static str, args: Value) -> Job {
    let mut client = agent(settings);
    std::thread::spawn(move || client.call(tool, args))
}

/// The answer; the person says no to every question about a right.
pub(super) fn answer_of(w: &mut Shown, job: Job) -> Result<Value, String> {
    until(w.cx, "the call is answered", |cx| {
        if cx.pending_prompt().is_some() {
            cx.simulate_prompt_answer("Deny");
        }
        job.is_finished()
    });
    job.join().unwrap()
}

pub(super) fn tree_of(w: &mut Shown) -> std::rc::Rc<semantics::Tree> {
    semantics::set_consumer(Consumer::SelfTest, true);
    w.cx.run_until_parked();
    w.cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        semantics::tree(semantics::window_id(window)).expect("a tree")
    })
}

pub(super) fn shows(w: &mut Shown, id: &str) -> bool {
    let tree = tree_of(w);
    tree.iter()
        .any(|n| n.test_id() == Some(id) && n.visible_bounds.is_some())
}

/// A window so high that every row of a Settings page is in view, with the file in the editor.
pub(super) fn start(
    tag: &str,
    rights: &[&str],
    cx: &mut TestAppContext,
) -> (Shown, PathBuf, PathBuf) {
    let (root, settings) = project(tag, true, rights);
    let mut w = window(&root, &settings, true, cx);
    w.cx.simulate_resize(gpui::size(px(1600.), px(4000.)));
    let file = root.join("src/main.rs");
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.open_at(&file, None, None, window, cx)
    });
    let _ = tree_of(&mut w);
    (w, root, settings)
}

/// Sends the call and returns once the window has it: it is highlighted, nothing is delivered yet.
pub(super) fn wait_for_call(w: &mut Shown, settings: &Path, args: Value) -> Job {
    let id = w.cx.update(|window, _| semantics::window_id(window));
    assert!(
        semantics::marking(id).is_none(),
        "nothing drives the window"
    );
    let job = send_call(settings, "ui_act", args);
    until(w.cx, "the window has the call", |_| {
        semantics::marking(id).is_some()
    });
    assert!(!job.is_finished(), "the call waits");
    job
}

/// Settings comes up on `row` of `page` as from the menu bar: no input reaches the window.
pub(super) fn open_settings(w: &mut Shown, page: Page, row: usize) {
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.driver_settings(Some(page), window, cx)
    });
    let view = bench.read_with(w.cx, |b, _| b.settings_dialog());
    view.expect("Settings is open")
        .update(w.cx, |v, cx| v.select_row(row, cx));
}

pub(super) fn approval(w: &mut Shown) -> KeyboardApproval {
    w.cx.update(|_, cx| ide_settings(cx).ai.sessions.keyboard_approval)
}

pub(super) fn close(w: Shown) {
    semantics::set_consumer(Consumer::SelfTest, false);
    w.cx.update(|window, _| window.remove_window());
    w.cx.run_until_parked();
}

/// Runs one case on a thread of its own: what the window keeps per thread starts afresh.
pub(super) fn fresh(case: impl FnOnce(&mut TestAppContext) + Send) {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(32 << 20)
            .spawn_scoped(s, || {
                let mut cx = TestAppContext::single();
                case(&mut cx);
                cx.quit();
            })
            .unwrap()
            .join()
            .unwrap();
    });
}

/// Behaviour 56h: a call that waits as Settings opens ends there and presses nothing in it; the
/// person's own keys work as before.
#[test]
fn step_a_waiting_call_ends_when_settings_opens() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let row = "id=settings-ai-keyboard-pointer";
    for rights in [&["ui"][..], ALL] {
        for (i, (keys, locator)) in [
            ("right right", None),
            ("right right enter", None),
            ("right right space", Some(row)),
            ("right right enter", Some(row)),
        ]
        .into_iter()
        .enumerate()
        {
            fresh(|cx| {
                let what = format!("{keys} at {locator:?} with {} rights", rights.len());
                let (mut w, _root, settings) =
                    start(&format!("step-a{}-{i}", rights.len()), rights, cx);
                let mut args = json!({"action": "press", "keys": keys, "timeout_ms": 8000});
                if let Some(l) = locator {
                    args["locator"] = json!(l);
                }
                let job = wait_for_call(&mut w, &settings, args);
                open_settings(&mut w, Page::Ai, 17);
                let r = answer_of(&mut w, job);
                assert_eq!(approval(&mut w), KeyboardApproval::Pointer, "{what}: {r:?}");
                assert!(
                    !shows(&mut w, "settings-ai-approval-turn-on"),
                    "{what}: {r:?}"
                );
                let e = r.expect_err(&what);
                assert!(!e.contains("deadline"), "{what}: {e}");
                // The person goes on where Settings opened.
                w.cx.simulate_keystrokes("right right");
                assert!(shows(&mut w, "settings-ai-approval-turn-on"), "{what}");
                w.cx.simulate_keystrokes("enter");
                w.cx.run_until_parked();
                assert_eq!(approval(&mut w), KeyboardApproval::SpaceTwice, "{what}");
                close(w);
            });
        }
    }
}

/// Behaviour 56h: the same where another call of the client opened the page, which it may.
#[test]
fn step_a_page_the_client_opened_takes_no_key_of_a_waiting_call() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for (i, last) in ["space", "enter"].into_iter().enumerate() {
        fresh(|cx| {
            let (mut w, _root, settings) = start(&format!("step-b{i}"), ALL, cx);
            let keys = format!("down down down {last}");
            let args = json!({"action": "press", "keys": keys, "locator": "id=settings-vcs-1", "timeout_ms": 8000});
            let job = wait_for_call(&mut w, &settings, args);
            let page = json!({"command": "settings", "page": "version-control"});
            let second = send_call(&settings, "ui_command", page);
            let opened = answer_of(&mut w, second);
            assert!(opened.is_ok(), "{opened:?}");
            let r = answer_of(&mut w, job);
            let own =
                w.cx.update(|_, cx| ide_settings(cx).ssh.allow_own_proxy_command);
            assert!(!own, "{last}: {r:?}");
            let asks = shows(&mut w, "settings-exposes-turn-on");
            assert!(!asks, "{last}: {r:?}");
            let e = r.expect_err(last);
            assert!(e.contains("the Settings dialog opened"), "{e}");
            assert!(shows(&mut w, "settings-vcs-1"), "the page is open");
            close(w);
        });
    }
}

/// Behaviour 56h: a sequence that opens Settings itself ends there, and the answer names the key that
/// was delivered and the one that was not.
#[test]
fn step_a_sequence_ends_where_it_opens_settings() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-c", ALL, cx);
        let before = w.cx.update(|_, cx| format!("{:?}", ide_settings(cx)));
        let args = json!({"action": "press", "keys": "cmd-, down right"});
        let job = wait_for_call(&mut w, &settings, args);
        let e = answer_of(&mut w, job).expect_err("the second key is refused");
        assert!(e.contains("the Settings dialog opened"), "{e}");
        assert!(
            e.contains("`down` was not delivered, what came before it was: `cmd-,`"),
            "{e}"
        );
        assert!(!e.contains("nothing was delivered"), "{e}");
        let bench = w.bench.clone();
        assert!(bench.read_with(w.cx, |b, _| b.settings_open()));
        let after = w.cx.update(|_, cx| format!("{:?}", ide_settings(cx)));
        assert_eq!(before, after);
        close(w);
    });
}

/// Behaviour 56h: a right taken back, or the switch turned off, while a call waits: nothing is
/// delivered. With the right the same call goes through.
#[test]
fn step_a_right_taken_back_counts_for_a_waiting_call() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for (i, (left, switch, refusal)) in [
        (&["ui", "write"][..], true, None),
        (&["ui"][..], true, Some("`write`")),
        (&["write"][..], true, Some("`ui`")),
        (&["ui", "write"][..], false, Some("unavailable")),
    ]
    .into_iter()
    .enumerate()
    {
        fresh(|cx| {
            let (mut w, _root, settings) = start(&format!("step-d{i}"), &["ui", "write"], cx);
            let text = |w: &mut Shown| {
                let bench = w.bench.clone();
                bench.read_with(w.cx, |b, cx| b.active_text(cx).expect("the editor"))
            };
            let before = text(&mut w);
            let args = json!({"action": "press", "keys": "enter enter"});
            let job = wait_for_call(&mut w, &settings, args);
            let file = settings.join("agent-permissions.toml");
            let grants = std::fs::read_to_string(&file).unwrap();
            let allow: Vec<String> = left.iter().map(|r| format!("\"{r}\"")).collect();
            let kept = grants.replace("\"ui\", \"write\"", &allow.join(", "));
            std::fs::write(&file, kept).unwrap();
            if !switch {
                w.cx.update(|_, cx| {
                    cx.global_mut::<CurrentIdeSettings>().0.ui.driver.external = false;
                });
            }
            let r = answer_of(&mut w, job);
            match refusal {
                None => {
                    r.unwrap();
                    assert_ne!(text(&mut w), before);
                }
                Some(why) => {
                    assert_eq!(text(&mut w), before, "{why}: {r:?}");
                    let e = r.expect_err(why);
                    assert!(e.contains(why), "{e}");
                }
            }
            close(w);
        });
    }
}

/// Behaviour 56h: a question for the person that opened after the last frame was drawn takes no key: the
/// input is judged by a frame of its own.
#[test]
fn step_the_window_is_judged_as_it_is_and_not_as_it_was_drawn() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-e", ALL, cx);
        let args = json!({"action": "press", "keys": "enter"});
        let job = wait_for_call(&mut w, &settings, args);
        // The highlight ends while the window draws nothing.
        std::thread::sleep(Duration::from_millis(400));
        let bench = w.bench.clone();
        let waits = w.cx.update(|window, cx| {
            bench.update(cx, |b, cx| b.open_join_dialog(window, cx));
            let id = semantics::window_id(window);
            advance(window, cx);
            cx.global::<Host>().engine.pending_for(id)
        });
        assert!(!waits, "the call ended without input");
        pump(w.cx);
        let e = answer_of(&mut w, job).expect_err("the dialog is the person's");
        assert!(e.contains("reserved"), "{e}");
        assert!(bench.read_with(w.cx, |b, _| b.join_model().is_some()));
        close(w);
    });
}

/// Behaviour 56h: every page of Settings alike, whoever opened it.
#[test]
fn step_no_page_of_settings_takes_a_key_of_a_client() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    fresh(|cx| {
        let (mut w, _root, settings) = start("step-f", ALL, cx);
        let id = w.cx.update(|window, _| semantics::window_id(window));
        for page in Page::ALL {
            // The second waits for its element: `space` has no declared effect where the focus is, and
            // the open Settings are still what ends it.
            for args in [
                json!({"action": "press", "keys": "down right enter"}),
                json!({"action": "press", "keys": "down space right enter", "locator": "id=not-there"}),
            ] {
                let job = wait_for_call(&mut w, &settings, args);
                open_settings(&mut w, page, 0);
                let before = w.cx.update(|_, cx| format!("{:?}", ide_settings(cx)));
                let e = answer_of(&mut w, job).expect_err(page.title());
                assert!(e.contains("the Settings dialog opened"), "{page:?}: {e}");
                assert!(e.contains("nothing was delivered"), "{page:?}: {e}");
                let after = w.cx.update(|_, cx| format!("{:?}", ide_settings(cx)));
                assert_eq!(before, after, "{page:?}");
                let bench = w.bench.clone();
                let at = bench.read_with(w.cx, |b, cx| {
                    let v = b.settings_dialog().expect("Settings is open");
                    (v.read(cx).page(), v.read(cx).selected())
                });
                assert_eq!(at, (page, 0), "nothing moved");
                bench.update_in(w.cx, |b, window, cx| b.driver_settings(None, window, cx));
                semantics::set_marking(id, None);
            }
        }
        close(w);
    });
}

/// The described element around the keyboard focus.
pub(super) fn focus_of(w: &mut Shown) -> String {
    let tree = tree_of(w);
    let id = tree.around_focus().and_then(|n| n.test_id());
    id.unwrap_or("-").to_owned()
}

pub(super) fn person_goes_to(w: &mut Shown, key: &str, id: &str) {
    let mut way = Vec::new();
    for _ in 0..40 {
        let at = focus_of(w);
        if at == id {
            return;
        }
        way.push(at);
        w.cx.simulate_keystrokes(key);
    }
    panic!("{key} never reaches {id}: {way:?}");
}

/// Waits until the client may act again after the person's input.
pub(super) fn pause_over(w: &mut Shown) {
    let end = Instant::now() + Duration::from_millis(3_200);
    while Instant::now() < end {
        pump(w.cx);
    }
}

/// AI Chat with one configured agent, which asks for a sign-in unless `signed` is `yes`, and a
/// program that Find Agents finds.
pub(super) fn ai_chat(
    tag: &str,
    signed: &str,
    cx: &mut TestAppContext,
) -> (Shown, PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let (root, settings) = project(tag, true, ALL);
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../workbench/tests/fixtures/fake-acp-dock.sh"
    );
    let agent = format!(
        "[[agent]]\nid = \"dock\"\nname = \"Dock\"\ncommand = \"/bin/sh\"\nargs = [\"{script}\", \"{signed}\"]\n"
    );
    std::fs::write(settings.join("agent-host.toml"), agent).unwrap();
    let bin = settings.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("gemini"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(bin.join("gemini"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut w = window(&root, &settings, true, cx);
    w.cx.update(|_, cx| {
        let ide = &mut cx.global_mut::<CurrentIdeSettings>().0;
        ide.ai.enabled = true;
        ide.ai.endpoint = "http://127.0.0.1:9/v1".into();
        ide.ai.model = "test-llm".into();
    });
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    let _ = tree_of(&mut w);
    (w, root, settings)
}

/// Behaviour 56h: in a list the person opened by keys a client's keys go no further than the
/// controls that are not the person's alone, and the person's next Return means what it meant.
#[test]
fn step_the_focus_stays_off_what_only_the_person_presses() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    for (i, (find, key)) in [
        (false, "tab"),
        (false, "down"),
        (true, "tab"),
        (true, "down"),
    ]
    .into_iter()
    .enumerate()
    {
        fresh(|cx| {
            let (mut w, root, settings) = ai_chat(&format!("step-g{i}"), "yes", cx);
            let config = || std::fs::read_to_string(settings.join("agent-host.toml")).unwrap();
            let before = config();
            let bench = w.bench.clone();
            person_goes_to(&mut w, "tab", "ai-new");
            w.cx.simulate_keystrokes("enter");
            // The list makes the agents.
            let agents = bench.read_with(w.cx, |b, cx| {
                b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
            });
            let folder = settings.join("bin");
            agents.expect("the agents").update(w.cx, |v, cx| {
                v.with_folders(vec![folder], cx);
            });
            let open_find = |w: &mut Shown| {
                person_goes_to(w, "down", "ai-new-find");
                w.cx.simulate_keystrokes("enter");
                person_goes_to(w, "tab", "ai-find-close");
            };
            // Where Close leads the person without a client.
            let mut after_close = String::new();
            if find {
                open_find(&mut w);
                w.cx.simulate_keystrokes("enter");
                assert!(!shows(&mut w, "ai-find-close"));
                after_close = focus_of(&mut w);
                person_goes_to(&mut w, "tab", "ai-new");
                w.cx.simulate_keystrokes("enter");
                open_find(&mut w);
            }
            pause_over(&mut w);
            let mut refused = None;
            for _ in 0..12 {
                let args = json!({"action": "press", "keys": key});
                let job = send_call(&settings, "ui_act", args);
                let at = focus_of(&mut w);
                if let Err(e) = answer_of(&mut w, job) {
                    refused = Some(e);
                    assert_eq!(focus_of(&mut w), at, "the focus is where it was");
                    break;
                }
            }
            let e = refused.expect("a key is refused before the person's control");
            assert!(e.contains("only the user goes to"), "{e}");
            let there = tree_of(&mut w);
            assert_eq!(stands_out_of_reach(&there, &Grants::of(ALL)), None);
            w.cx.simulate_keystrokes("enter");
            for _ in 0..5 {
                pump(w.cx);
            }
            assert_eq!(config(), before, "no agent was added");
            let host = ferris_idea_core::agent_host::shared(&root);
            assert!(host.list().is_empty(), "no agent was started");
            // The person's own keys go everywhere as before.
            if find {
                assert!(!shows(&mut w, "ai-find-close"), "Return pressed Close");
                assert_eq!(focus_of(&mut w), after_close);
            }
            close(w);
        });
    }
}

/// Behaviour 56h: the dialogs that let another device or person in, and a menu whose items are the
/// person's.
#[test]
fn step_dialogs_and_menus_of_the_person_take_no_lead() {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    type Open = fn(&mut WorkbenchView, &mut Window, &mut gpui::Context<WorkbenchView>);
    let cases: [(&str, Open); 4] = [
        ("pair", |b, window, cx| b.open_pair_dialog(window, cx)),
        ("devices", |b, window, cx| {
            b.menu_action("Remote.Devices", window, cx)
        }),
        ("share", |b, window, cx| {
            b.menu_action("Remote.ShareProject", window, cx)
        }),
        ("run menu", |b, _, cx| {
            let at = gpui::point(px(300.), px(300.));
            b.open_context_menu(MenuPlace::Run, None, at, cx)
        }),
    ];
    for (i, (name, open)) in cases.into_iter().enumerate() {
        fresh(|cx| {
            let (mut w, _root, settings) = start(&format!("step-h{i}"), ALL, cx);
            let bench = w.bench.clone();
            bench.update_in(w.cx, open);
            for key in ["down", "tab", "down", "tab", "right", "up"] {
                let args = json!({"action": "press", "keys": key});
                let job = send_call(&settings, "ui_act", args);
                let r = answer_of(&mut w, job);
                let tree = tree_of(&mut w);
                let stands = stands_out_of_reach(&tree, &Grants::of(ALL));
                assert_eq!(stands, None, "{name}, {key}: {r:?}");
            }
            close(w);
        });
    }
}
