//! `SPEC-0323` AK-92: a viewer's window takes no typing and says why; with a higher role the same
//! editor takes it again. Two real windows on one backend with a real room.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::WorkbenchView;
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use crate::room_term_window::{Room, action, click, until};

const TEXT: &str = "completed by tab\n";

fn shown(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.active_editor_entity()
            .map(|e| e.read(cx).state.buffer.text())
            .unwrap_or_default()
    })
}

fn lock(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| {
        let editor = b.active_editor_entity()?;
        editor.read(cx).room_lock().map(str::to_owned)
    })
}

fn open(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        let path = b.remote_local_path("only-one.txt").unwrap();
        b.open(&path, window, cx);
    });
    until(cx, "the file opens", |cx| shown(bench, cx) == TEXT);
}

fn types(bench: &Entity<WorkbenchView>, text: &str, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_input(text);
    cx.run_until_parked();
}

#[gpui::test]
fn a_viewer_cannot_type_until_the_role_rises(cx: &mut TestAppContext) {
    let room = Room::open("typing", "viewer", cx);
    let (theirs, rx) = Room::show(&room.rita, "viewer", cx);
    let (own, ax) = Room::show(&room.ada, "admin", cx);
    open(&own, ax);
    open(&theirs, rx);
    until(rx, "the editor is locked", |cx| lock(&theirs, cx).is_some());
    assert!(lock(&theirs, rx).unwrap().contains("viewer"));
    assert_eq!(lock(&own, ax), None);

    types(&theirs, "lost ", rx);
    assert_eq!(shown(&theirs, rx), TEXT, "nothing is typed");
    // The others' typing still arrives.
    types(&own, "ada ", ax);
    let both = format!("ada {TEXT}");
    until(rx, "Ada's typing shows", |cx| shown(&theirs, cx) == both);

    let person = json!({"person": "ssh:rita", "role": "editor"});
    room.ada.call("room.set_role", person).unwrap();
    until(rx, "the editor takes typing", |cx| {
        lock(&theirs, cx).is_none()
    });
    types(&theirs, "rita ", rx);
    until(ax, "Rita's typing arrives", |cx| {
        shown(&own, cx).contains("rita ")
    });

    // An editor may only watch what the owner lets others type into.
    action("ActivateTerminalToolWindow", &own, ax);
    until(ax, "Ada's shell runs", |cx| {
        own.read_with(cx, |b, cx| b.terminal_mode(cx)) == Some("off")
    });
    click("term-share-write", ax);
    until(rx, "listed as watching only", |cx| {
        let rows = theirs.read_with(cx, |b, _| b.shared_terminals());
        rows.len() == 1 && rows[0].ends_with("watch only")
    });

    // Removed: the window says so, is not green and takes no typing.
    let person = json!({"person": "ssh:rita"});
    room.ada.call("room.remove", person).unwrap();
    until(rx, "she is told", |cx| {
        lock(&theirs, cx).is_some_and(|why| why.contains("no longer in this room"))
    });
    let widget = theirs.read_with(rx, |b, _| b.remote_widget_text().unwrap().0);
    assert!(widget.ends_with("Removed from the room"), "{widget}");
    let before = shown(&theirs, rx);
    types(&theirs, "gone ", rx);
    assert_eq!(shown(&theirs, rx), before);
    room.end();
}
