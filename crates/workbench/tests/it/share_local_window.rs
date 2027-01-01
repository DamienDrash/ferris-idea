//! `SPEC-0323` v29 AK-87: a person shares a project of this computer from its window, once with clicks
//! alone and once with keys alone: lets a guest in as a viewer, makes them an editor, invites a second
//! one, removes one and stops. The guests are real devices on the real listener on loopback.

#![cfg(target_os = "macos")]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_pairing::{Identity, PendingPairing, Side, Store, connect_known, start_pairing};
use ferris_idea_session::ClientSession;
use ferris_idea_workbench::pair_device_model::Step;
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, Keystroke, TestAppContext, VisualTestContext};
use serde_json::json;

use super::pair_device_window::{
    CHILD, checked, click, device_reads_code, in_a_child, menu, node, open, private, until, visual,
};
use super::pair_dialog_keys::{focused, held, keys, settle, step};

#[test]
fn a_project_is_shared_with_clicks_alone_and_with_keys_alone() {
    in_a_child("share_local_window::share_child");
}

/// How the person works the window.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Clicks,
    Keys,
}

impl By {
    /// Moves the focus with Tab until it is on `id`.
    fn reach(id: &str, cx: &mut VisualTestContext) {
        for _ in 0..40 {
            if focused(cx) == id {
                return;
            }
            keys("tab", cx);
        }
        panic!("Tab never reaches {id}");
    }

    /// Presses the control `id`: `space` for a checkbox, else Enter.
    fn press_as(self, id: &str, key: &str, cx: &mut VisualTestContext) {
        until(cx, id, |cx| node(id, cx).is_some());
        match self {
            By::Clicks => click(id, cx),
            By::Keys => {
                settle(cx);
                Self::reach(id, cx);
                keys(key, cx);
            }
        }
    }

    fn press(self, id: &str, cx: &mut VisualTestContext) {
        self.press_as(id, "enter", cx);
    }
}

fn text(id: &str, cx: &mut VisualTestContext) -> String {
    node(id, cx).map(|(_, name)| name).unwrap_or_default()
}

/// Whether the UI driver is told that only the person presses `id`.
fn reserved(id: &str, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let n = tree.iter().find(|n| n.test_id() == Some(id));
        let effects = &n.unwrap_or_else(|| panic!("no control {id}")).effects;
        (effects.iter().flatten()).any(|e| *e == semantics::Effect::Trust)
    })
}

/// The driver's own Enter on the control with the focus.
fn driver_enter(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        semantics::synthesizing(|| {
            window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx)
        })
    });
    cx.run_until_parked();
}

struct Guest {
    name: &'static str,
    addr: SocketAddr,
    store: Arc<Store>,
    id: Identity,
}

impl Guest {
    /// Opens the project as a window does: its first question gives it its place in the room.
    fn open(&self) -> Option<ClientSession> {
        let addr = self.addr.to_string();
        let t = connect_known(&addr, &self.store, &self.id, self.name).ok()?;
        let session = ClientSession::open(t, "", "test", "paired", None).ok()?;
        present(&session).then_some(session)
    }
}

/// Whether the session still has its place in the room.
fn present(session: &ClientSession) -> bool {
    session.call("room.status", json!({})).is_ok()
}

/// A guest who has typed the code and waits for the person's answer.
fn at_the_digits(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    name: &'static str,
    cx: &mut VisualTestContext,
) -> (Guest, std::thread::JoinHandle<bool>) {
    let (addr, store, id, pending) = device_reads_code(bench, dir, name, cx);
    let store = Arc::new(store);
    (
        Guest {
            name,
            addr,
            store: store.clone(),
            id,
        },
        answered(pending, store),
    )
}

fn answered(pending: PendingPairing, store: Arc<Store>) -> std::thread::JoinHandle<bool> {
    std::thread::spawn(move || pending.confirm(&store).is_ok())
}

/// The part of the test ids of `name`'s row, once the dialog lists them with `role`.
fn row(
    bench: &Entity<WorkbenchView>,
    name: &str,
    role: &str,
    cx: &mut VisualTestContext,
) -> String {
    let mut key = None;
    until(cx, &format!("{name} is listed as {role}"), |cx| {
        key = bench.read_with(cx, |b, _| {
            let m = b.share_model()?;
            let p = m.people().iter().find(|p| p.name == name)?;
            (p.role == role && p.here).then(|| m.row_key(p.id.as_deref().unwrap()))
        });
        key.is_some()
    });
    key.unwrap()
}

/// After a refusal the listener slows its source down (`SPEC-0321` behaviour 21).
fn after_a_refusal() {
    std::thread::sleep(Duration::from_millis(1100));
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn share_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    crate::a_language_of_the_run::speak();
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let bench = open(&private(&root.join("shared")), true, cx);
    let vcx = visual(&bench, cx);
    for (by, dir) in [(By::Clicks, "clicks"), (By::Keys, "keys")] {
        let dir = private(&root.join(dir));
        starts(by, &bench, vcx);
        // Eve keeps her session, as a window does: the listener takes ten connections a minute from
        // one address (`SPEC-0321` behaviour 21), and everybody here comes from loopback.
        let (eve, here) = lets_a_viewer_in(by, &bench, &dir, vcx);
        let here = makes_them_an_editor(by, &bench, &eve, here, vcx);
        nobody_comes_in_unasked(by, &bench, &dir, vcx);
        a_second_guest_comes_and_goes(by, &bench, &dir, vcx);
        stops(by, &bench, &eve, &here, vcx);
    }
}

fn starts(by: By, bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) {
    let listens =
        |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.remote_access_state().is_some());
    menu("Remote.ShareProject", cx);
    assert!(text("room-share-summary", cx).contains("nothing of it can be reached"));
    let words = text("room-share-guest-can", cx);
    for part in [
        "read every file of this project, also ones Git ignores",
        "An Editor can change and delete them",
        "A Runner can run any command on this computer as you",
        "What a guest has read stays with them",
    ] {
        assert!(words.contains(part), "{words}");
    }
    by.press("room-share-project", cx);
    assert_eq!(step(bench, cx), Some(Step::Setup));
    assert!(text("pair-reach", cx).contains("only this computer can reach"));
    assert_eq!(checked("pair-network", cx), Some(false));
    assert!(reserved("pair-start", cx) && reserved("pair-network", cx));
    // *Cancel* goes back to the Share dialog.
    by.press("pair-cancel", cx);
    assert_eq!(step(bench, cx), None);
    by.press("room-share-project", cx);
    if by == By::Keys {
        // The Enter of the button before ticks and starts nothing, nor does a held or a driver's key.
        keys("space", cx);
        assert_eq!(checked("pair-network", cx), Some(false));
        settle(cx);
        By::reach("pair-start", cx);
        held(cx);
        driver_enter(cx);
        assert_eq!(step(bench, cx), Some(Step::Setup));
    }
    assert!(!listens(cx), "nothing listens before the start");
    by.press("pair-start", cx);
    assert_eq!(step(bench, cx), Some(Step::Waiting));
    assert!(listens(cx));
    until(cx, "the status bar says so", |cx| {
        text("sharing-status", cx) == "Shared: nobody is here yet"
    });
}

fn lets_a_viewer_in(
    by: By,
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) -> (Guest, ClientSession) {
    let (eve, came) = at_the_digits(bench, &dir.join("eve"), "eve", cx);
    assert!(reserved("pair-match", cx));
    assert_eq!(focused(cx), "pair-mismatch");
    if by == By::Keys {
        settle(cx);
        By::reach("pair-match", cx);
        driver_enter(cx);
        assert!(matches!(step(bench, cx), Some(Step::Digits { .. })));
    }
    by.press("pair-match", cx);
    until(cx, "the role is asked", |cx| {
        node("pair-let-in", cx).is_some()
    });
    assert_eq!(focused(cx), "pair-role-cancel");
    assert_eq!(checked("pair-role-viewer", cx), Some(true));
    for id in ["pair-role-editor", "pair-role-runner"] {
        assert_eq!(checked(id, cx), Some(false));
        assert!(reserved(id, cx));
    }
    assert!(reserved("pair-let-in", cx));
    if by == By::Keys {
        settle(cx);
        By::reach("pair-let-in", cx);
        driver_enter(cx);
        assert!(matches!(step(bench, cx), Some(Step::Role { .. })));
    }
    by.press("pair-let-in", cx);
    assert!(came.join().unwrap());
    until(cx, "the dialog says how it went", |cx| {
        text("pair-result", cx) == "“eve” can open this project now, as Viewer."
    });
    let session = eve.open().expect("let in");
    assert_eq!(session.info.rights, ["view"]);
    by.press("pair-close", cx);
    until(cx, "the guest is counted", |cx| {
        text("sharing-status", cx) == "Shared: 1 guest"
    });
    row(bench, "eve", "viewer", cx);
    (eve, session)
}

fn makes_them_an_editor(
    by: By,
    bench: &Entity<WorkbenchView>,
    eve: &Guest,
    here: ClientSession,
    cx: &mut VisualTestContext,
) -> ClientSession {
    assert!(present(&here), "still a guest");
    let key = row(bench, "eve", "viewer", cx);
    let editor = format!("room-share-person-editor-{key}");
    assert!(reserved(&editor, cx));
    if by == By::Keys {
        settle(cx);
        By::reach(&editor, cx);
        driver_enter(cx);
        row(bench, "eve", "viewer", cx);
        // Nor the person's, where a program moved the focus (`SPEC-0376` AK-15).
        semantics::synthesizing(|| cx.simulate_keystrokes("shift-tab tab"));
        assert_eq!(focused(cx), editor);
        keys("enter", cx);
        settle(cx);
        row(bench, "eve", "viewer", cx);
        let note = bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned());
        assert!(note.contains("A program moved the focus"), "{note}");
        keys("shift-tab", cx);
    }
    by.press(&editor, cx);
    let mut again = None;
    until(cx, "the device has the role's rights", |_| {
        // The change ends the session, and she comes back with the role.
        if !present(&here) {
            again = eve.open();
        }
        (again.as_ref()).is_some_and(|s| s.info.rights == ["view", "edit", "vcs-write"])
    });
    // A role that takes rights away is not kept for the person.
    let key = row(bench, "eve", "editor", cx);
    assert!(!reserved(&format!("room-share-person-viewer-{key}"), cx));
    again.unwrap()
}

/// Enter on the question as it opens refuses; so does *Cancel* at the role.
fn nobody_comes_in_unasked(
    by: By,
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) {
    by.press("room-share-invite", cx);
    let (max, came) = at_the_digits(bench, &dir.join("max"), "max", cx);
    match by {
        By::Clicks => click("pair-mismatch", cx),
        By::Keys => {
            keys("enter", cx);
            assert!(matches!(step(bench, cx), Some(Step::Digits { .. })));
            settle(cx);
            keys("enter", cx);
        }
    }
    assert!(!came.join().unwrap());
    assert_eq!(text("pair-result", cx), "Declined. Nobody was let in.");
    by.press("pair-close", cx);
    after_a_refusal();
    by.press("room-share-invite", cx);
    let (_, came) = at_the_digits(bench, &dir.join("max2"), "max", cx);
    by.press("pair-match", cx);
    until(cx, "the role is asked", |cx| {
        node("pair-role-cancel", cx).is_some()
    });
    match by {
        By::Clicks => click("pair-role-cancel", cx),
        By::Keys => {
            settle(cx);
            keys("enter", cx);
        }
    }
    assert!(!came.join().unwrap());
    assert!(max.open().is_none());
    assert!(text("pair-result", cx).starts_with("Cancelled."));
    by.press("pair-close", cx);
    after_a_refusal();
}

/// The second guest types the code while the dialog is closed, comes in as a runner and is removed.
fn a_second_guest_comes_and_goes(
    by: By,
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    cx: &mut VisualTestContext,
) {
    by.press("room-share-invite", cx);
    until(cx, "a new code", |cx| node("pair-code", cx).is_some());
    let code = text("pair-code", cx);
    by.press("pair-close", cx);
    let addr = bench.read_with(cx, |b, _| b.remote_access_state().unwrap().addr);
    let store = Store::open_file(Side::Window, &private(&dir.join("bob")).join("remote")).unwrap();
    let store = Arc::new(store);
    let id = store.identity().unwrap();
    let typing = {
        let id = id.clone();
        std::thread::spawn(move || start_pairing(&addr.to_string(), &code, &id, "bob"))
    };
    until(cx, "the window says that somebody waits", |cx| {
        text("sharing-status", cx) == "Shared: somebody wants to come in"
            && node("room-share-waiting", cx).is_some()
    });
    assert_eq!(text("room-share-invite", cx), "Compare Digits…");
    by.press("room-share-invite", cx);
    let pending = typing.join().unwrap().unwrap();
    assert_eq!(text("pair-digits", cx), pending.digits());
    let came = answered(pending, store.clone());
    by.press("pair-match", cx);
    until(cx, "the role is asked", |cx| {
        node("pair-role-runner", cx).is_some()
    });
    by.press_as("pair-role-runner", "space", cx);
    assert!(text("pair-runner-warning", cx).contains("can then run any command on this computer"));
    by.press("pair-let-in", cx);
    assert!(came.join().unwrap());
    let bob = Guest {
        name: "bob",
        addr,
        store,
        id,
    };
    let session = bob.open().expect("let in");
    assert!(session.info.rights.iter().any(|r| r == "run"));
    by.press("pair-close", cx);
    let key = row(bench, "bob", "runner", cx);
    by.press(&format!("room-share-remove-{key}"), cx);
    assert_eq!(focused(cx), format!("room-share-remove-keep-{key}"));
    by.press(&format!("room-share-remove-yes-{key}"), cx);
    until(cx, "bob is gone", |cx| {
        bench.read_with(cx, |b, _| {
            let m = b.share_model().unwrap();
            m.people().iter().all(|p| p.name != "bob")
        })
    });
    assert!(bob.open().is_none());
    after_a_refusal();
}

fn stops(
    by: By,
    bench: &Entity<WorkbenchView>,
    eve: &Guest,
    here: &ClientSession,
    cx: &mut VisualTestContext,
) {
    assert!(present(here), "still a guest");
    by.press("room-share-stop", cx);
    assert!(bench.read_with(cx, |b, _| b.remote_access_state().is_none()));
    assert!(!present(here), "her session ended with it");
    assert!(eve.open().is_none());
    until(cx, "the window is in no room", |cx| {
        bench.read_with(cx, |b, _| b.room_view().is_none())
    });
    assert!(node("sharing-status", cx).is_none());
    assert!(text("room-share-summary", cx).contains("Nobody else is in this project"));
    by.press("room-share-close", cx);
    assert!(bench.read_with(cx, |b, _| b.share_model().is_none()));
}
