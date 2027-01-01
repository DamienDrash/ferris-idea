//! `SPEC-0323` v19 AK-63 in windows of the test harness, over a real paired listener on loopback:
//! the Share dialog of a project opened over the paired channel makes a link that names the host
//! by its pinned key; a device that is not paired gets the steps and nothing connects; once it is
//! paired, Join opens its window in the room, with the link's role capped by the device's rights.
//!
//! The paired hosts are those of the process's settings folder (`FERRIS_IDEA_CONFIG_DIR`), never
//! the user's: the test runs itself again as a child process with it set.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{
    Console, Limits, ListenOptions, Running, Side, Store, Timing as PairTiming, listen,
};
use ferris_idea_remote::room_paired::key_hash;
use ferris_idea_remote::{LiveProject, PairedProject, PairedRoomLink, Timing, Unsaved, paired};
use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{Backend, BackendConfig, Right};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::room_join_model::JoinFailure;
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView, semantics};
use gpui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::json;

const CHILD: &str = "FERRIS_IDEA_TEST_JOIN_PAIRED";

#[test]
fn a_paired_device_shares_and_joins_a_room_from_its_dialogs() {
    let base = std::env::temp_dir().join(format!("ferris-idea-join-paired-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = private(&base).canonicalize().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "room_join_paired_window::join_paired_child",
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
    assert!(said.contains("1 passed"), "the child ran: {said}");
}

fn private(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path.to_path_buf()
}

/// The host's console: confirms the digits and grants what the test set.
struct Host {
    lines: Mutex<Vec<String>>,
    grant: Vec<Right>,
}

impl Console for Host {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        self.grant.clone()
    }
}

/// A listener of `backend` as `ferris-idea serve --pair` runs it, and the code of a new device
/// that gets `grant`.
fn serve(backend: &Backend, keys: &Path, grant: &[Right]) -> (Running, String) {
    let console = Arc::new(Host {
        lines: Mutex::default(),
        grant: grant.to_vec(),
    });
    let running = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            new_device: true,
            qr: false,
            timing: PairTiming::default(),
            limits: Limits::default(),
        },
        Store::open_file(Side::Serve, keys).unwrap(),
        backend.clone(),
        console.clone(),
    )
    .unwrap();
    let lines = console.lines.lock().unwrap();
    let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
    let code = line.rsplit(" code ").next().unwrap();
    let code = code.split_whitespace().next().unwrap().to_owned();
    (running, code)
}

/// Pairs the window's device with the listener, as Remote Development… does.
fn pair(running: &Running, code: &str) -> String {
    let address = running.addr.to_string();
    let pending = paired::begin_pairing(&address, code).unwrap();
    paired::finish_pairing(pending).unwrap();
    address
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

fn spot(id: &str, cx: &mut VisualTestContext) -> Option<gpui::Point<gpui::Pixels>> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        let n = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.)?;
        Some(point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)))
    })
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let at = spot(id, cx).unwrap_or_else(|| panic!("no control {id} in view"));
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn show(
    live: &LiveProject,
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window = handle.downcast::<WorkbenchView>().unwrap();
    let bench = window.root(cx).unwrap();
    let vcx = VisualTestContext::from_window(handle, cx).into_mut();
    vcx.simulate_resize(gpui::size(px(1372.), px(900.)));
    (bench, vcx)
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn join_paired_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let settings = private(&root.join("settings"));
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(root.join("remote")));
    });
    private(&root.join("config"));

    // The host: one backend with a room service on a project.
    let project = private(&root.join("project"));
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    let folder = project.display().to_string();
    let state = private(&root.join("state"));
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project),
        peer: "ssh:owner@host".into(),
        ..BackendConfig::default()
    });
    room::bind(&backend, RoomConfig::default());
    let keys = state.join("remote");
    let host_key = Store::open_file(Side::Serve, &keys)
        .unwrap()
        .identity()
        .unwrap()
        .public;

    // A device with every right opens the project over the paired channel and starts a room.
    let (first, code) = serve(&backend, &keys, &Right::ALL);
    let address = pair(&first, &code);
    let own = PairedProject::open(&address, &folder, None).unwrap();
    let own = LiveProject::start(Box::new(own), Timing::default());
    let (bench, vcx) = show(&own, cx);
    click("room-share-button", vcx);
    until(vcx, "the dialog knows there is no room", |cx| {
        bench.read_with(cx, |b, _| {
            b.share_model()
                .is_some_and(|m| m.known() && m.room_name().is_none())
        })
    });
    click("room-share-start", vcx);
    until(vcx, "the window is the room's admin", |cx| {
        bench.read_with(cx, |b, _| b.share_model().is_some_and(|m| m.is_admin()))
    });
    click("room-share-role-editor", vcx);
    click("room-share-create", vcx);
    until(vcx, "the link names its paired host", |cx| {
        bench.read_with(cx, |b, _| {
            b.share_model()
                .and_then(|m| m.fresh())
                .is_some_and(|f| f.link.contains("?pair="))
        })
    });
    let link = bench.read_with(vcx, |b, _| {
        b.share_model().unwrap().fresh().unwrap().link.clone()
    });
    let read = PairedRoomLink::parse(&link, 0).unwrap();
    assert_eq!(read.key, key_hash(&host_key));
    assert_eq!(
        (read.folder.as_str(), read.role.as_str()),
        (folder.as_str(), "editor")
    );
    let secret = link.rsplit_once('#').unwrap().1.to_owned();
    click("room-share-close", vcx);
    own.close(Unsaved::Discard).unwrap();

    // From here on this process is another device: a new key and no paired hosts.
    std::fs::remove_dir_all(root.join("config/remote")).unwrap();
    bench.update_in(vcx, |b, window, cx| {
        b.menu_action("Remote.JoinByLink", window, cx)
    });
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(link.clone())));
    click("room-join-paste", vcx);
    until(vcx, "the paired hosts were looked up", |cx| {
        bench.read_with(cx, |b, _| {
            b.join_model()
                .is_some_and(|m| m.check_line().is_some() && !m.busy)
        })
    });
    let m = bench.read_with(vcx, |b, _| b.join_model().unwrap().clone());
    assert_eq!(m.failure(), Some(&JoinFailure::NotPaired));
    assert!(m.steps().iter().any(|s| s.contains("paired://")));
    assert!(m.rows(0).iter().all(|(_, v)| !v.contains(&secret)));
    assert!(!m.can_join() && spot("room-join-go", vcx).is_none());
    let hosts = paired::paired_hosts().unwrap();
    assert!(hosts.is_empty(), "the link paired nothing: {hosts:?}");

    // Paired with fewer rights, it is let in, and only as far as they go.
    let (second, code) = serve(&backend, &keys, &[Right::View]);
    let address = pair(&second, &code);
    click("room-join-check", vcx);
    until(vcx, "Join is offered", |cx| {
        bench.read_with(cx, |b, _| b.join_model().is_some_and(|m| m.can_join()))
    });
    let (line, good) = bench.read_with(vcx, |b, _| b.join_model().unwrap().check_line().unwrap());
    assert!(good && line.contains(&address), "{line}");
    click("room-join-go", vcx);
    until(vcx, "the dialog closed after joining", |cx| {
        if let Some(e) = bench.read_with(cx, |b, _| b.join_model().and_then(|m| m.error().clone()))
        {
            panic!("{e}");
        }
        bench.read_with(cx, |b, _| b.join_model().is_none())
    });
    let note = bench.read_with(vcx, |b, _| b.status_note().unwrap_or_default().to_owned());
    assert!(note.contains("Joined the room"), "{note}");
    assert!(note.contains("viewer"), "an editor link, capped: {note}");
    assert!(!note.contains(&secret));
    let joined = ferris_idea_remote::live::find(&format!("paired://{address}"), &folder)
        .expect("the joined project is open");
    let status = joined.call("room.status", json!({})).unwrap();
    assert_eq!(status["id"], read.room);
    if let Some(part) = joined.window_part("room") {
        assert!(!part.to_string().contains(&secret), "{part}");
    }
    joined.close(Unsaved::Discard).unwrap();
}
