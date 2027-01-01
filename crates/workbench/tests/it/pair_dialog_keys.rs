//! `SPEC-0376` AK-13 (behaviour 14a): the pairing dialog and the device list with keys only and
//! with clicks only. No key confirms the digits, the rights or a revocation by default.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_pairing::{Side, Store, fingerprint};
use ferris_idea_workbench::pair_device_model::Step;
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, KeyDownEvent, Keystroke, TestAppContext, VisualTestContext};

use super::pair_device_window::{
    CHILD, checked, click, device_reads_code, in_a_child, menu, node, open, private, until, visual,
};

#[test]
fn both_dialogs_work_with_keys_only_and_with_clicks_only() {
    in_a_child("pair_dialog_keys::pair_keys_child");
}

/// The test id of the focused control.
pub(super) fn focused(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let on = tree.focused().and_then(|n| n.test_id());
        // A screen reader announces the same one (SPEC-0319 behaviour 45); outside the dialog it is
        // the editor, which describes itself (behaviour 45f).
        let told = tree.announced().and_then(|n| n.test_id());
        match on {
            Some(_) => assert_eq!(told, on),
            None => assert!(matches!(told, None | Some("editor")), "{told:?}"),
        }
        on.unwrap_or_default().to_owned()
    })
}

pub(super) fn keys(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// Key repeat of Enter and Space.
pub(super) fn held(cx: &mut VisualTestContext) {
    for key in ["enter", "space"] {
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
    }
    cx.run_until_parked();
}

/// Waits out the second in which a changed dialog takes no Space and Enter.
pub(super) fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(1100));
}

pub(super) fn step(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<Step> {
    cx.run_until_parked();
    bench.read_with(cx, |b, _| b.pair_dialog_model().map(|m| m.step.clone()))
}

fn asks_digits(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> bool {
    matches!(step(bench, cx), Some(Step::Digits { .. }))
}

fn stored(root: &Path) -> usize {
    let store = Store::open_file(Side::Serve, &root.join("config/remote")).unwrap();
    store.devices().unwrap().len()
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn pair_keys_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    crate::a_language_of_the_run::speak();
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let bench = open(&private(&root.join("inproc")), true, cx);
    let vcx = visual(&bench, cx);
    enter_does_not_confirm_the_digits(&bench, &root, vcx);
    let fp = keys_pair_a_device(&bench, &root, vcx);
    keys_change_and_revoke_it(&bench, &fp, vcx);
    clicks_refuse_keep_and_leave(&bench, &root, vcx);
}

#[test]
fn keys_from_outside_the_dialog_confirm_nothing() {
    in_a_child("pair_dialog_keys::pair_outside_child");
}

/// `SPEC-0275` behaviour 28e with this dialog: the focus is in the editor below, and a key that
/// comes back to the dialog is still a held key or a program's.
#[gpui::test]
fn pair_outside_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let project = private(&root.join("inproc"));
    let bench = open(&project, true, cx);
    let vcx = visual(&bench, cx);
    bench.update_in(vcx, |b, window, cx| {
        b.open(&project.join("project/a.txt"), window, cx)
    });
    vcx.run_until_parked();
    let outside = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
        cx.run_until_parked();
        assert!(!focused(cx).starts_with("pair-"), "the focus is outside");
    };
    let program = |key: &'static str, cx: &mut VisualTestContext| {
        let key = Keystroke::parse(key).unwrap();
        cx.update(|window, cx| semantics::synthesizing(|| window.dispatch_keystroke(key, cx)));
        cx.run_until_parked();
    };

    menu("Remote.PairDevice", vcx);
    click("pair-start", vcx);
    let (_, device, _, pending) = device_reads_code(&bench, &root.join("one"), "one", vcx);
    let refused = std::thread::spawn(move || pending.confirm(&device).is_err());
    settle(vcx);
    outside(vcx);
    held(vcx);
    assert!(asks_digits(&bench, vcx), "a held key");
    for key in ["enter", "space"] {
        outside(vcx);
        program(key, vcx);
        assert!(asks_digits(&bench, vcx), "a program's {key}");
        // One meant for the editor answers nothing either; it only brings the focus back.
        outside(vcx);
        keys(key, vcx);
        assert!(asks_digits(&bench, vcx), "{key} typed for the editor");
    }
    // Tab brings the focus back to a control; there the same keys still confirm nothing.
    outside(vcx);
    keys("tab", vcx);
    assert_eq!(focused(vcx), "pair-match");
    held(vcx);
    program("enter", vcx);
    program("space", vcx);
    assert!(asks_digits(&bench, vcx), "on They match");
    outside(vcx);
    keys("escape", vcx);
    assert_eq!(step(&bench, vcx), None, "Escape closes from outside");
    assert!(refused.join().unwrap(), "and declines the device");
    assert_eq!(stored(&root), 0);
    menu("Remote.AccessOff", vcx);

    // Each of the two dialogs takes the place of the other.
    menu("Remote.PairDevice", vcx);
    menu("Remote.Devices", vcx);
    assert_eq!(step(&bench, vcx), None);
    assert!(bench.read_with(vcx, |b, _| b.devices_shown().is_some()));
    menu("Remote.PairDevice", vcx);
    assert_eq!(step(&bench, vcx), Some(Step::Setup));
    assert!(bench.read_with(vcx, |b, _| b.devices_shown().is_none()));
    click("pair-cancel", vcx);
}

/// Set-up by keys; the digits open on the refusing answer, which Enter presses.
fn enter_does_not_confirm_the_digits(
    bench: &Entity<WorkbenchView>,
    root: &Path,
    vcx: &mut VisualTestContext,
) {
    menu("Remote.PairDevice", vcx);
    assert_eq!(focused(vcx), "pair-network");
    keys("space", vcx);
    assert_eq!(checked("pair-network", vcx), Some(true));
    keys("enter", vcx);
    assert_eq!(checked("pair-network", vcx), Some(true), "Space only");
    keys("space", vcx);
    assert_eq!(checked("pair-network", vcx), Some(false));
    for id in ["pair-use-qr", "pair-cancel", "pair-start", "pair-network"] {
        keys("tab", vcx);
        assert_eq!(focused(vcx), id);
    }
    keys("shift-tab", vcx);
    assert_eq!(focused(vcx), "pair-start", "back, around the end");
    held(vcx);
    assert_eq!(
        step(bench, vcx),
        Some(Step::Setup),
        "key repeat starts nothing"
    );
    keys("enter", vcx);
    // The same key again, meant for the button before, does not close the dialog.
    keys("enter", vcx);
    assert_eq!(step(bench, vcx), Some(Step::Waiting));
    assert_eq!(focused(vcx), "pair-close");

    let (_, device, _, pending) = device_reads_code(bench, &root.join("one"), "one", vcx);
    let answer = std::thread::spawn(move || pending.confirm(&device).is_err());
    assert_eq!(focused(vcx), "pair-mismatch");
    keys("enter", vcx);
    keys("space", vcx);
    held(vcx);
    assert!(asks_digits(bench, vcx), "at once, nothing is answered");
    settle(vcx);
    held(vcx);
    assert!(asks_digits(bench, vcx), "a held key answers nothing");
    keys("enter", vcx);
    assert!(answer.join().unwrap(), "Enter declined the device");
    assert!(matches!(step(bench, vcx), Some(Step::Ended(_))));
    assert_eq!(stored(root), 0);
    assert_eq!(focused(vcx), "pair-close");
    settle(vcx);
    keys("enter", vcx);
    assert_eq!(step(bench, vcx), None);
    menu("Remote.AccessOff", vcx);
}

/// A pairing with keys only: the focus is moved to *They match* and to *Pair*.
fn keys_pair_a_device(
    bench: &Entity<WorkbenchView>,
    root: &Path,
    vcx: &mut VisualTestContext,
) -> String {
    menu("Remote.PairDevice", vcx);
    keys("shift-tab shift-tab", vcx);
    assert_eq!(focused(vcx), "pair-cancel", "one before Start Pairing");
    keys("tab space", vcx);
    copy_puts_the_code_on_the_clipboard(vcx);
    let (_, device, id, pending) = device_reads_code(bench, &root.join("two"), "two", vcx);
    let paired = std::thread::spawn(move || pending.confirm(&device).is_ok());
    // Tab and Enter typed for the step before do not confirm either.
    keys("tab enter", vcx);
    assert_eq!(focused(vcx), "pair-match");
    assert!(asks_digits(bench, vcx));
    settle(vcx);
    held(vcx);
    assert!(asks_digits(bench, vcx), "a held key does not confirm");
    vcx.update(|window, cx| {
        semantics::synthesizing(|| {
            window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx)
        })
    });
    assert!(
        asks_digits(bench, vcx),
        "the UI driver's key does not confirm"
    );
    keys("enter", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-confirm", cx).is_some()
    });
    assert_eq!(focused(vcx), "pair-rights-cancel");
    keys("enter", vcx);
    settle(vcx);
    held(vcx);
    assert!(matches!(step(bench, vcx), Some(Step::Rights { .. })));
    keys("tab", vcx);
    assert_eq!(focused(vcx), "pair-right-edit", "`view` is fixed, no stop");
    held(vcx);
    assert_eq!(checked("pair-right-edit", vcx), Some(false));
    keys("space", vcx);
    assert_eq!(checked("pair-right-edit", vcx), Some(true));
    keys("shift-tab shift-tab", vcx);
    assert_eq!(focused(vcx), "pair-confirm");
    keys("enter", vcx);
    assert!(paired.join().unwrap());
    until(vcx, "the dialog says it is paired", |cx| {
        node("pair-result", cx).is_some()
    });
    keys("escape", vcx);
    assert_eq!(step(bench, vcx), None);
    fingerprint(&id.public)
}

/// *Copy* by key and by click, on the clipboard of the test platform.
fn copy_puts_the_code_on_the_clipboard(vcx: &mut VisualTestContext) {
    until(vcx, "the code is shown", |cx| {
        node("pair-code", cx).is_some()
    });
    let (_, code) = node("pair-code", vcx).unwrap();
    let copied = |cx: &mut VisualTestContext| {
        let item = cx.read_from_clipboard();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("before".into()));
        item.and_then(|i| i.text()).unwrap_or_default()
    };
    copied(vcx);
    settle(vcx);
    keys("shift-tab", vcx);
    assert_eq!(focused(vcx), "pair-copy");
    keys("space", vcx);
    assert_eq!(copied(vcx), code);
    click("pair-copy", vcx);
    assert_eq!(copied(vcx), code);
}

/// The device list with keys only: rights, *Revoke* that asks, Turn Remote Access Off.
fn keys_change_and_revoke_it(bench: &Entity<WorkbenchView>, fp: &str, vcx: &mut VisualTestContext) {
    let edit = format!("device-right-{fp}-edit");
    let (keep, revoke) = (format!("device-keep-{fp}"), format!("device-revoke-{fp}"));
    let listed =
        |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.devices_shown().map(|d| d.len()));
    menu("Remote.Devices", vcx);
    assert_eq!(focused(vcx), "devices-close");
    keys("tab", vcx);
    assert_eq!(focused(vcx), format!("device-rights-{fp}"));
    keys("enter tab", vcx);
    assert_eq!(focused(vcx), format!("device-log-{fp}"));
    keys("tab tab", vcx);
    assert_eq!(focused(vcx), edit);
    assert_eq!(checked(&edit, vcx), Some(true));
    keys("space", vcx);
    assert_eq!(checked(&edit, vcx), Some(false));
    held(vcx);
    assert_eq!(
        checked(&edit, vcx),
        Some(false),
        "a held key grants nothing"
    );
    keys("space", vcx);
    assert_eq!(checked(&edit, vcx), Some(true));

    keys("shift-tab", vcx);
    assert_eq!(focused(vcx), revoke);
    keys("enter", vcx);
    keys("enter", vcx);
    held(vcx);
    assert_eq!(focused(vcx), keep, "it asks, with the focus on Keep");
    settle(vcx);
    keys("enter", vcx);
    assert_eq!(focused(vcx), revoke);
    assert!(node(&keep, vcx).is_none(), "the question is gone");
    assert_eq!(listed(vcx), Some(1), "Enter kept the device");
    settle(vcx);
    keys("enter", vcx);
    settle(vcx);
    keys("tab enter", vcx);
    assert_eq!(listed(vcx), Some(0), "revoked after a move of the focus");
    assert_eq!(focused(vcx), "devices-close");

    keys("shift-tab", vcx);
    assert_eq!(focused(vcx), "devices-access-off");
    settle(vcx);
    keys("enter", vcx);
    assert!(bench.read_with(vcx, |b, _| b.remote_access_state().is_none()));
    assert_eq!(focused(vcx), "devices-close");
    keys("space", vcx);
    assert_eq!(listed(vcx), None);
    menu("Remote.Devices", vcx);
    keys("escape", vcx);
    assert_eq!(listed(vcx), None);
}

/// The ways out with the mouse only, step by step.
fn clicks_refuse_keep_and_leave(
    bench: &Entity<WorkbenchView>,
    root: &Path,
    vcx: &mut VisualTestContext,
) {
    menu("Remote.PairDevice", vcx);
    click("pair-cancel", vcx);
    assert_eq!(step(bench, vcx), None);

    // *Cancel* in the rights stores nothing.
    menu("Remote.PairDevice", vcx);
    click("pair-start", vcx);
    let (_, device, _, pending) = device_reads_code(bench, &root.join("three"), "three", vcx);
    let refused = std::thread::spawn(move || pending.confirm(&device).is_err());
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-rights-cancel", cx).is_some()
    });
    click("pair-rights-cancel", vcx);
    assert!(refused.join().unwrap());
    assert_eq!(stored(root), 0);
    until(vcx, "the dialog can be closed", |cx| {
        node("pair-close", cx).is_some()
    });
    click("pair-close", vcx);
    menu("Remote.AccessOff", vcx);

    // *Keep* after *Revoke*, then *Revoke* twice.
    menu("Remote.PairDevice", vcx);
    click("pair-start", vcx);
    let (_, device, id, pending) = device_reads_code(bench, &root.join("four"), "four", vcx);
    let paired = std::thread::spawn(move || pending.confirm(&device).is_ok());
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-confirm", cx).is_some()
    });
    click("pair-confirm", vcx);
    assert!(paired.join().unwrap());
    // The device list takes the place of the pairing dialog.
    menu("Remote.Devices", vcx);
    assert_eq!(step(bench, vcx), None);
    let fp = fingerprint(&id.public);
    let revoke = format!("device-revoke-{fp}");
    click(&revoke, vcx);
    click(&format!("device-keep-{fp}"), vcx);
    assert_eq!(node(&revoke, vcx).unwrap().1, "Revoke");
    assert_eq!(stored(root), 1);
    click(&revoke, vcx);
    click(&revoke, vcx);
    assert_eq!(stored(root), 0);
    click("devices-access-off", vcx);
    click("devices-close", vcx);
    assert!(bench.read_with(vcx, |b, _| b.devices_shown().is_none()));
}
