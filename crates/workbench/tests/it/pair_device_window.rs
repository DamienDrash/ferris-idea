//! `SPEC-0376` in a window of the test harness, by clicks on the controls found through the
//! semantic tree: Tools › Remote Access › Pair a Device… on an in-process local project starts
//! the listener on loopback, a device enters the code, both sides see the same digits, *They
//! match* and the ticked rights pair it, the device works on the project, and Turn Remote Access
//! Off ends its session. `ui` is its own unticked right in the dialog and the device list; *They
//! don't match* stores nothing; closing the window ends a device's session with `window-closed`.
//! A QR pairing shows a symbol whose node names no link; a project the window does not serve
//! itself says why.
//!
//! The device list is the process's settings folder (`FERRIS_IDEA_CONFIG_DIR`), never the user's:
//! the test runs itself again as a child process with it set (the crate forbids `unsafe`).

#![cfg(target_os = "macos")]

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_core::notifications::{Kind, Notification};
use ferris_idea_pairing::{
    Identity, PendingPairing, Side, Store, connect_known, fingerprint, start_pairing,
};
use ferris_idea_session::ClientSession;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::menu_bar::IdeAction;
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

const CHILD: &str = "FERRIS_IDEA_TEST_PAIR_WINDOW";

#[test]
fn a_device_pairs_from_the_window_and_works_on_its_project() {
    let base = std::env::temp_dir().join(format!("ferris-idea-pair-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = private(&base).canonicalize().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "pair_device_window::pair_window_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, &root)
        .env("FERRIS_IDEA_CONFIG_DIR", root.join("config"))
        .env("FERRIS_IDEA_KEY_FILE", "1")
        .output()
        .unwrap();
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains("1 passed"),
        "the child ran the window part: {said}"
    );
}

fn private(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path.to_path_buf()
}

fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(120));
    }
    panic!("timed out: {what}");
}

/// The node with test id `id`: its centre and its name.
fn node(id: &str, cx: &mut VisualTestContext) -> Option<(gpui::Point<gpui::Pixels>, String)> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
        Some((
            point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
            n.name().unwrap_or_default().to_owned(),
        ))
    })
}

/// Whether the checkbox with test id `id` is ticked, as the semantic tree says.
fn checked(id: &str, cx: &mut VisualTestContext) -> Option<bool> {
    cx.run_until_parked();
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter().find(|n| n.test_id() == Some(id))?.checked()
    })
}

/// Starts pairing in the open dialog and lets a device in `dir` enter the code; returns once
/// both sides show the same digits: the listener's address, the device's store and identity, and
/// its pairing waiting for the window's answer.
fn device_enters_code(
    bench: &Entity<WorkbenchView>,
    dir: &Path,
    vcx: &mut VisualTestContext,
) -> (SocketAddr, Store, Identity, PendingPairing) {
    click("pair-start", vcx);
    until(vcx, "the code is shown", |cx| {
        node("pair-code", cx).is_some()
    });
    let (_, code) = node("pair-code", vcx).unwrap();
    let addr = bench.read_with(vcx, |b, _| b.remote_access_state().unwrap().addr);
    let device = Store::open_file(Side::Window, &private(dir).join("remote")).unwrap();
    let id = device.identity().unwrap();
    let pairing = {
        let id = id.clone();
        std::thread::spawn(move || start_pairing(&addr.to_string(), &code, &id, "tablet"))
    };
    until(vcx, "the digits are asked", |cx| {
        node("pair-digits", cx).is_some()
    });
    let pending = pairing.join().unwrap().unwrap();
    let (_, digits) = node("pair-digits", vcx).unwrap();
    assert_eq!(digits, pending.digits(), "both sides show the same digits");
    (addr, device, id, pending)
}

/// A copy of the window's listening socket, as a program started at the wrong moment would have it.
fn copy_of_listener(addr: SocketAddr) -> TcpListener {
    (3..1024)
        .filter_map(|fd| std::fs::File::open(format!("/dev/fd/{fd}")).ok())
        .map(|f| TcpStream::from(OwnedFd::from(f)))
        // An accepted connection has the address, too, but also a peer.
        .find(|s| s.local_addr().is_ok_and(|a| a == addr) && s.peer_addr().is_err())
        .map(|s| TcpListener::from(OwnedFd::from(s)))
        .expect("the listener's socket")
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let (at, _) = node(id, cx).unwrap_or_else(|| panic!("no control {id} in view"));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn menu(id: &str, cx: &mut VisualTestContext) {
    cx.dispatch_action(IdeAction { id: id.into() });
    cx.run_until_parked();
}

fn window_of(root: &Path, cx: &mut TestAppContext) -> Entity<WorkbenchView> {
    let shown = root.display().to_string();
    cx.update(|cx| {
        ferris_idea_workbench::project_windows::workbenches(cx)
            .into_iter()
            .find(|b| {
                let b = b.read(cx);
                b.project_root() == root || b.remote_project().is_some_and(|(_, f)| f == shown)
            })
            .expect("a window of the project")
    })
}

fn visual(
    bench: &Entity<WorkbenchView>,
    cx: &mut TestAppContext,
) -> &'static mut VisualTestContext {
    let handle = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .find(|h| {
                h.downcast::<WorkbenchView>()
                    .and_then(|w| w.root(cx).ok())
                    .is_some_and(|r| &r == bench)
            })
            .expect("the window")
    });
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(900.)));
    vcx
}

fn open(dir: &Path, in_process: bool, cx: &mut TestAppContext) -> Entity<WorkbenchView> {
    let s = ferris_idea_core::IdeSettings::default();
    let settings = private(&dir.join("settings"));
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(s));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    // A local folder opens in-process; the plain window is the one without a backend
    // (`SPEC-0317` v17 detail 16).
    assert!(
        cx.update(|cx| if in_process {
            ferris_idea_workbench::project_windows::open_project(&project, cx)
        } else {
            ferris_idea_workbench::project_windows::open_local_window(&project, None, cx)
        })
        .unwrap()
    );
    window_of(&project, cx)
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn pair_window_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);

    // A plain local window says why it pairs nothing (AK-6).
    let plain = open(&private(&root.join("plain")), false, cx);
    let vcx = visual(&plain, cx);
    menu("Remote.PairDevice", vcx);
    assert!(
        plain.read_with(vcx, |b, _| b.pair_dialog_model().is_some()),
        "the menu opens the dialog"
    );
    assert!(node("pair-result", vcx).is_some(), "the dialog explains");
    let said = plain.read_with(vcx, |b, _| match &b.pair_dialog_model().unwrap().step {
        ferris_idea_workbench::pair_device_model::Step::Ended(s) => s.clone(),
        other => format!("{other:?}"),
    });
    // v1.4: the reason names no setting; the one v1 named is gone (SPEC-0317 v19).
    assert!(
        said.starts_with("This window has no project of this computer")
            && said.contains("File › Open")
            && !said.contains("Settings"),
        "{said}"
    );
    assert!(node("pair-start", vcx).is_none(), "nothing can start");
    click("pair-close", vcx);

    // The in-process window pairs a device by the code (AK-3).
    let dir = private(&root.join("inproc"));
    let bench = open(&dir, true, cx);
    let project = dir.join("project");
    let vcx = visual(&bench, cx);
    menu("Remote.PairDevice", vcx);
    assert!(node("pair-dialog", vcx).is_some());
    assert!(
        bench.read_with(vcx, |b, _| b.remote_access_state().is_none()),
        "nothing listens yet"
    );
    click("pair-network", vcx);
    assert!(
        node("pair-network-warning", vcx).is_some(),
        "warned before anything listens"
    );
    click("pair-network", vcx);
    click("pair-start", vcx);
    until(vcx, "the code is shown", |cx| {
        node("pair-code", cx).is_some()
    });
    let (_, code) = node("pair-code", vcx).unwrap();
    let addr = bench.read_with(vcx, |b, _| b.remote_access_state().unwrap().addr);
    assert!(addr.ip().is_loopback(), "{addr}");

    let device_dir = private(&root.join("device"));
    let device = Store::open_file(Side::Window, &device_dir.join("remote")).unwrap();
    let id = device.identity().unwrap();
    let pairing = {
        let (code, id) = (code.clone(), id.clone());
        std::thread::spawn(move || start_pairing(&addr.to_string(), &code, &id, "phone"))
    };
    until(vcx, "the digits are asked", |cx| {
        node("pair-digits", cx).is_some()
    });
    let pending = pairing.join().unwrap().unwrap();
    let (_, digits) = node("pair-digits", vcx).unwrap();
    assert_eq!(digits, pending.digits(), "both sides show the same digits");
    let stored = std::thread::spawn(move || pending.confirm(&device).map(|fp| (fp, device)));
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-right-edit", cx).is_some()
    });
    let (_, view) = node("pair-right-view", vcx).unwrap();
    assert!(!view.is_empty());
    // Only `view` is preset; `ui` is its own unticked right with its line (behaviour 7, AK-8).
    assert_eq!(checked("pair-right-view", vcx), Some(true));
    assert_eq!(checked("pair-right-edit", vcx), Some(false));
    assert_eq!(checked("pair-right-ui", vcx), Some(false));
    assert!(
        node("pair-right-ui", vcx)
            .unwrap()
            .1
            .contains("its own right")
    );
    click("pair-right-edit", vcx);
    click("pair-confirm", vcx);
    let (_, device) = stored.join().unwrap().unwrap();
    until(vcx, "the dialog says it is paired", |cx| {
        node("pair-result", cx).is_some()
    });

    let t = connect_known(&addr.to_string(), &device, &id, "phone").unwrap();
    let mut s = ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(s.info.rights, ["view", "edit"]);
    assert_eq!(s.open_doc("a.txt").unwrap().text(), "hello\n");
    until(vcx, "the device is listed as connected", |cx| {
        bench.read_with(cx, |b, _| {
            b.remote_access_state()
                .is_some_and(|a| a.devices.len() == 1)
        })
    });
    click("pair-close", vcx);

    // The status bar says a device is connected and opens the device list (behaviours 10, 11).
    until(vcx, "the status item", |cx| {
        node("remote-access-status-text", cx).is_some_and(|(_, n)| n.contains("1 device connected"))
    });
    click("remote-access-status", vcx);
    let fp = fingerprint(&id.public);
    let row = |cx: &mut VisualTestContext| node(&format!("device-row-{fp}"), cx).map(|(_, n)| n);
    let shown = row(vcx).expect("the device is listed");
    assert!(
        shown.contains("view, edit")
            && shown.contains("connected")
            && shown.contains("last seen just now"),
        "{shown}"
    );
    assert_eq!(
        bench.read_with(vcx, |b, _| b.devices_last_seen(&fp)),
        Some("last seen just now".to_owned())
    );

    // Clearing a right ends the device's session within a second (SPEC-0324 behaviour 8).
    click(&format!("device-rights-{fp}"), vcx);
    click(&format!("device-right-{fp}-edit"), vcx);
    let end = Instant::now() + Duration::from_secs(3);
    while s.connected() && Instant::now() < end {
        s.pump(Duration::from_millis(50));
    }
    assert!(!s.connected(), "the narrowed device's session ended");
    let shown = row(vcx).unwrap();
    assert!(shown.contains("· view ·"), "{shown}");

    // `ui` is its own checkbox in the list too; ticking it stores `ui` and nothing else, and a
    // widening applies at once (behaviour 11, AK-8).
    let ui = format!("device-right-{fp}-ui");
    assert_eq!(checked(&ui, vcx), Some(false));
    click(&ui, vcx);
    assert_eq!(checked(&ui, vcx), Some(true));
    let shown = row(vcx).unwrap();
    assert!(shown.contains("· view, ui ·"), "{shown}");
    let t = connect_known(&addr.to_string(), &device, &id, "phone").unwrap();
    let widened =
        ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(widened.info.rights, ["view", "ui"]);
    drop(widened);

    // Revoke asks once, then revokes.
    click(&format!("device-revoke-{fp}"), vcx);
    assert_eq!(
        node(&format!("device-revoke-{fp}"), vcx).unwrap().1,
        "Revoke now: click again"
    );
    click(&format!("device-revoke-{fp}"), vcx);
    assert_eq!(
        bench.read_with(vcx, |b, _| b.devices_shown()),
        Some(Vec::new())
    );
    // The handshake itself may finish; the listener then closes the connection.
    let refused = match connect_known(&addr.to_string(), &device, &id, "phone") {
        Err(_) => true,
        Ok(t) => ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).is_err(),
    };
    assert!(refused, "a revoked device is refused");
    click("devices-close", vcx);

    // Turn Remote Access Off stops the listener (behaviour 11).
    menu("Remote.AccessOff", vcx);
    assert!(bench.read_with(vcx, |b, _| b.remote_access_state().is_none()));
    assert!(node("remote-access-status", vcx).is_none());

    // *They don't match* stores nothing on either side (behaviour 6, AK-3).
    let served = || {
        Store::open_file(Side::Serve, &root.join("config/remote"))
            .unwrap()
            .devices()
            .unwrap()
    };
    let before = served().len();
    menu("Remote.PairDevice", vcx);
    let (_, other, _, pending) = device_enters_code(&bench, &root.join("mismatch"), vcx);
    let refused = std::thread::spawn(move || (pending.confirm(&other).is_err(), other));
    click("pair-mismatch", vcx);
    let (refused, other) = refused.join().unwrap();
    assert!(refused, "a mismatch pairs nothing");
    assert!(
        other.hosts().unwrap().is_empty(),
        "the device pinned no host"
    );
    assert_eq!(served().len(), before, "the window stored no device");
    click("pair-close", vcx);
    // Another program still has a copy of the port: the window says so and does not claim that
    // everything is closed (behaviour 12a).
    let copy = copy_of_listener(bench.read_with(vcx, |b, _| b.remote_access_state().unwrap().addr));
    menu("Remote.AccessOff", vcx);
    let told = bench.read_with(vcx, |b, _| b.notifications());
    let held = |n: &Notification| n.kind == Kind::Error && n.text.contains("could not be closed");
    assert!(told.iter().any(held), "{told:?}");
    drop(copy);

    // A QR pairing shows a symbol whose node names no link (AK-5).
    menu("Remote.PairDevice", vcx);
    click("pair-use-qr", vcx);
    click("pair-start", vcx);
    until(vcx, "the QR symbol is shown", |cx| {
        node("pair-qr", cx).is_some()
    });
    let (_, name) = node("pair-qr", vcx).unwrap();
    assert_eq!(name, "Pairing QR code");
    assert!(node("pair-code", vcx).is_none());
    click("pair-close", vcx);
    menu("Remote.AccessOff", vcx);

    // A device paired with the preset has `view` only; closing the window ends its session
    // with `window-closed` in the audit log, and nothing listens any more (behaviour 12, AK-4).
    menu("Remote.PairDevice", vcx);
    let (addr, last, id, pending) = device_enters_code(&bench, &root.join("last"), vcx);
    let stored = std::thread::spawn(move || pending.confirm(&last).map(|_| last));
    click("pair-match", vcx);
    until(vcx, "the rights are asked", |cx| {
        node("pair-confirm", cx).is_some()
    });
    click("pair-confirm", vcx);
    let last = stored.join().unwrap().unwrap();
    click("pair-close", vcx);
    let t = connect_known(&addr.to_string(), &last, &id, "tablet").unwrap();
    let mut s = ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(s.info.rights, ["view"]);
    assert!(
        vcx.simulate_close(),
        "nothing unsaved keeps the window open"
    );
    let end = Instant::now() + Duration::from_secs(3);
    while s.connected() && Instant::now() < end {
        s.pump(Duration::from_millis(50));
    }
    assert!(
        !s.connected(),
        "closing the window ended the device's session"
    );
    let audit = std::fs::read_to_string(root.join("config/remote/audit.jsonl")).unwrap();
    assert!(audit.contains("window-closed"), "{audit}");
    assert!(
        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err(),
        "nothing listens after the window closed"
    );
}
