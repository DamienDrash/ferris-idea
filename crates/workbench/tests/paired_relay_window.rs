//! M16.2 in a window of the test harness (`SPEC-0324` v5 behaviours 7d–7g, AK-13): the window
//! pairs with a host through a self-hosted relay from a typed
//! `paired://<relay>@relay?k=…&h=…#<code>`, the Digits Match question pins the host, the project
//! opens in a window of its own and reads a file through the relay, and survives a break. The
//! relay and the host's listener are the real ones on loopback, in this process.
//!
//! The window's key store is the process's settings folder (`FERRIS_IDEA_CONFIG_DIR`) and a key
//! file, never the user's settings or keychain: the test runs itself again as a child process with
//! both set (the crate forbids `unsafe`, so the variables cannot be set in this process).

#![cfg(target_os = "macos")]

use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::relay::{RelayOptions, RelayRoute, run_relay};
use ferris_idea_pairing::{Console, Limits, ListenOptions, Side, Store, Timing, listen};
use ferris_idea_session::{Backend, BackendConfig, Right};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::project_windows::workbenches;
use gpui::{TestAppContext, VisualTestContext, px};

/// Set in the child: the folder the child works in.
const CHILD: &str = "FERRIS_IDEA_TEST_RELAY_WINDOW";
const MARKER: &str = "window-relay-marker-6b2e";

/// The test: the child below with its own settings folder and key file.
#[test]
fn the_window_pairs_and_opens_a_project_through_a_relay() {
    let base =
        std::env::temp_dir().join(format!("ferris-idea-relay-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = private(base).canonicalize().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "relay_window_child",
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

struct Host(Mutex<Vec<String>>);

impl Console for Host {
    fn show(&self, line: &str) {
        self.0.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        vec![Right::View]
    }
}

fn private(path: PathBuf) -> PathBuf {
    std::fs::create_dir_all(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}

fn hex(k: &[u8; 32]) -> String {
    k.iter().map(|b| format!("{b:02x}")).collect()
}

fn fast() -> Timing {
    Timing {
        attempts_per_minute: 1000,
        backoff: Duration::from_millis(1),
        backoff_cap: Duration::from_millis(1),
        ..Timing::default()
    }
}

/// Runs the window until `done` holds, at most 60 s of real time.
fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(60);
    while Instant::now() < end {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    panic!("timed out: {what}");
}

/// The window part; does nothing outside the child of the test above.
#[gpui::test]
fn relay_window_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    cx.executor().allow_parking();
    let project = private(root.join("project"));
    std::fs::write(project.join("a.txt"), format!("{MARKER}\n")).unwrap();

    // The window's own key, for the relay's allow list (`device key`).
    let (device_hex, _) = ferris_idea_remote::paired::device_key().unwrap();
    assert!(
        root.join("config/remote").is_dir(),
        "the window's key is in the test's settings folder"
    );

    // The host: a listener with a backend, no device yet.
    let state = private(root.join("host"));
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let host_key = store.identity().unwrap().public;
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project.clone()),
        peer: "listener".into(),
        ..BackendConfig::default()
    });
    let console = Arc::new(Host(Mutex::new(Vec::new())));
    let listening = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            new_device: false,
            qr: false,
            timing: fast(),
            limits: Limits::default(),
        },
        store,
        backend,
        console.clone(),
    )
    .unwrap();

    // The relay, admitting the host and the window.
    let relay_state = root.join("relay");
    let relay_id = Store::open_file(Side::Serve, &relay_state)
        .unwrap()
        .identity()
        .unwrap();
    let allow = relay_state.join("allow");
    std::fs::write(&allow, format!("{}\n{device_hex}\n", hex(&host_key))).unwrap();
    std::fs::set_permissions(&allow, std::fs::Permissions::from_mode(0o600)).unwrap();
    let relay_key = relay_id.public;
    let relay = run_relay(
        RelayOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            allow,
            timing: fast(),
            limits: Limits::default(),
            tap: None,
        },
        relay_id,
        Box::new(|_| {}),
    )
    .unwrap();
    let route = RelayRoute {
        address: relay.addr.to_string(),
        key: relay_key,
    };
    listening.attach_relay(route.clone());
    // Both waiting hops are at the relay before the window dials.
    let t0 = Instant::now();
    while listening.relay_status().is_none_or(|s| s.waiting < 2) {
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "the host waits at the relay"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let code = {
        let lines = console.0.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
        line.rsplit(" code ")
            .next()
            .and_then(|r| r.split_whitespace().next())
            .unwrap()
            .to_owned()
    };

    // A window, with settings of its own.
    let settings = private(root.join("settings"));
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let home = private(root.join("home"));
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&home, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();

    // The path as the user types it into Remote Development, with the host's code.
    let path = format!(
        "{}@relay?k={}&h={}",
        route.address,
        hex(&relay_key),
        hex(&host_key)
    );
    let folder = project.display().to_string();
    let result: Rc<RefCell<Option<Result<serde_json::Value, String>>>> = Rc::default();
    let sink = Rc::clone(&result);
    let typed = format!("paired://{path}#{code}");
    let shown_folder = folder.clone();
    bench.update(cx, |b, cx| {
        b.remote_open_project_then(
            typed,
            shown_folder,
            move |r, _| *sink.borrow_mut() = Some(r),
            cx,
        )
    });

    // The six digits are asked in the window; Digits Match pins the host.
    until(cx, "the pairing question", |cx| cx.has_pending_prompt());
    cx.simulate_prompt_answer("Digits Match");
    until(cx, "the project opened", |_| result.borrow().is_some());
    let opened = result.borrow_mut().take().unwrap();
    assert!(opened.is_ok(), "{opened:?}");
    assert!(
        ferris_idea_remote::paired::is_paired(&path).unwrap(),
        "the relay path is pinned"
    );

    // The project's own window, on the relay path, reads the file through the relay.
    let label = format!("paired://{path}");
    let remote = cx
        .update(|_, cx| workbenches(cx))
        .into_iter()
        .find(|b| {
            cx.read(|cx| b.read(cx).remote_project()) == Some((label.clone(), folder.clone()))
        })
        .expect("a window for the relay project");
    let live = cx.read(|cx| remote.read(cx).remote_live()).unwrap();
    let (_, text, _, _) = live.open_doc("a.txt").unwrap();
    assert_eq!(text, format!("{MARKER}\n"));
    let widget = cx.read(|cx| remote.read(cx).remote_widget_text());
    assert!(
        widget
            .as_ref()
            .is_some_and(|(_, tip)| tip.contains("@relay")),
        "{widget:?}"
    );

    // A break is resumed through the relay.
    live.break_connection();
    live.reconnect_wait().unwrap();
    assert_eq!(live.open_doc("a.txt").unwrap().1, format!("{MARKER}\n"));
    assert!(
        listening.relay_status().is_some_and(|s| s.joined >= 3),
        "pairing, session and resume went through the relay"
    );
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    listening.stop();
    relay.stop();
}
