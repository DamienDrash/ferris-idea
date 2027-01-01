//! `SPEC-0388` AK-17 (behaviour 48a): in Settings a control that only the person presses takes no key of
//! a program, and none of the person's after a program's key until the person moved the keys themselves; a
//! click always answers.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_containers::devcontainer::{FEATURES_FILE, read_registries};
use ferris_idea_core::{ClaudeBackend, IdeSettings};
use ferris_idea_uidriver::action::Action;
use ferris_idea_uidriver::engine::Target;
use ferris_idea_uidriver::error::ErrorCode;
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::settings_model::Page;
use gpui::{TestAppContext, VisualTestContext};

use super::ai_assistant_handtests::{click, keys, settings, type_text};
use super::settings_ai_buttons::{Bench, dialog, focused, go_to};
use super::terminal_driver_rights::drive_on;

const KEEP: &str = "settings-exposes-keep";
const TURN_ON: &str = "settings-exposes-turn-on";

fn ide(bench: &Bench, cx: &mut VisualTestContext) -> IdeSettings {
    settings(bench, cx).read_with(cx, |v, _| v.ide().clone())
}

/// Keys another program sends.
fn program(cx: &mut VisualTestContext, strokes: &str) {
    semantics::synthesizing(|| keys(cx, strokes));
}

/// A program's Tab until `id` has the keys.
fn program_tabs_to(cx: &mut VisualTestContext, id: &str) {
    for _ in 0..12 {
        if focused(cx) == id {
            return;
        }
        program(cx, "tab");
    }
    panic!("Tab never reaches {id}, but {}", focused(cx));
}

fn says_led(bench: &Bench, cx: &mut VisualTestContext) {
    let said = settings(bench, cx).read_with(cx, |v, cx| v.status_text(cx).0);
    assert!(said.contains("A program moved the focus"), "{said}");
}

/// The question of a row that lowers security.
#[gpui::test]
fn a_program_does_not_choose_turn_on(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("led-exposing", Page::VersionControl, cx);
    let on = |cx: &mut VisualTestContext| ide(&bench, cx).ssh.allow_own_proxy_command;
    for key in ["enter", "space"] {
        settings(&bench, cx).update(cx, |v, cx| v.select_row(4, cx));
        keys(cx, "space");
        program(cx, "right");
        assert_eq!(focused(cx), TURN_ON);
        keys(cx, key);
        assert!(!on(cx), "{key} after a program's arrow");
        says_led(&bench, cx);
        assert_eq!(focused(cx), TURN_ON, "it still asks");
        program(cx, key);
        assert!(!on(cx), "a program's own {key}");
        // The person's own way, although a program asked the question.
        keys(cx, &format!("left right {key}"));
        assert!(on(cx), "the person's own arrow and {key}");
        keys(cx, "space");
        assert!(!on(cx));
    }
    program(cx, "space right");
    keys(cx, "enter");
    assert!(!on(cx), "a program asked and chose");
    click(cx, TURN_ON);
    assert!(on(cx), "the mouse alone");

    // Undo opens the door again.
    keys(cx, "space");
    assert!(!on(cx));
    program_tabs_to(cx, "settings-undo");
    keys(cx, "enter");
    assert!(!on(cx), "Undo");
    says_led(&bench, cx);
    keys(cx, "tab shift-tab");
    assert_eq!(focused(cx), "settings-undo", "it is still offered");
    keys(cx, "enter");
    assert!(on(cx), "the person's own way to Undo");
    let _ = std::fs::remove_dir_all(&base);
}

/// A program's own keys on Undo of a switch that lowers security, and the person's own ones.
#[gpui::test]
fn undo_and_revert_are_the_persons(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("led-undo", Page::VersionControl, cx);
    let on = |cx: &mut VisualTestContext| ide(&bench, cx).ssh.allow_own_proxy_command;
    click(cx, "settings-vcs-4");
    click(cx, TURN_ON);
    click(cx, "settings-vcs-4");
    assert!(!on(cx));
    program_tabs_to(cx, "settings-undo");
    program(cx, "enter");
    assert!(!on(cx), "a program's own Enter on Undo");
    click(cx, "settings-vcs-3");
    click(cx, "settings-vcs-4");
    click(cx, TURN_ON);
    program_tabs_to(cx, "settings-revert");
    program(cx, "enter");
    keys(cx, "space");
    assert!(on(cx), "Revert");
    keys(cx, "tab shift-tab");
    assert_eq!(focused(cx), "settings-revert");
    keys(cx, "enter");
    assert!(!on(cx), "the person's own way");

    // Reset Page… asks; its answer opens or closes the door too.
    click(cx, "settings-vcs-4");
    click(cx, TURN_ON);
    program_tabs_to(cx, "settings-restore-defaults");
    program(cx, "enter tab enter");
    assert_eq!(focused(cx), "settings-reset-page");
    keys(cx, "enter");
    assert!(on(cx), "Reset where a program led");
    says_led(&bench, cx);
    keys(cx, "shift-tab tab enter");
    assert!(!on(cx), "the person's own way to Reset");
    let _ = std::fs::remove_dir_all(&base);
}

/// The file that says which agents may start, and how Claude is connected.
#[gpui::test]
fn a_program_does_not_lead_on_the_ai_page(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("led-ai", Page::Ai, cx);
    let file = base.join("settings/agent-host.toml");
    go_to(&bench, cx, 19, "settings-ai-agents-edit-config");
    keys(cx, "enter");
    let create = "settings-ai-agents-create-config";
    assert_eq!(focused(cx), create);
    program(cx, "left right");
    assert_eq!(focused(cx), create);
    keys(cx, "enter");
    assert!(!file.exists(), "the person's Enter where a program led");
    says_led(&bench, cx);
    keys(cx, "left right enter");
    assert!(file.exists(), "the person's own way");

    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    let plan = |cx: &mut VisualTestContext| {
        settings(&bench, cx).read_with(cx, |v, _| v.claude_backend()) == ClaudeBackend::Plan
    };
    assert!(!plan(cx));
    settings(&bench, cx).update(cx, |v, cx| v.select_row(7, cx));
    keys(cx, "enter");
    program(cx, "left enter");
    assert!(!plan(cx), "a program's own keys");
    keys(cx, "enter");
    assert!(!plan(cx), "the person's Enter where a program led");
    keys(cx, "right left enter");
    assert!(plan(cx), "the person's own way");
    // Answered once, the row switches without a question.
    program(cx, "enter");
    assert!(plan(cx), "a program does not switch it");
    keys(cx, "enter");
    assert!(plan(cx), "nor the person where a program led");
    keys(cx, "up down enter");
    assert!(!plan(cx), "the person's own way back");

    // The item of Chat uses that connects Claude with a key.
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-codex");
    let uses = |cx: &mut VisualTestContext| ide(&bench, cx).ai.subscription;
    assert_eq!(uses(cx), "codex");
    settings(&bench, cx).update(cx, |v, cx| v.select_row(1, cx));
    keys(cx, "enter");
    program(cx, "up enter");
    assert_eq!(uses(cx), "codex", "a program's own Enter");
    keys(cx, "enter");
    assert_eq!(uses(cx), "codex", "the person's Enter where a program led");
    keys(cx, "up down enter");
    assert_eq!(uses(cx), "claude", "the person's own way");
    let _ = std::fs::remove_dir_all(&base);
}

/// A registry whose features may be installed.
#[gpui::test]
fn a_program_allows_no_registry(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("led-devc", Page::DevContainers, cx);
    let file = base.join("settings").join(FEATURES_FILE);
    let none = |why: &str| assert!(read_registries(&file).is_empty(), "{why}");
    click(cx, "settings-devc-registry-field");
    type_text(cx, "ghcr.io/devcontainers/features");
    program(cx, "enter");
    none("a program's Enter in the field");
    program(cx, "tab enter");
    none("a program's Enter on Add");
    keys(cx, "enter");
    none("the person's Enter where a program led");
    keys(cx, "shift-tab enter");
    let one = ["ghcr.io/devcontainers/features"];
    assert_eq!(read_registries(&file), one);
    // Its Remove, after the two switches.
    settings(&bench, cx).update(cx, |v, cx| v.select_row(2, cx));
    program(cx, "right enter");
    assert_eq!(focused(cx), "settings-row-remove-2");
    keys(cx, "enter");
    assert_eq!(read_registries(&file), one, "where a program led");
    keys(cx, "left right enter");
    none("the person's own way to Remove");
    let _ = std::fs::remove_dir_all(&base);
}

/// Installing a plugin, what it may do, and switching it on.
#[gpui::test]
fn a_program_installs_and_grants_no_plugin(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("led-plugins", Page::Plugins, cx);
    let (dir, file): (PathBuf, _) = (base.join("plugins"), base.join("marker.wasm"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&file, super::f080_window::marker_plugin("1.0")).unwrap();
    bench.update(cx, |b, cx| {
        b.set_plugins_dir(dir);
        b.reload_plugins(cx);
    });
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::Plugins, window, cx)
    });
    let view = settings(&bench, cx);
    view.update(cx, |v, cx| v.install_plugin(&file, cx));
    program(cx, "space down");
    keys(cx, "space enter");
    assert!(view.read_with(cx, |v, _| v.review_grants().is_empty()
        && v.plugins().is_empty()));
    says_led(&bench, cx);
    keys(cx, "tab enter");
    assert_eq!(view.read_with(cx, |v, _| v.plugins().len()), 1);

    let granted =
        |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.plugin_granted("marker"));
    view.update(cx, |v, cx| v.select_row(0, cx));
    assert!(!granted(cx));
    program(cx, "space");
    assert!(!granted(cx), "a program's own Space on the row");
    for _ in 0..4 {
        if focused(cx) == "settings-row-grant-0" {
            break;
        }
        program(cx, "right");
    }
    assert_eq!(focused(cx), "settings-row-grant-0");
    program(cx, "enter");
    assert!(!granted(cx), "a program's own Enter on the button");
    keys(cx, "enter");
    assert!(!granted(cx), "the person's Enter where a program led");
    keys(cx, "left right enter");
    assert!(granted(cx), "the person's own way");
    // Space and Enter on the row itself: the rights, and on or off.
    let enabled = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.plugins()[0].enabled);
    program(cx, "left left left left enter space");
    assert!(granted(cx) && enabled(cx), "a program's own keys");
    keys(cx, "enter space");
    assert!(granted(cx) && enabled(cx), "where a program led");
    keys(cx, "left space");
    assert!(!granted(cx), "the person's own Space");
    keys(cx, "enter");
    assert!(!enabled(cx), "the person's own Enter");
    let _ = std::fs::remove_dir_all(&base);
}

/// The driver's engine alone, without the application, which refuses every call while Settings is open
/// (`SPEC-0319` behaviour 56h, `ui_driver_person_tests`): should an arrow still get here, it leads nobody.
#[gpui::test]
fn a_client_of_the_driver_does_not_lead_to_turn_on(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("led-driver", Page::VersionControl, cx);
    let on = |cx: &mut VisualTestContext| ide(&bench, cx).ssh.allow_own_proxy_command;
    settings(&bench, cx).update(cx, |v, cx| v.select_row(4, cx));
    keys(cx, "space");
    assert_eq!(focused(cx), KEEP);
    let press = |key: &str| Action::Press { keys: key.into() };
    let arrow = drive_on(cx, Target::Window, press("right"), &["ui"]);
    println!("PROBE settings, the right ui alone: {arrow:?}");
    if arrow.is_err() {
        drive_on(cx, Target::Window, press("right"), &["ui", "write", "run"]).unwrap();
    }
    assert_eq!(focused(cx), TURN_ON);
    for key in ["enter", "space"] {
        let got = drive_on(cx, Target::Window, press(key), &["ui", "write", "run"]);
        assert_eq!(got, Err(ErrorCode::Reserved), "{key}");
        keys(cx, key);
        assert!(!on(cx), "the person's {key} where a client led");
    }
    says_led(&bench, cx);
    keys(cx, "left right enter");
    assert!(on(cx), "the person's own way");
    let _ = std::fs::remove_dir_all(&base);
}

/// The address text goes to.
#[gpui::test]
fn a_program_takes_no_address(cx: &mut TestAppContext) {
    const ONE: &str = "http://127.0.0.1:9/one";
    let (base, bench, cx) = dialog("led-address", Page::Ai, cx);
    let saved = |cx: &mut VisualTestContext| ide(&bench, cx).ai.endpoint;
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-endpoint");
    click(cx, "settings-ai-field-Endpoint");
    type_text(cx, ONE);
    keys(cx, "enter");
    assert_eq!(focused(cx), KEEP);
    program(cx, "right enter");
    assert_eq!(saved(cx), "", "a program's own keys");
    assert_eq!(focused(cx), TURN_ON);
    keys(cx, "enter");
    assert_eq!(saved(cx), "", "the person's Enter where a program led");
    keys(cx, "left right enter");
    assert_eq!(saved(cx), ONE, "the person's own way");
    let _ = std::fs::remove_dir_all(&base);
}
