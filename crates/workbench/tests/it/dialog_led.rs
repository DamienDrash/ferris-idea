//! `SPEC-0376` AK-15 (behaviour 14a): where a program moved the focus in a dialog, the person's next key
//! decides nothing; after the person's own Tab it does, and a click always does.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_pairing::fingerprint;
use ferris_idea_uidriver::action::Action;
use ferris_idea_uidriver::engine::Target;
use ferris_idea_uidriver::error::ErrorCode;
use ferris_idea_workbench::pair_device_model::Step;
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, TestAppContext, VisualTestContext};

use super::pair_device_window::{
    CHILD, checked, click, device_reads_code, in_a_child, menu, node, open, private, until, visual,
};
use super::pair_dialog_keys::{focused, keys, settle, step};
use super::terminal_driver_rights::drive_on;

#[test]
fn no_key_decides_where_a_program_led() {
    in_a_child("dialog_led::led_child");
}

#[test]
fn no_key_confirms_the_digits_where_a_program_led() {
    in_a_child("dialog_led::led_digits_child");
}

/// A program's keys, which move the focus to `to`.
fn led(program: &str, to: &str, cx: &mut VisualTestContext) {
    semantics::synthesizing(|| cx.simulate_keystrokes(program));
    assert_eq!(focused(cx), to, "a program moves the focus");
    settle(cx);
}

/// The status bar says why the person's key did nothing.
fn said(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    let note = bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned());
    assert!(note.contains("A program moved the focus"), "{note}");
}

#[gpui::test]
fn led_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let bench = open(&private(&root.join("inproc")), true, cx);
    let cx = visual(&bench, cx);

    menu("Remote.PairDevice", cx);
    led("shift-tab", "pair-start", cx);
    keys("enter", cx);
    assert_eq!(step(&bench, cx), Some(Step::Setup), "nothing listens");
    said(&bench, cx);
    led("tab", "pair-network", cx);
    keys("space", cx);
    assert_eq!(checked("pair-network", cx), Some(false));
    // The person's own way to the button.
    keys("shift-tab enter", cx);
    assert_eq!(step(&bench, cx), Some(Step::Waiting));

    let (_, device, id, pending) = device_reads_code(&bench, &root.join("one"), "one", cx);
    let paired = std::thread::spawn(move || pending.confirm(&device).is_ok());
    led("tab", "pair-match", cx);
    // The mouse alone still answers.
    click("pair-match", cx);
    until(cx, "the rights are asked", |cx| {
        node("pair-confirm", cx).is_some()
    });

    led("tab", "pair-right-edit", cx);
    keys("space", cx);
    assert_eq!(checked("pair-right-edit", cx), Some(false));
    led("shift-tab shift-tab", "pair-confirm", cx);
    keys("enter", cx);
    assert!(matches!(step(&bench, cx), Some(Step::Rights { .. })));
    click("pair-confirm", cx);
    assert!(paired.join().unwrap());

    // The device list: a right is granted by the person only.
    menu("Remote.Devices", cx);
    let fp = fingerprint(&id.public);
    let edit = format!("device-right-{fp}-edit");
    click(&format!("device-rights-{fp}"), cx);
    assert_eq!(checked(&edit, cx), Some(false));
    until(cx, "a program reaches the right", |cx| {
        semantics::synthesizing(|| cx.simulate_keystrokes("tab"));
        focused(cx) == edit
    });
    settle(cx);
    keys("space", cx);
    assert_eq!(checked(&edit, cx), Some(false), "nothing is granted");
    said(&bench, cx);
    keys("tab shift-tab space", cx);
    assert_eq!(checked(&edit, cx), Some(true));
    // What takes a right away is not kept for the person.
    led("tab shift-tab", &edit, cx);
    keys("space", cx);
    assert_eq!(checked(&edit, cx), Some(false));
    led("tab shift-tab", &edit, cx);
    click(&edit, cx);
    assert_eq!(checked(&edit, cx), Some(true), "a click grants");
}

/// A program's own Enter is refused, and so is the person's until they moved the focus themselves.
#[gpui::test]
fn led_digits_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let bench = open(&private(&root.join("inproc")), true, cx);
    let cx = visual(&bench, cx);

    menu("Remote.PairDevice", cx);
    click("pair-start", cx);
    let (_, device, _, pending) = device_reads_code(&bench, &root.join("one"), "one", cx);
    let refused = std::thread::spawn(move || pending.confirm(&device).is_err());
    assert_eq!(focused(cx), "pair-mismatch");
    // A client of the UI driver does not get that far: nobody declares what Tab does here.
    let press = |keys: &str| Action::Press { keys: keys.into() };
    let tab = drive_on(cx, Target::Window, press("tab"), &["ui", "write", "run"]);
    assert_eq!(tab, Err(ErrorCode::Undeclared));
    led("tab", "pair-match", cx);
    let enter = drive_on(cx, Target::Window, press("enter"), &["ui"]);
    assert_eq!(enter, Err(ErrorCode::Reserved));
    for key in ["enter", "space"] {
        keys(key, cx);
        let asks = matches!(step(&bench, cx), Some(Step::Digits { .. }));
        assert!(asks, "the person's {key} confirms nothing");
    }
    said(&bench, cx);
    keys("tab shift-tab enter", cx);
    until(cx, "the person's own way confirms", |cx| {
        node("pair-rights-cancel", cx).is_some()
    });
    click("pair-rights-cancel", cx);
    assert!(refused.join().unwrap());
}
