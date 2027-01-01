//! `SPEC-0319` behaviour 35 with `SPEC-0357` v5.7 behaviour 35: what an external client of the UI
//! driver types into a terminal tab runs as a command there, so typing into the terminal (text,
//! Return or any other key) needs the right `run`, as starting a program does; `ui` alone is
//! refused and nothing reaches the shell. The person's own keyboard is unchanged.

#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use ferris_idea_uidriver::action::{Action, Input, KeyPress, Modifier};
use ferris_idea_uidriver::engine::{Command as DriverCommand, Engine, Keys, Op, Request, Target};
use ferris_idea_uidriver::error::ErrorCode;
use ferris_idea_uidriver::locator::Locator;
use ferris_idea_uidriver::security::{Actor, Grants};
use ferris_idea_workbench::semantics;
use gpui::{TestAppContext, VisualTestContext};

use super::ai_assistant_handtests::{draw, harness, typed, until, window, workspace};

/// The keymap in use, as the application's driver host asks it.
struct KeymapKeys;

impl Keys for KeymapKeys {
    fn actions_for(&self, key: &KeyPress) -> Vec<String> {
        let has = |m| key.modifiers.contains(&m);
        let Some(stroke) = ferris_idea_ui::keymap::Keystroke::from_platform(
            &key.key,
            has(Modifier::Ctrl),
            has(Modifier::Alt),
            has(Modifier::Shift),
            has(Modifier::Cmd),
        ) else {
            return Vec::new();
        };
        ferris_idea_workbench::keymaps::current()
            .actions_for(&stroke, None)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }
}

/// Runs `action` on the terminal as an external client with `rights`, delivering what the engine
/// plans; the error code when it is refused.
fn drive(cx: &mut VisualTestContext, action: Action, rights: &[&str]) -> Result<(), ErrorCode> {
    let terminal = Target::Locator(Locator::id("terminal-view"));
    drive_on(cx, terminal, action, rights)
}

/// The same on `target`; the window sees the input as the driver's.
pub(super) fn drive_on(
    cx: &mut VisualTestContext,
    target: Target,
    action: Action,
    rights: &[&str],
) -> Result<(), ErrorCode> {
    let mut engine = Engine::new();
    let wid = cx.update(|window, _| semantics::window_id(window));
    let request = Request {
        op: Op::Act {
            target,
            action,
            level: None,
            force: false,
        },
        actor: Actor::External {
            client: "test".into(),
            session: "s".into(),
        },
        grants: Grants::of(rights),
        timeout: Duration::from_secs(10),
        cancel: None,
    };
    let id = engine
        .submit(wid, request, Instant::now())
        .map_err(|e| e.code)?;
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        draw(cx);
        let tree = cx
            .update(|window, _| semantics::tree(semantics::window_id(window)))
            .expect("the window has a semantic tree");
        let out = engine.frame(wid, &tree, Instant::now(), &KeymapKeys);
        for cmd in out.commands {
            if let DriverCommand::Deliver { inputs, .. } = cmd {
                for input in inputs {
                    semantics::synthesizing(|| match input {
                        Input::Key(k) => cx.simulate_keystrokes(&k.to_text()),
                        Input::Text { text } => cx.simulate_input(&text),
                        _ => {}
                    });
                }
            }
        }
        if let Some(done) = out.done.into_iter().find(|d| d.op == id) {
            draw(cx);
            return done.reply.result.map(|_| ()).map_err(|e| e.code);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the driver call timed out");
}

fn type_text(text: &str) -> Action {
    Action::Type {
        text: text.to_owned(),
        clear: false,
    }
}

fn press(keys: &str) -> Action {
    Action::Press {
        keys: keys.to_owned(),
    }
}

#[gpui::test]
fn typing_into_the_terminal_needs_the_run_right(cx: &mut TestAppContext) {
    let root = workspace("terminal-driver-rights", &[]);
    let mut s = ferris_idea_core::IdeSettings::default();
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    bench.update_in(cx, |b, window, cx| b.new_terminal_tab(window, cx));
    draw(cx);
    let marker = format!("drv-{}", std::process::id());

    // `ui` alone: neither text nor Return nor another key reaches the shell.
    let ui = ["ui"];
    assert_eq!(
        drive(cx, type_text(&format!("claude {marker}-ui\n")), &ui),
        Err(ErrorCode::NotGranted)
    );
    assert_eq!(
        drive(cx, type_text(&format!("claude {marker}-ui")), &ui),
        Err(ErrorCode::NotGranted)
    );
    assert_eq!(drive(cx, press("enter"), &ui), Err(ErrorCode::NotGranted));
    assert_eq!(drive(cx, press("ctrl-c"), &ui), Err(ErrorCode::NotGranted));

    // With `run` the same typing is a command, as `terminal_command` runs one.
    let run = ["ui", "run"];
    assert_eq!(
        drive(cx, type_text(&format!("echo {marker}-run")), &run),
        Ok(())
    );
    assert_eq!(drive(cx, press("enter"), &run), Ok(()));
    until(cx, 10, "the shell got the line typed with run", |_| {
        typed().contains(&format!("echo {marker}-run"))
    });

    // The person's own keyboard is unchanged.
    cx.simulate_input(&format!("echo {marker}-person"));
    cx.simulate_keystrokes("enter");
    until(cx, 10, "the shell got the person's line", |_| {
        typed().contains(&format!("echo {marker}-person"))
    });
    assert!(
        !typed().contains(&format!("{marker}-ui")),
        "nothing typed with ui alone reached the shell"
    );
    let _ = std::fs::remove_dir_all(&root);
}
