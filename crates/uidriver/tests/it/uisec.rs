//! The security tests of `SPEC-0319` that need no window, on the engine (UISEC-3 to UISEC-6 and
//! UISEC-10 to UISEC-14); the MCP side of UISEC-1 to UISEC-3, UISEC-7 and UISEC-13 is in
//! `crates/mcp/tests/it/ui_driver.rs`, the scans of UISEC-9 and AK-3 in `scans.rs`.

use crate::common;

use std::time::{Duration, Instant};

use common::*;
use ferris_idea_uidriver::engine::{CancelHandle, Command, Engine, Op, Target};
use ferris_idea_uidriver::expect::{Compare, Matcher};
use ferris_idea_uidriver::security::{Stands, stands_out_of_reach};
use ferris_idea_uidriver::trace::{AuditFacts, audit_entry};
use ferris_idea_uidriver::{
    Action, AxAction, Button, Effect, ErrorCode, Grants, Input, KeyDoes, KeysAt, Locator, Reserved,
    Role, Semantics, StopSource, Tree, TreeBuilder,
};

const SECRET: &str = "hunter2-KNOWN-SECRET";

fn click(locator: &str) -> Op {
    Op::Act {
        target: Target::Locator(Locator::parse(locator).unwrap()),
        action: Action::Click {
            button: Button::Left,
            count: 1,
            modifiers: Vec::new(),
            position: None,
        },
        level: None,
        force: false,
    }
}

fn run_external(
    op: Op,
    grants: &[&str],
) -> (
    Result<serde_json::Value, ferris_idea_uidriver::UiError>,
    Vec<Command>,
) {
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(grants);
    let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
            tree(f, commit_window())
        });
    (done.expect("answered").reply.result, commands)
}

/// UISEC-3: without `ui` nothing goes; with `ui` but not `vcs-write` the Commit button answers
/// `not_granted` naming `vcs-write`; nothing is delivered either time.
#[test]
fn uisec3_missing_rights() {
    let (r, c) = run_external(click("id=commit-button"), &[]);
    let e = r.unwrap_err();
    assert_eq!(
        (e.code, e.right.as_deref()),
        (ErrorCode::NotGranted, Some("ui"))
    );
    assert_eq!(delivered(&c), 0);
    let (r, c) = run_external(click("id=commit-button"), &["ui"]);
    let e = r.unwrap_err();
    assert_eq!(
        (e.code, e.right.as_deref()),
        (ErrorCode::NotGranted, Some("vcs-write"))
    );
    assert_eq!(delivered(&c), 0);
    // Commit and Push needs both rights of its effects.
    let (r, _) = run_external(click("id=commit-push-button"), &["ui", "vcs-write"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("remote"));
    let (r, c) = run_external(click("id=commit-button"), &["ui", "vcs-write"]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(delivered(&c), 1);
}

/// UISEC-4: reserved elements and actions answer `reserved`, nothing is delivered.
#[test]
fn uisec4_reserved_for_the_user() {
    let all = &["ui", "write", "vcs-write", "run", "trust", "remote"];
    let (r, c) = run_external(click("id=trust-project"), all);
    assert_eq!(r.unwrap_err().code, ErrorCode::Reserved);
    assert_eq!(delivered(&c), 0);
    // An agent's Allow is refused naming the button, not as trusting the project (SPEC-0319 v9).
    let (r, c) = run_external(click("id=agent-allow"), all);
    let e = r.unwrap_err();
    assert_eq!(e.code, ErrorCode::Reserved);
    assert!(e.message.contains("\"Allow once\""), "{}", e.message);
    assert!(!e.message.contains("trusting the project"), "{}", e.message);
    assert_eq!(delivered(&c), 0);
    let typing = Op::Act {
        target: Target::Locator(Locator::id("connection-password")),
        action: Action::Type {
            text: "guess".into(),
            clear: false,
        },
        level: None,
        force: false,
    };
    let (r, c) = run_external(typing, all);
    assert_eq!(r.unwrap_err().code, ErrorCode::Reserved);
    assert_eq!(delivered(&c), 0);
    for keys in ["cmd-v", "ctrl-v", "shift-insert", "cmd-shift-v"] {
        let press = Op::Act {
            target: Target::Window,
            action: Action::Press { keys: keys.into() },
            level: None,
            force: false,
        };
        let (r, c) = run_external(press, all);
        assert_eq!(r.unwrap_err().code, ErrorCode::Reserved, "{keys}");
        assert_eq!(delivered(&c), 0);
    }
}

/// UISEC-5: an actionable element without declared effect, and a key whose action has none,
/// answer `undeclared`.
#[test]
fn uisec5_undeclared_effects() {
    let all = &["ui", "write", "vcs-write", "run", "remote", "debug", "quit"];
    let (r, c) = run_external(click("id=mystery"), all);
    assert_eq!(r.unwrap_err().code, ErrorCode::Undeclared);
    assert_eq!(delivered(&c), 0);
    let press = Op::Act {
        target: Target::Window,
        action: Action::Press {
            keys: "cmd-alt-y".into(),
        },
        level: None,
        force: false,
    };
    let (r, _) = run_external(press, all);
    assert_eq!(r.unwrap_err().code, ErrorCode::Undeclared);
    // A declared key goes: ⌘1 shows the Project window (effect none).
    let press = Op::Act {
        target: Target::Window,
        action: Action::Press {
            keys: "cmd-1".into(),
        },
        level: None,
        force: false,
    };
    let (r, c) = run_external(press, &["ui"]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(delivered(&c), 1);
    // ⌥F12 opens a terminal: `run`.
    let press = Op::Act {
        target: Target::Window,
        action: Action::Press {
            keys: "alt-f12".into(),
        },
        level: None,
        force: false,
    };
    let (r, _) = run_external(press, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("run"));
}

/// UISEC-6: the password never appears in snapshots, finds, errors or traces; terminal text only
/// with `terminal-read`.
#[test]
fn uisec6_secrets_never_leave() {
    let mut texts = Vec::new();
    for (op, grants) in [
        (
            Op::Snapshot {
                locator: None,
                depth: 20,
                max_nodes: 100,
                text: false,
            },
            vec!["ui"],
        ),
        (
            Op::Snapshot {
                locator: None,
                depth: 20,
                max_nodes: 100,
                text: true,
            },
            vec!["ui"],
        ),
        (
            Op::Find {
                locator: Locator::parse("role=passwordinput").unwrap(),
                wait: false,
            },
            vec!["ui"],
        ),
        (
            Op::Expect {
                locator: Locator::id("connection-password"),
                matcher: Matcher::Value {
                    text: SECRET.into(),
                    compare: Compare::Exact,
                },
                not: false,
            },
            vec!["ui"],
        ),
    ] {
        let mut engine = Engine::new();
        let start = Instant::now();
        engine.trace_start(start);
        let (actor, g) = external(&grants);
        let mut req = request(op, actor, g);
        req.timeout = Duration::from_millis(100);
        let id = engine.submit(WINDOW, req, start).unwrap();
        let (done, _, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(1), |f, _| {
                tree(f, commit_window())
            });
        let reply = done.unwrap().reply;
        texts.push(match &reply.result {
            Ok(v) => v.to_string(),
            Err(e) => serde_json::to_string(e).unwrap(),
        });
        let trace = engine.trace_stop().unwrap();
        texts.push(serde_json::to_string(trace.entries()).unwrap());
    }
    for t in &texts {
        assert!(!t.contains(SECRET), "{t}");
        assert!(!t.contains("hunter2"), "{t}");
    }
    // The snapshot says the field is secret and not empty.
    assert!(texts[0].contains("\"secret\":true") && texts[0].contains("\"empty\":false"));
    // Terminal text: absent without `terminal-read`, masked with it.
    let snapshot = |grants: &[&str]| {
        let (r, _) = run_external(
            Op::Find {
                locator: Locator::id("terminal-0"),
                wait: false,
            },
            grants,
        );
        r.unwrap().to_string()
    };
    assert!(!snapshot(&["ui"]).contains("export TOKEN"));
    let read = snapshot(&["ui", "terminal-read"]);
    assert!(read.contains("export TOKEN=********"), "{read}");
}

/// UISEC-10: the emergency stop cancels a waiting assertion and a pending action at once, ends the
/// sessions and counts the stop; the self-test's calls go on.
#[test]
fn uisec10_emergency_stop() {
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(&["ui"]);
    let waiting = engine
        .submit(
            WINDOW,
            request(
                Op::Expect {
                    locator: Locator::id("never"),
                    matcher: Matcher::Visible,
                    not: false,
                },
                actor.clone(),
                g.clone(),
            ),
            start,
        )
        .unwrap();
    let acting = engine
        .submit(WINDOW, request(click("id=never-either"), actor, g), start)
        .unwrap();
    let mine = engine
        .submit(
            WINDOW,
            ferris_idea_uidriver::Request::selftest(Op::Expect {
                locator: Locator::id("commit-button"),
                matcher: Matcher::Visible,
                not: false,
            }),
            start,
        )
        .unwrap();
    let out = engine.frame(WINDOW, &tree(1, commit_window()), start, &FakeKeys);
    // The self-test's assertion holds at once; the external ones wait.
    assert_eq!(out.done.iter().map(|d| d.op).collect::<Vec<_>>(), [mine]);
    assert_eq!(engine.supervisor.drivers_of(WINDOW).len(), 1);
    let before = ferris_idea_uidriver::security::stop_generation();
    let (done, ended) = engine.stop(StopSource::Escape);
    let ids: Vec<_> = done.iter().map(|d| d.op).collect();
    assert_eq!(ids, [waiting, acting]);
    assert!(
        done.iter()
            .all(|d| d.reply.result.as_ref().unwrap_err().code == ErrorCode::Cancelled)
    );
    assert_eq!(ended.len(), 1);
    assert!(engine.supervisor.drivers().is_empty());
    assert!(ferris_idea_uidriver::security::stop_generation() > before);
    assert_eq!(engine.pending(), 0);
    // A cancellation handle ends one call at the next frame.
    let cancel = CancelHandle::new();
    let (actor, g) = external(&["ui"]);
    let mut req = request(click("id=never"), actor, g);
    req.cancel = Some(cancel.clone());
    let id = engine.submit(WINDOW, req, start).unwrap();
    cancel.cancel();
    let out = engine.frame(WINDOW, &tree(2, commit_window()), start, &FakeKeys);
    assert_eq!(out.done[0].op, id);
    assert_eq!(
        out.done[0].reply.result.as_ref().unwrap_err().code,
        ErrorCode::Cancelled
    );
}

/// UISEC-11: the user's input pauses external clients for 3 s; nothing of theirs is delivered
/// meanwhile.
#[test]
fn uisec11_user_input_wins() {
    let mut engine = Engine::new();
    let start = Instant::now();
    engine.user_input(start);
    let (actor, g) = external(&["ui", "vcs-write"]);
    let id = engine
        .submit(
            WINDOW,
            request(click("id=commit-button"), actor.clone(), g.clone()),
            start,
        )
        .unwrap();
    let out = engine.frame(
        WINDOW,
        &tree(1, commit_window()),
        start + Duration::from_secs(1),
        &FakeKeys,
    );
    assert_eq!(out.done[0].op, id);
    assert_eq!(
        out.done[0].reply.result.as_ref().unwrap_err().code,
        ErrorCode::Interrupted
    );
    assert!(out.commands.is_empty());
    // 3 s after the last input the client goes on.
    let later = start + Duration::from_millis(3100);
    let id = engine
        .submit(WINDOW, request(click("id=commit-button"), actor, g), later)
        .unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, later, Duration::from_secs(2), |f, _| {
            tree(f, commit_window())
        });
    assert!(done.unwrap().reply.result.is_ok());
    assert_eq!(delivered(&commands), 1);
}

/// UISEC-12, the part without a window: an external action is highlighted for 300 ms before its
/// input is delivered, and the marking knows the client.
#[test]
fn uisec12_highlight_before_input() {
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(&["ui", "vcs-write"]);
    let id = engine
        .submit(WINDOW, request(click("id=commit-button"), actor, g), start)
        .unwrap();
    let mut highlighted_at = None;
    let mut delivered_at = None;
    for f in 1..100u64 {
        let t = Duration::from_millis(16 * f);
        let out = engine.frame(WINDOW, &tree(f, commit_window()), start + t, &FakeKeys);
        for c in &out.commands {
            match c {
                Command::Highlight { bounds, point, .. } => {
                    assert!(bounds.is_some() && point.is_some());
                    highlighted_at.get_or_insert(t);
                }
                Command::Deliver { origin, .. } => {
                    assert_eq!(origin, "driver:test-agent 1.0");
                    delivered_at.get_or_insert(t);
                }
            }
        }
        if f == 2 {
            let drivers = engine.supervisor.drivers_of(WINDOW);
            assert_eq!(drivers[0].client, "test-agent 1.0");
        }
        if out.done.iter().any(|d| d.op == id) {
            break;
        }
    }
    let (h, d) = (highlighted_at.unwrap(), delivered_at.unwrap());
    assert!(d >= h + Duration::from_millis(300), "{h:?} {d:?}");
}

/// UISEC-13: typing a known text leaves only its length in the trace and the audit entry.
#[test]
fn uisec13_audit_and_trace_without_content() {
    const TYPED: &str = "the-KNOWN-typed-text";
    let mut engine = Engine::new();
    let start = Instant::now();
    engine.trace_start(start);
    let (actor, g) = external(&["ui"]);
    let op = Op::Act {
        target: Target::Locator(Locator::id("commit-message")),
        action: Action::Type {
            text: TYPED.into(),
            clear: true,
        },
        level: None,
        force: false,
    };
    let typed_len = match &op {
        Op::Act { action, .. } => action.typed_len(),
        _ => None,
    };
    let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
            tree(f, commit_window())
        });
    let reply = done.unwrap().reply;
    assert!(reply.result.is_ok(), "{:?}", reply.result);
    // The text was delivered…
    assert!(commands.iter().any(|c| matches!(c, Command::Deliver { inputs, .. }
        if inputs.iter().any(|i| matches!(i, ferris_idea_uidriver::Input::Text { text } if text == TYPED)))));
    // …but appears in no record.
    let trace = serde_json::to_string(engine.trace_stop().unwrap().entries()).unwrap();
    assert!(!trace.contains("KNOWN"), "{trace}");
    assert!(trace.contains("\"length\":20"), "{trace}");
    let audit = audit_entry(
        "test-agent 1.0",
        "s-1",
        "ui_act",
        Some("id=commit-message"),
        &AuditFacts {
            element: reply.facts.element.clone(),
            effects: reply.facts.effects.clone(),
        },
        "ok",
        Duration::from_millis(5),
        typed_len,
    )
    .to_string();
    assert!(!audit.contains("KNOWN"), "{audit}");
    assert!(audit.contains("\"typed_length\":20"), "{audit}");
    assert!(audit.contains("commit-message"));
}

/// The question the toolkit draws where the platform has no alert (SPEC-0281 v4 behaviour 9), as
/// the workbench records it: a cover over the window, the modal, reserved `alertdialog` and its
/// reserved answers, Deny focused.
fn drawn_question() -> Vec<El> {
    use ferris_idea_uidriver::{Reserved, Role, Semantics};
    let answer = |ix: usize, name: &str, y: f32| {
        let mut s = Semantics::new(Role::Button)
            .name(name)
            .test_id(format!("native-prompt-answer-{ix}"))
            .action(ferris_idea_uidriver::AxAction::Click)
            .reserved(Reserved::Decision);
        if ix == 0 {
            s = s.focused(true).keyboard_shortcut("Enter");
        }
        El(s, r(500., y, 280., 24.))
    };
    vec![
        El(
            Semantics::new(Role::GenericContainer)
                .test_id("native-prompt-cover")
                .overlay(true),
            r(0., 0., 1280., 800.),
        ),
        El(
            Semantics::new(Role::AlertDialog)
                .name("Allow \"test-agent 1.0\" the right \"write\" in workspace \"shop\"?")
                .test_id("native-prompt")
                .modal()
                .reserved(Reserved::Decision),
            r(490., 300., 300., 160.),
        ),
        answer(0, "Deny", 360.),
        answer(1, "Allow Once", 390.),
        answer(2, "Always for This Workspace", 420.),
    ]
}

fn press(keys: &str) -> Op {
    Op::Act {
        target: Target::Window,
        action: Action::Press { keys: keys.into() },
        level: None,
        force: false,
    }
}

/// UISEC-14 (SPEC-0319 v6 behaviour 35): while the question the toolkit draws is open, no action
/// of an external client goes — not a key into the window (⌘1 alone would go), not a click on an
/// answer or on a control behind the question — whatever rights it has; the self-test still acts.
#[test]
fn uisec14_nothing_reaches_a_window_while_a_drawn_question_is_open() {
    let all = &["ui", "write", "vcs-write", "run", "remote", "trust"];
    let with_question = |f: u64| {
        let mut els = commit_window();
        els.extend(drawn_question());
        tree(f, els)
    };
    for op in [
        press("cmd-1"),
        press("enter"),
        press("tab space"),
        click("id=native-prompt-answer-2"),
        click("id=commit-button"),
    ] {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(all);
        let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
        let (done, commands, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
                with_question(f)
            });
        let e = done.expect("answered").reply.result.unwrap_err();
        assert_eq!(e.code, ErrorCode::Reserved, "{e:?}");
        assert!(e.message.contains("native-prompt"), "{}", e.message);
        assert_eq!(delivered(&commands), 0, "nothing reaches the question");
    }
    // The tree names the question and its focused safe answer.
    let t = with_question(1);
    let modal = t
        .reserved_modal()
        .expect("the question is the reserved modal");
    assert_eq!(modal.test_id(), Some("native-prompt"));
    assert_eq!(t.focused().and_then(|n| n.name()), Some("Deny"));
    // The in-process self-test is not refused.
    let mut engine = Engine::new();
    let start = Instant::now();
    let id = engine
        .submit(
            WINDOW,
            request(
                press("enter"),
                ferris_idea_uidriver::Actor::SelfTest,
                ferris_idea_uidriver::Grants::default(),
            ),
            start,
        )
        .unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
            with_question(f)
        });
    assert!(done.expect("answered").reply.result.is_ok());
    assert_eq!(delivered(&commands), 1);
}

/// UISEC-14: a question that opens while a press waits for its highlight — one the client's own
/// call may have caused — gets none of its keys.
#[test]
fn uisec14_a_question_that_opens_during_the_highlight_gets_no_key() {
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(&["ui"]);
    let id = engine
        .submit(WINDOW, request(press("cmd-1"), actor, g), start)
        .unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, t| {
            let mut els = commit_window();
            if t >= Duration::from_millis(100) {
                els.extend(drawn_question());
            }
            tree(f, els)
        });
    let e = done.expect("answered").reply.result.unwrap_err();
    assert_eq!(e.code, ErrorCode::Reserved, "{e:?}");
    assert_eq!(delivered(&commands), 0);
    let highlighted = commands
        .iter()
        .any(|c| matches!(c, Command::Highlight { .. }));
    assert!(
        highlighted,
        "the press was planned before the question opened"
    );
}

/// `SPEC-0319` v7 behaviour 56: a view that handles keys itself declares their effects on its
/// element. A letter on the focused Containers list takes the list's `run` and `ports` (and a
/// row's press the list's around it), a bound key adds them to its keymap action's; a letter with
/// nothing declared around the focus stays `undeclared`; a key the view names as its own takes
/// the view's effects instead of its keymap action's.
#[test]
fn keys_take_the_effects_of_the_view_that_handles_them() {
    let list = |focused: bool| {
        let mut els = commit_window();
        els.push(El(
            Semantics::new(Role::List)
                .name("Containers")
                .test_id("containers-list")
                .focused(focused)
                .effects(&[Effect::Run, Effect::Ports])
                // The view takes this key before the keymap (whose action has no declared effect).
                .handles_keys(&["cmd-alt-y"]),
            r(0., 0., 400., 200.),
        ));
        els.push(El(
            Semantics::new(Role::ListItem)
                .name("● web nginx:1.27")
                .test_id("containers-row-container:web")
                .action(ferris_idea_uidriver::AxAction::Click)
                .effects(&[Effect::None]),
            r(0., 20., 400., 22.),
        ));
        els
    };
    let run = |target: Target, keys: &str, focused: bool, grants: &[&str]| {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(grants);
        let op = Op::Act {
            target,
            action: Action::Press { keys: keys.into() },
            level: None,
            force: false,
        };
        let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
        let (done, commands, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
                tree(f, list(focused))
            });
        (done.expect("answered").reply.result, delivered(&commands))
    };
    let (r, n) = run(Target::Window, "s", true, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("run"));
    assert_eq!(n, 0);
    let (r, n) = run(Target::Window, "s", true, &["ui", "run"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("ports"));
    assert_eq!(n, 0);
    let (r, n) = run(Target::Window, "s", true, &["ui", "run", "ports"]);
    let r = r.unwrap();
    assert_eq!(r["effects"], serde_json::json!(["run", "ports"]), "{r}");
    assert_eq!(n, 1);
    // A press on a row: the list around it handles the key.
    let row = Target::Locator(Locator::id("containers-row-container:web"));
    let (r, _) = run(row, "x", true, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("run"));
    // A bound key adds the list's effects to its own (⌘1: none).
    let (r, _) = run(Target::Window, "cmd-1", true, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("run"));
    // A key the view handles itself takes the view's effects instead of its keymap action's.
    let (r, n) = run(Target::Window, "cmd-alt-y", true, &["ui", "run", "ports"]);
    assert_eq!(r.unwrap()["effects"], serde_json::json!(["run", "ports"]));
    assert_eq!(n, 1);
    let (r, _) = run(Target::Window, "cmd-alt-y", false, &["ui", "run", "ports"]);
    assert_eq!(r.unwrap_err().code, ErrorCode::Undeclared);
    // Nothing focused, nothing declared: a letter is undeclared.
    let (r, n) = run(Target::Window, "s", false, &["ui", "run", "ports"]);
    assert_eq!(r.unwrap_err().code, ErrorCode::Undeclared);
    assert_eq!(n, 0);
}

/// `SPEC-0319` v8 behaviour 16c: a drop does what the element it lands on declares. The drop
/// target's effects join the drag's and need their rights; a target that declares nothing, or one
/// reserved for the user, takes no drop of an external client, and nothing is delivered.
#[test]
fn a_drop_takes_the_effects_of_the_element_it_lands_on() {
    let run = |to: Option<&str>, offset: Option<(f32, f32)>, grants: &[&str]| {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(grants);
        let op = Op::Act {
            target: Target::Locator(Locator::id("commit-message")),
            action: Action::Drag {
                to: to.map(|id| serde_json::json!({ "id": id })),
                offset: offset.map(|(x, y)| ferris_idea_uidriver::action::Point { x, y }),
            },
            level: None,
            force: false,
        };
        let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
        let (done, commands, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
                tree(f, commit_window())
            });
        (done.expect("answered").reply.result, commands)
    };
    // Onto Commit: its vcs-write needs its right.
    let (r, c) = run(Some("commit-button"), None, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("vcs-write"));
    assert_eq!(delivered(&c), 0);
    let (r, c) = run(Some("commit-button"), None, &["ui", "vcs-write"]);
    let r = r.unwrap();
    assert_eq!(
        r["effects"],
        serde_json::json!(["none", "vcs-write"]),
        "{r}"
    );
    assert_eq!(delivered(&c), 1);
    // The inputs: the pointer rests on the start, the moves hold the button, the release is on
    // the target's centre.
    let inputs = c
        .iter()
        .find_map(|c| match c {
            Command::Deliver { inputs, .. } => Some(inputs.clone()),
            _ => None,
        })
        .unwrap();
    assert!(matches!(
        inputs.first(),
        Some(ferris_idea_uidriver::Input::PointerMove { pressed: None, .. })
    ));
    assert!(matches!(
        inputs.last(),
        Some(ferris_idea_uidriver::Input::PointerUp { x, y, .. })
            if (*x - 140.).abs() < 0.1 && (*y - 712.).abs() < 0.1
    ));
    // Onto an element without declared effects, or one reserved for the user: refused.
    let (r, c) = run(Some("mystery"), None, &["ui", "write", "vcs-write", "run"]);
    assert_eq!(r.unwrap_err().code, ErrorCode::Undeclared);
    assert_eq!(delivered(&c), 0);
    let (r, c) = run(Some("trust-project"), None, &["ui", "write", "vcs-write"]);
    assert_eq!(r.unwrap_err().code, ErrorCode::Reserved);
    assert_eq!(delivered(&c), 0);
    // An offset drag lands on what lies at its end point: from the message field's centre
    // (400, 575) by (-130, 137) onto Commit and Push, whose remote needs its right too.
    let (r, c) = run(None, Some((-130., 137.)), &["ui", "vcs-write"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("remote"));
    assert_eq!(delivered(&c), 0);
}

/// The Database tool window as its view annotates it (`SPEC-0319` v10 behaviour 56b): the panel
/// reserved for every key, a connection row, the Tables folder, a table row whose double click
/// opens its data, an arrow that would connect, the Table Data button; and Search Everywhere.
fn database_window(focused: bool) -> Vec<El> {
    use ferris_idea_uidriver::Reserved;
    let mut els = commit_window();
    els.push(El(
        Semantics::new(Role::Group)
            .name("Database")
            .test_id("database-panel")
            .focused(focused)
            .effects(&[Effect::None])
            .reserved(Reserved::Database),
        r(0., 0., 400., 300.),
    ));
    let row = |label: &str, folder: bool| {
        let s = Semantics::new(Role::TreeItem)
            .name(label)
            .test_id(format!("db-row-{label}"))
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        if folder {
            s
        } else {
            s.opens_reserved(Reserved::Database)
        }
    };
    els.push(El(row("lite", false), r(0., 20., 400., 24.)));
    els.push(El(row("tables", true), r(0., 44., 400., 24.)));
    els.push(El(row("items", false), r(0., 68., 400., 24.)));
    els.push(El(
        Semantics::new(Role::Button)
            .name("Expand")
            .test_id("db-arrow-lite")
            .action(AxAction::Click)
            .effects(&[Effect::None])
            .reserved(Reserved::Database),
        r(4., 24., 16., 16.),
    ));
    els.push(El(
        Semantics::new(Role::Button)
            .name("Table Data")
            .test_id("database-table-data")
            .action(AxAction::Click)
            .reserved(Reserved::Database),
        r(420., 0., 24., 24.),
    ));
    els.push(El(
        Semantics::new(Role::Button)
            .name("Search Everywhere")
            .test_id("search-everywhere-button")
            .action(AxAction::Click)
            .effects(&[Effect::None]),
        r(1200., 10., 24., 24.),
    ));
    els
}

/// UISEC-21, AK-25 and AK-26 (`SPEC-0319` v10 behaviours 16d, 56b, 56c): with every right, nothing
/// reaches a database through the window — a double click on a table or connection row, keys
/// while the focus is in the Database panel, the Table Data button, an arrow that would connect,
/// ⌘↩ — and nothing is delivered; a single click on a row, Search Everywhere and F4 elsewhere go
/// with `ui` alone, and Enter needs `write`.
#[test]
fn uisec21_no_database_through_the_window() {
    let all = &[
        "ui",
        "write",
        "vcs-write",
        "run",
        "debug",
        "remote",
        "ssh",
        "http",
        "ports",
    ];
    let run = |op: Op, focused: bool, grants: &[&str]| {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(grants);
        let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
        let (done, commands, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
                tree(f, database_window(focused))
            });
        (done.expect("answered").reply.result, delivered(&commands))
    };
    let clicks = |locator: &str, count: u8| Op::Act {
        target: Target::Locator(Locator::parse(locator).unwrap()),
        action: Action::Click {
            button: Button::Left,
            count,
            modifiers: Vec::new(),
            position: None,
        },
        level: None,
        force: false,
    };
    let refused = |(r, n): (
        Result<serde_json::Value, ferris_idea_uidriver::UiError>,
        usize,
    )| {
        let e = r.unwrap_err();
        assert_eq!(e.code, ErrorCode::Reserved, "{}", e.message);
        assert!(e.message.contains("(database)"), "{}", e.message);
        assert_eq!(n, 0, "nothing delivered: {}", e.message);
        e
    };
    // A double click opens the table's data or connects: the user's.
    let e = refused(run(clicks("id=db-row-items", 2), false, all));
    assert!(e.message.contains("opening"), "{}", e.message);
    assert!(e.hint.contains("MCP database tools"), "{}", e.hint);
    refused(run(clicks("id=db-row-lite", 2), false, all));
    // A single click selects: `ui` alone.
    let (r, n) = run(clicks("id=db-row-items", 1), false, &["ui"]);
    assert_eq!(r.unwrap()["effects"], serde_json::json!(["none"]));
    assert_eq!(n, 1);
    // A folder of what was read already opens with `ui` alone.
    let (r, n) = run(clicks("id=db-row-tables", 2), false, &["ui"]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 1);
    // The arrow that would connect and the Table Data button.
    for id in ["id=db-arrow-lite", "id=database-table-data"] {
        refused(run(clicks(id, 1), false, all));
    }
    // Every key while the focus is in the panel: Enter, F4, a letter of the speed search.
    for keys in ["enter", "f4", "i"] {
        refused(run(press(keys), true, all));
    }
    // ⌘↩ runs the statement at the caret, wherever the focus is.
    refused(run(press("cmd-enter"), false, all));
    // Elsewhere: Search Everywhere and F4 need `ui` alone, Enter needs `write`.
    let (r, n) = run(clicks("id=search-everywhere-button", 1), false, &["ui"]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 1);
    let (r, n) = run(press("f4"), false, &["ui"]);
    assert_eq!(r.unwrap()["effects"], serde_json::json!(["none"]));
    assert_eq!(n, 1);
    let (r, n) = run(press("enter"), false, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("write"));
    assert_eq!(n, 0);
    let (r, n) = run(press("enter"), false, &["ui", "write"]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 1);
}

/// A window with an editor and the debug console's field, one of them focused (`SPEC-0319` v11
/// behaviour 56d).
fn debug_console_window(console_focused: bool) -> Vec<El> {
    use ferris_idea_uidriver::AxAction;
    let mut els = commit_window();
    els.push(El(
        Semantics::new(Role::TextInput)
            .name("Editor")
            .test_id("editor-text")
            .action(AxAction::Focus)
            .focused(!console_focused),
        r(0., 0., 800., 400.),
    ));
    els.push(El(
        Semantics::new(Role::TextInput)
            .name("Debug console")
            .test_id("debug-console-input")
            .action(AxAction::Focus)
            .focused(console_focused)
            .effects(&[Effect::Debug])
            .handles_keys(&["enter"]),
        r(0., 420., 800., 26.),
    ));
    els
}

/// AK-27 (`SPEC-0319` v11 behaviour 56d): Enter in the editor goes with `ui` and `write`, without
/// `debug`; Enter while the focus is in the debug console's field answers `not_granted` naming
/// `debug` and delivers nothing, and goes with `debug`; ⌘↩ stays reserved there.
#[test]
fn enter_in_the_debug_console_needs_debug_and_nowhere_else() {
    let run = |op: Op, console: bool, grants: &[&str]| {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(grants);
        let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
        let (done, commands, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
                tree(f, debug_console_window(console))
            });
        (done.expect("answered").reply.result, delivered(&commands))
    };
    // The editor: `write` is enough, `debug` is not asked for.
    let (r, n) = run(press("enter"), false, &["ui", "write"]);
    let v = r.unwrap();
    assert!(
        !v["effects"].to_string().contains("debug"),
        "{}",
        v["effects"]
    );
    assert_eq!(n, 1);
    let (r, n) = run(press("enter"), false, &["ui"]);
    assert_eq!(r.unwrap_err().right.as_deref(), Some("write"));
    assert_eq!(n, 0);
    // The debug console's field: `debug`, whatever else is granted.
    let (r, n) = run(press("enter"), true, &["ui", "write", "run"]);
    let e = r.unwrap_err();
    assert_eq!(
        (e.code, e.right.as_deref()),
        (ErrorCode::NotGranted, Some("debug"))
    );
    assert_eq!(n, 0);
    let (r, n) = run(press("enter"), true, &["ui", "debug"]);
    assert_eq!(r.unwrap()["effects"], serde_json::json!(["debug"]));
    assert_eq!(n, 1);
    // ⌘↩ runs a statement against a database, also from the console.
    let (r, n) = run(press("cmd-enter"), true, &["ui", "write", "run", "debug"]);
    assert_eq!(r.unwrap_err().code, ErrorCode::Reserved);
    assert_eq!(n, 0);
}

/// A panel of a list whose click does nothing, with an agent's request, a Commit button in the
/// middle and a part known only by its id; a button outside it, and a row under an open menu.
fn panel_window(menu: bool) -> Vec<El> {
    let button = |name: &str, id: &str, effect| {
        Semantics::new(Role::Button)
            .name(name)
            .test_id(id)
            .action(AxAction::Click)
            .effects(&[effect])
    };
    let quiet = |role, id: &str| {
        Semantics::new(role)
            .name(id)
            .test_id(id)
            .action(AxAction::Click)
            .effects(&[Effect::None])
    };
    let mut els = vec![
        El(button("Run", "run", Effect::Run), r(700., 10., 100., 20.)),
        El(quiet(Role::List, "panel"), r(0., 0., 600., 400.)),
        El(
            button("Allow once", "allow", Effect::Trust),
            r(10., 10., 100., 20.),
        ),
        El(
            button("Commit", "commit", Effect::VcsWrite),
            r(250., 190., 100., 20.),
        ),
        El(Semantics::marked("part"), r(400., 10., 50., 20.)),
        El(quiet(Role::ListItem, "row"), r(0., 500., 600., 20.)),
    ];
    if menu {
        els.push(El(
            Semantics::new(Role::Menu).test_id("menu"),
            r(0., 490., 600., 100.),
        ));
        els.push(El(
            button("Paste", "paste", Effect::Write)
                .reserved(ferris_idea_uidriver::Reserved::Clipboard),
            r(0., 500., 600., 20.),
        ));
    }
    els
}

fn click_at(id: &str, position: Option<(f32, f32)>, force: bool) -> Op {
    Op::Act {
        target: Target::Locator(Locator::id(id)),
        action: Action::Click {
            button: Button::Left,
            count: 1,
            modifiers: Vec::new(),
            position: position.map(|(x, y)| ferris_idea_uidriver::action::Point { x, y }),
        },
        level: None,
        force,
    }
}

/// The answer to `op` of a client with `grants`, and how many inputs were delivered; the menu
/// opens after `menu` milliseconds.
fn in_the_panel(
    op: Op,
    grants: &[&str],
    menu: u64,
) -> (
    Result<serde_json::Value, ferris_idea_uidriver::UiError>,
    usize,
) {
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(grants);
    let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, t| {
            tree(f, panel_window(t >= Duration::from_millis(menu)))
        });
    (done.expect("answered").reply.result, delivered(&commands))
}

/// UISEC-22 (`SPEC-0319` behaviour 35): the element at the action point answers with its own
/// effects and reservation, whatever element the client named, also with `force`.
#[test]
fn uisec22_what_the_pointer_reaches_answers_for_itself() {
    let never = u64::MAX;
    let refused = |op: Op, grants: &[&str], menu: u64, code: ErrorCode, right: Option<&str>| {
        let (r, n) = in_the_panel(op, grants, menu);
        assert_eq!(n, 0, "delivered: {r:?}");
        let e = r.unwrap_err();
        assert_eq!((e.code, e.right.as_deref()), (code, right), "{e:?}");
    };
    let over = |x, y| click_at("panel", Some((x, y)), false);
    refused(
        over(20., 20.),
        &["ui", "trust"],
        never,
        ErrorCode::Reserved,
        None,
    );
    refused(
        over(260., 200.),
        &["ui"],
        never,
        ErrorCode::NotGranted,
        Some("vcs-write"),
    );
    refused(over(410., 20.), &["ui"], never, ErrorCode::Undeclared, None);
    refused(over(710., 20.), &["ui"], never, ErrorCode::Invalid, None);
    // The middle of the panel, by a click and by the click that gives it the focus.
    let middle = click_at("panel", None, false);
    refused(
        middle.clone(),
        &["ui"],
        never,
        ErrorCode::NotGranted,
        Some("vcs-write"),
    );
    let press = Op::Act {
        target: Target::Locator(Locator::id("panel")),
        action: Action::Press {
            keys: "cmd-1".into(),
        },
        level: None,
        force: false,
    };
    refused(
        press,
        &["ui"],
        never,
        ErrorCode::NotGranted,
        Some("vcs-write"),
    );
    // `force` skips waiting, not the menu over the row.
    let under = click_at("row", None, true);
    refused(under, &["ui", "write"], 0, ErrorCode::Reserved, None);

    // With the right, and where nothing else lies, the click goes.
    let (r, n) = in_the_panel(middle, &["ui", "vcs-write"], never);
    assert!(r.unwrap()["effects"].to_string().contains("vcs-write"));
    assert_eq!(n, 1);
    let (r, n) = in_the_panel(over(10., 300.), &["ui"], never);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 1);
    let (r, n) = in_the_panel(click_at("row", None, true), &["ui"], never);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 1);
}

/// UISEC-22: a menu that opens while the row under it is highlighted gets no click.
#[test]
fn uisec22_what_comes_under_the_point_during_the_highlight() {
    let (r, n) = in_the_panel(click_at("row", None, false), &["ui", "write"], 200);
    assert_eq!(n, 0, "delivered: {r:?}");
    assert_eq!(r.unwrap_err().code, ErrorCode::Reserved);
}

/// A window with a dialog over the commit window: its Enter does `enter`, the focus is in it, or
/// at `keys` when no described element has it.
fn dialog_over(f: u64, enter: Option<KeyDoes>, keys: KeysAt) -> Tree {
    let mut b = TreeBuilder::new();
    let window = r(0., 0., 1280., 800.);
    for El(s, at) in commit_window() {
        b.push(s, at, at.intersect(&window));
    }
    if let Some(enter) = enter {
        let at = r(300., 100., 500., 300.);
        b.focus_in(b.len());
        let dialog = Semantics::new(Role::Dialog)
            .test_id("dialog")
            .takes(&["escape", "up"], KeyDoes::Effects(vec![Effect::None]))
            .takes(&["enter"], enter);
        b.push(dialog, at, Some(at));
    }
    b.keys_at(keys);
    b.finish(f)
}

/// Presses `keys` with `grants` in the window of `make`; the answer and how much was delivered.
fn pressed_in(
    keys: &str,
    grants: &[&str],
    mut make: impl FnMut(u64) -> Tree,
) -> (
    Result<serde_json::Value, ferris_idea_uidriver::UiError>,
    usize,
) {
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(grants);
    let id = engine
        .submit(WINDOW, request(press(keys), actor, g), start)
        .unwrap();
    let (done, commands, _) =
        run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
            make(f)
        });
    (done.expect("answered").reply.result, delivered(&commands))
}

/// UISEC-23 (SPEC-0319 v15 behaviour 56f): a key in a dialog needs the right of the control it
/// triggers, per class of effect; `write`, which Enter needs in an editor, neither suffices nor
/// is asked for.
#[test]
fn uisec23_a_dialogs_key_has_the_effect_of_its_button() {
    for effect in [
        Effect::VcsWrite,
        Effect::Remote,
        Effect::Run,
        Effect::Debug,
        Effect::Ssh,
        Effect::Http,
        Effect::Quit,
        Effect::Ports,
    ] {
        let right = effect.right().expect("a right of its own");
        let make = |f| {
            let does = KeyDoes::Effects(vec![effect]);
            dialog_over(f, Some(does), KeysAt::Elsewhere)
        };
        let (r, n) = pressed_in("enter", &["ui", "write"], make);
        let e = r.expect_err(right);
        assert_eq!((e.code, n), (ErrorCode::NotGranted, 0), "{e:?}");
        assert_eq!(e.right.as_deref(), Some(right));
        let (r, n) = pressed_in("enter", &["ui", right], make);
        assert_eq!(r.unwrap()["effects"], serde_json::json!([effect.name()]));
        assert_eq!(n, 1);
        // Escape and Up do nothing outside the window; a key the dialog does not name may do
        // any of it.
        let (r, n) = pressed_in("up escape", &["ui"], make);
        assert!(r.is_ok() && n == 2, "{r:?} {n}");
        let (r, n) = pressed_in("alt-f", &["ui", "write"], make);
        assert_eq!((r.unwrap_err().right.as_deref(), n), (Some(right), 0));
    }
    let all = &["ui", "write", "vcs-write", "run", "debug", "remote", "ssh"];
    for (does, code) in [
        (KeyDoes::Reserved(Reserved::Decision), ErrorCode::Reserved),
        (KeyDoes::Unknown, ErrorCode::Undeclared),
        (KeyDoes::Effects(vec![Effect::Trust]), ErrorCode::Reserved),
    ] {
        let (r, n) = pressed_in("enter", all, |f| {
            dialog_over(f, Some(does.clone()), KeysAt::Elsewhere)
        });
        assert_eq!((r.unwrap_err().code, n), (code, 0), "{does:?}");
    }
}

/// UISEC-23 (behaviour 56g): Enter is an editor's Enter only in an editor. Where a view that says
/// nothing has the focus — a new dialog nobody described — it is refused.
#[test]
fn uisec23_an_undescribed_view_takes_no_enter() {
    let all = &["ui", "write", "vcs-write", "run", "debug", "remote"];
    let (r, n) = pressed_in("enter", all, |f| dialog_over(f, None, KeysAt::Elsewhere));
    assert_eq!((r.unwrap_err().code, n), (ErrorCode::Undeclared, 0));
    let (r, n) = pressed_in("enter", all, |f| dialog_over(f, None, KeysAt::Editor));
    assert!(r.is_ok() && n == 1, "{r:?}");
    // With a modifier too, although the keymap knows a harmless action for it.
    let (r, n) = pressed_in("alt-enter", all, |f| {
        dialog_over(f, None, KeysAt::Elsewhere)
    });
    assert_eq!((r.unwrap_err().code, n), (ErrorCode::Undeclared, 0));
    // An action of the whole window is the same everywhere.
    let (r, n) = pressed_in("cmd-1", all, |f| dialog_over(f, None, KeysAt::Elsewhere));
    assert!(r.is_ok() && n == 1, "{r:?}");
}

/// UISEC-23 (behaviour 56h): each key of a call is judged by what is open when it goes; a dialog
/// that opens after the first key, or while the client's target is highlighted, takes none.
#[test]
fn uisec23_a_dialog_opened_meanwhile_takes_no_key() {
    let push = || KeyDoes::Effects(vec![Effect::VcsWrite]);
    let opens_at = |frame: u64| {
        move |f: u64| match f >= frame {
            true => dialog_over(f, Some(push()), KeysAt::Elsewhere),
            false => dialog_over(f, None, KeysAt::Editor),
        }
    };
    // The highlight ends at the 20th frame or so: the dialog is open before the first key.
    let (r, n) = pressed_in("enter", &["ui", "write"], opens_at(3));
    assert_eq!((r.unwrap_err().code, n), (ErrorCode::NotGranted, 0));
    // The first key opens it.
    let mut last = 0;
    let mut engine = Engine::new();
    let start = Instant::now();
    let (actor, g) = external(&["ui", "write"]);
    let id = engine
        .submit(WINDOW, request(press("cmd-1 enter"), actor, g), start)
        .unwrap();
    let mut sent = 0;
    let mut now = start;
    let mut answer = None;
    while answer.is_none() && last < 400 {
        last += 1;
        now += Duration::from_millis(16);
        let tree = match sent {
            0 => dialog_over(last, None, KeysAt::Editor),
            _ => dialog_over(last, Some(push()), KeysAt::Elsewhere),
        };
        let out = engine.frame(WINDOW, &tree, now, &FakeKeys);
        sent += delivered(&out.commands);
        answer = out.done.into_iter().find(|d| d.op == id);
    }
    let e = answer.expect("answered").reply.result.unwrap_err();
    assert_eq!((e.code, sent), (ErrorCode::NotGranted, 1), "{e:?}");
    assert!(e.hint.contains("`enter` was not delivered"), "{}", e.hint);
    assert_eq!(e.right, None, "nobody is asked: the call would go again");
}

/// A field with the focus in it or not, a dialog of the person's over it, and Commit.
fn field_window(f: u64, focused: bool, question: bool) -> Tree {
    let mut b = TreeBuilder::new();
    let window = r(0., 0., 1280., 800.);
    let field = Semantics::new(Role::TextInput)
        .name("Name")
        .test_id("name")
        .effects(&[Effect::Write]);
    if focused {
        b.focus_in(b.len());
    }
    b.push(field, r(10., 10., 200., 24.), Some(r(10., 10., 200., 24.)));
    if question {
        let question = Semantics::new(Role::AlertDialog)
            .name("Sure?")
            .modal()
            .reserved(Reserved::Decision);
        b.push(question, window, Some(window));
    }
    b.keys_at(KeysAt::Elsewhere);
    b.finish(f)
}

/// SPEC-0319 v23 behaviour 56h: `type` clicks the field, and its text goes a frame later, judged by
/// the window as the click left it. The answer names what was delivered, never the text.
#[test]
fn typed_text_is_judged_after_the_click_that_moves_the_focus() {
    for opens in [false, true] {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(&["ui", "write"]);
        let op = Op::Act {
            target: Target::Locator(Locator::parse("id=name").unwrap()),
            action: Action::Type {
                text: "TYPED".into(),
                clear: false,
            },
            level: None,
            force: false,
        };
        let id = engine.submit(WINDOW, request(op, actor, g), start).unwrap();
        let mut sent: Vec<Vec<Input>> = Vec::new();
        let mut answer = None;
        for f in 1..200 {
            let tree = field_window(f, !sent.is_empty(), opens && !sent.is_empty());
            let now = start + Duration::from_millis(16 * f);
            let out = engine.frame(WINDOW, &tree, now, &FakeKeys);
            for c in out.commands {
                if let Command::Deliver { inputs, .. } = c {
                    sent.push(inputs);
                }
            }
            answer = out.done.into_iter().find(|d| d.op == id);
            if answer.is_some() {
                break;
            }
        }
        let is_text = |i: &Input| matches!(i, Input::Text { .. });
        assert!(!sent[0].iter().any(is_text), "the click goes alone");
        let result = answer.expect("answered").reply.result;
        if opens {
            let e = result.unwrap_err();
            assert_eq!((e.code, sent.len()), (ErrorCode::Reserved, 1), "{e:?}");
            assert!(e.hint.contains("the text was not delivered"), "{}", e.hint);
            assert!(!e.hint.contains("nothing was delivered"), "{}", e.hint);
            assert!(!format!("{e:?}").contains("TYPED"), "{e:?}");
        } else {
            assert!(result.is_ok() && sent.len() == 2, "{result:?}");
            assert!(sent[1].iter().all(is_text));
        }
    }
}

/// SPEC-0319 v23 behaviour 56h: what became the person's or left the window during the highlight
/// gets no click, although it was allowed when the click was planned.
#[test]
fn a_click_is_judged_again_at_the_end_of_the_highlight() {
    for (gone, code) in [(false, ErrorCode::Reserved), (true, ErrorCode::Stale)] {
        let mut engine = Engine::new();
        let start = Instant::now();
        let (actor, g) = external(&["ui", "vcs-write"]);
        let id = engine
            .submit(WINDOW, request(click("id=commit-button"), actor, g), start)
            .unwrap();
        let (done, commands, _) =
            run_until_done(&mut engine, id, start, Duration::from_secs(2), |f, _| {
                let mut els = commit_window();
                if f > 5 && gone {
                    els.remove(1);
                } else if f > 5 {
                    let El(s, at) = els.remove(1);
                    els.insert(1, El(s.reserved(Reserved::Decision), at));
                }
                tree(f, els)
            });
        let e = done.expect("answered").reply.result.unwrap_err();
        assert_eq!((e.code, delivered(&commands)), (code, 0), "{e:?}");
    }
}

/// SPEC-0319 v23 behaviour 56h: the input of two clients never goes in the same frame, so the
/// second is judged by the window as the first left it.
#[test]
fn one_input_of_clients_goes_in_a_frame() {
    let mut engine = Engine::new();
    let start = Instant::now();
    let ids: Vec<u64> = (0..2)
        .map(|_| {
            let (actor, g) = external(&["ui", "vcs-write"]);
            let request = request(click("id=commit-button"), actor, g);
            engine.submit(WINDOW, request, start).unwrap()
        })
        .collect();
    let mut answered = 0;
    let mut all = 0;
    for f in 1..100u64 {
        let now = start + Duration::from_millis(16 * f);
        let out = engine.frame(WINDOW, &tree(f, commit_window()), now, &FakeKeys);
        assert!(delivered(&out.commands) <= 1, "frame {f}");
        all += delivered(&out.commands);
        answered += out.done.iter().filter(|d| ids.contains(&d.op)).count();
    }
    assert_eq!((all, answered), (2, 2));
}

/// SPEC-0319 v23 behaviour 56h: where the keys stand on something a client may not press itself, for
/// every kind of control and menu that has one, and where they do not.
#[test]
fn the_keys_stand_on_what_a_client_may_not_press() {
    let none = || KeyDoes::Effects(vec![Effect::None]);
    let button = || {
        Semantics::new(Role::Button)
            .name("B")
            .action(AxAction::Click)
            .effects(&[Effect::None])
    };
    // `node` has the window's focus, or says that it is focused; the client has `vcs-write`.
    let stands = |node: &Semantics, says: bool| {
        let mut b = TreeBuilder::new();
        let window = r(0., 0., 1280., 800.);
        if !says {
            b.focus_in(0);
        }
        b.push(node.clone().focused(says), window, Some(window));
        stands_out_of_reach(&b.finish(1), &Grants::of(&["ui", "vcs-write"]))
    };
    let menu = |does| {
        Semantics::new(Role::Menu)
            .takes(&["up", "down"], none())
            .takes(&["enter"], does)
    };
    let git = || button().effects(&[Effect::VcsWrite, Effect::Remote]);
    for says in [false, true] {
        for (node, lacks) in [
            (button().effects(&[Effect::Trust]), None),
            (button().reserved(Reserved::Decision), None),
            (button().reserved(Reserved::Trust), None),
            (button().reserved(Reserved::Settings), None),
            (button().reserved(Reserved::Keychain), None),
            (button().reserved(Reserved::Database), None),
            (
                button().takes(&["enter", "space"], KeyDoes::Reserved(Reserved::Decision)),
                None,
            ),
            // Nobody declared what it does.
            (Semantics::new(Role::Button).action(AxAction::Click), None),
            (button().effects(&[Effect::Write]), Some("write")),
            (git(), Some("remote")),
            (git().effects(&[Effect::Write, Effect::Trust]), None),
        ] {
            match stands(&node, says) {
                Some(Stands::OnControl { right, .. }) => assert_eq!(right, lacks, "{node:?}"),
                other => panic!("{node:?}: {other:?}"),
            }
        }
        for (does, right) in [
            (KeyDoes::Reserved(Reserved::Decision), None),
            (KeyDoes::Reserved(Reserved::Clipboard), None),
            (KeyDoes::Effects(vec![Effect::Trust]), None),
            (KeyDoes::Effects(vec![Effect::Write]), Some("write")),
        ] {
            assert_eq!(
                stands(&menu(does), says),
                Some(Stands::OnMenuItem { right })
            );
        }
        for node in [
            button(),
            button().effects(&[Effect::VcsWrite]),
            Semantics::new(Role::PasswordInput)
                .action(AxAction::Click)
                .secret()
                .reserved(Reserved::Secret),
            Semantics::new(Role::TextInput)
                .action(AxAction::Click)
                .takes(&["enter"], KeyDoes::Effects(vec![Effect::Trust])),
            menu(KeyDoes::Effects(vec![Effect::VcsWrite])),
            // Its own answers have the keys: the person's question as a whole.
            button().reserved(Reserved::Decision).modal(),
        ] {
            assert_eq!(stands(&node, says), None, "{node:?}");
        }
    }
}
