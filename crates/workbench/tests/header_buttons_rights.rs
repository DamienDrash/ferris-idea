//! `SPEC-0061` v28 behaviour 76 with `SPEC-0319` behaviour 35: an external client that presses Save,
//! Run, Debug or Stop in the header gets through the same checks, with the same answer, as one that
//! invokes the action by its name; the project's safe mode refuses both alike. A test binary of its
//! own, because safe mode is switched on for the whole process.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_uidriver::UiCommand;
use ferris_idea_uidriver::action::{Action, Button, Input, KeyPress};
use ferris_idea_uidriver::command::authorize_command;
use ferris_idea_uidriver::engine::{Command, Engine, Keys, Op, Request, Target};
use ferris_idea_uidriver::error::{ErrorCode, UiError};
use ferris_idea_uidriver::locator::Locator;
use ferris_idea_uidriver::security::{Actor, Grants, effects_of_action, reserved_action};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics;
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

struct NoKeys;

impl Keys for NoKeys {
    fn actions_for(&self, _: &KeyPress) -> Vec<String> {
        Vec::new()
    }
}

fn agent() -> Actor {
    Actor::External {
        client: "test".into(),
        session: "s".into(),
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Presses the button `id` as an external client with `rights`, through the driver's engine.
fn press(cx: &mut VisualTestContext, id: &str, rights: &[&str]) -> Result<(), UiError> {
    let mut engine = Engine::new();
    let window = cx.update(|window, _| semantics::window_id(window));
    let request = Request {
        op: Op::Act {
            target: Target::Locator(Locator::id(id)),
            action: Action::Click {
                button: Button::Left,
                count: 1,
                modifiers: Vec::new(),
                position: None,
            },
            level: None,
            force: false,
        },
        actor: agent(),
        grants: Grants::of(rights),
        timeout: Duration::from_secs(10),
        cancel: None,
    };
    let op = engine.submit(window, request, Instant::now())?;
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        draw(cx);
        let tree = cx
            .update(|window, _| semantics::tree(semantics::window_id(window)))
            .expect("a tree");
        let out = engine.frame(window, &tree, Instant::now(), &NoKeys);
        for command in out.commands {
            let Command::Deliver { inputs, .. } = command else {
                continue;
            };
            for input in inputs {
                if let Input::PointerDown { x, y, .. } = input {
                    cx.simulate_mouse_down(
                        point(px(x), px(y)),
                        MouseButton::Left,
                        Modifiers::none(),
                    );
                } else if let Input::PointerUp { x, y, .. } = input {
                    cx.simulate_mouse_up(point(px(x), px(y)), MouseButton::Left, Modifiers::none());
                }
            }
        }
        if let Some(done) = out.done.into_iter().find(|d| d.op == op) {
            draw(cx);
            return done.reply.result.map(|_| ());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the driver call timed out");
}

/// Invokes the action `id` by name as `invoke` does: its checks, then the window.
fn invoke(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    id: &str,
    rights: &[&str],
) -> Result<(), UiError> {
    let action = id.to_owned();
    authorize_command(&agent(), &UiCommand::Invoke { action }, &Grants::of(rights))?;
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    draw(cx);
    Ok(())
}

/// What the window says, in its status bar or as the state of the debug session.
fn said(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        let note = b.status_note().unwrap_or_default().to_owned();
        let state = b.debug_view().map(|v| format!("{:?}", v.read(cx).state()));
        match state {
            Some(state) if note.is_empty() && state.starts_with("Ended") => state,
            _ => note,
        }
    })
}

/// The same when `done` holds, or after a while.
fn until(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    done: impl Fn(&str) -> bool,
) -> String {
    let mut note = String::new();
    for _ in 0..300 {
        cx.executor().advance_clock(Duration::from_millis(100));
        draw(cx);
        note = said(bench, cx);
        if done(&note) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    note
}

fn forget(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update(cx, |b, cx| b.set_answer(String::new(), cx));
}

fn project() -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("ferris-header-rights-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let mark = dir.join("ran");
    let run = format!(
        "[[run]]\nname = \"mark\"\ncommand = [\"sh\", \"-c\", \"echo x >> '{}'; exec sleep 60\"]\n",
        mark.display()
    );
    std::fs::write(dir.join("project/.ferris-idea/run.toml"), run).unwrap();
    std::fs::write(dir.join("project/a.txt"), "one\n").unwrap();
    (dir, mark)
}

fn text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

#[gpui::test]
fn a_header_button_is_checked_as_its_action(cx: &mut TestAppContext) {
    ferris_idea_core::trust::enforce();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let (dir, mark) = project();
    let root = dir.join("project");
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let (bench, cx) = cx.add_window_view(|_, cx| WorkbenchView::new(&root, cx));
    cx.simulate_resize(gpui::size(px(1400.), px(900.)));
    let file = root.join("a.txt");
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    draw(cx);
    cx.simulate_input("x");
    draw(cx);
    assert!(bench.read_with(cx, |b, _| b.safe_mode()));

    // The same refusal, naming the same right, whatever is missing; nothing has happened.
    let same_refusals = |cx: &mut VisualTestContext, id: &str, action: &str, right: &str| {
        let node = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
            let node = tree.iter().find(|n| n.test_id() == Some(id));
            node.map(|n| (n.effects.clone(), n.reserved))
        });
        let declared = (effects_of_action(action), reserved_action(action));
        assert_eq!(node.expect(id), declared, "{id} says what {action} does");
        let others = ["ui", "write", "run", "debug", "vcs-write"];
        let others: Vec<&str> = others.into_iter().filter(|r| *r != right).collect();
        for rights in [&[][..], &["ui"], &[right], &others] {
            let button = press(cx, id, rights).expect_err(id);
            let named = invoke(&bench, cx, action, rights).expect_err(action);
            assert_eq!(button.code, ErrorCode::NotGranted, "{id} {rights:?}");
            assert_eq!(
                (button.code, button.right),
                (named.code, named.right),
                "{id} {rights:?}"
            );
        }
    };
    same_refusals(cx, "save-button", "SaveAll", "write");
    same_refusals(cx, "run-button", "Run", "run");
    same_refusals(cx, "debug-button", "Debug", "debug");
    assert_eq!(text(&file), "one\n");

    // Safe mode: the right is there, the project is not trusted.
    for (id, action, right) in [
        ("run-button", "Run", "run"),
        ("debug-button", "Debug", "debug"),
    ] {
        let rights = ["ui", right];
        forget(&bench, cx);
        press(cx, id, &rights).unwrap();
        let button = until(&bench, cx, |n| !n.is_empty());
        forget(&bench, cx);
        invoke(&bench, cx, action, &rights).unwrap();
        let named = until(&bench, cx, |n| !n.is_empty());
        assert!(!button.is_empty(), "{id} says why");
        assert_eq!(button, named, "{id}");
        // Without the debug adapter the window says that first, to both alike.
        let refused = button.to_lowercase().contains("trust");
        assert!(refused || button.starts_with("Cannot debug"), "{button}");
    }
    assert!(!mark.exists(), "nothing was started");

    // The same presses reach their action when nothing forbids it.
    press(cx, "save-button", &["ui", "write"]).unwrap();
    assert_eq!(text(&file), "xone\n");
    ferris_idea_core::trust::trust_for_process(&root);
    press(cx, "run-button", &["ui", "run"]).unwrap();
    until(&bench, cx, |_| mark.exists());
    assert_eq!(text(&mark), "x\n", "started once");
    draw(cx);
    same_refusals(cx, "stop-button", "Stop", "run");
    press(cx, "stop-button", &["ui", "run"]).unwrap();
    let gone = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
            tree.iter().all(|n| n.test_id() != Some("stop-button"))
        })
    };
    for _ in 0..300 {
        until(&bench, cx, |_| true);
        if gone(cx) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(gone(cx), "Stop stopped it");
    let _ = std::fs::remove_dir_all(&dir);
}
