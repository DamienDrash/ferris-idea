//! A paired project over a relay path `paired://<relay>@relay?k=…&h=…` (`SPEC-0324` v5 behaviour
//! 7f): the real relay and a real listener on loopback, pairing through the relay, a project that
//! opens, reads, reconnects, and a path whose `h` is not the pin.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::relay::{RelayError, RelayOptions, RelayRoute, dial, run_relay};
use ferris_idea_pairing::{
    Console, Limits, ListenOptions, Side, Store, Timing, listen, start_pairing_on,
};
use ferris_idea_remote::{HostSpec, PairedProject};
use ferris_idea_session::{Backend, BackendConfig, Right};

const MARKER: &str = "remote-relay-marker-31c7";

struct Quiet(Mutex<Vec<String>>);

impl Console for Quiet {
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

fn hex(k: &[u8; 32]) -> String {
    k.iter().map(|b| format!("{b:02x}")).collect()
}

fn private(root: &std::path::Path, name: &str) -> PathBuf {
    let p = root.join(name);
    std::fs::create_dir(&p).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
    p
}

fn fast() -> Timing {
    Timing {
        attempts_per_minute: 1000,
        backoff: Duration::from_millis(1),
        backoff_cap: Duration::from_millis(1),
        ..Timing::default()
    }
}

#[test]
fn a_project_opens_reads_and_reconnects_over_a_relay_path() {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = t.path().canonicalize().unwrap();
    let project = private(&root, "project");
    std::fs::write(project.join("a.txt"), format!("{MARKER}\n")).unwrap();

    // The host: a listener with a backend, no device paired yet.
    let state = private(&root, "state");
    let host_store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let host_key = host_store.identity().unwrap().public;
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project.clone()),
        peer: "listener".into(),
        ..BackendConfig::default()
    });
    let console = Arc::new(Quiet(Mutex::new(Vec::new())));
    let running = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            new_device: false,
            qr: false,
            timing: fast(),
            limits: Limits::default(),
        },
        host_store,
        backend,
        console.clone(),
    )
    .unwrap();

    // The window.
    let window = Store::open_file(Side::Window, &private(&root, "window").join("remote")).unwrap();
    let device = window.identity().unwrap();

    // The relay, admitting both.
    let relay_state = root.join("relay");
    let relay_id = Store::open_file(Side::Serve, &relay_state)
        .unwrap()
        .identity()
        .unwrap();
    let allow = relay_state.join("allow");
    std::fs::write(
        &allow,
        format!("{}\n{}\n", hex(&host_key), hex(&device.public)),
    )
    .unwrap();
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
    running.attach_relay(route.clone());

    // The path as a user types it, read into the store key.
    let typed = format!(
        "paired://{}@relay?k={}&h={}",
        route.address,
        hex(&relay_key).to_uppercase(),
        hex(&host_key)
    );
    let label = HostSpec::parse(&typed).unwrap().label();
    let address = label.trim_start_matches("paired://").to_owned();
    let (parsed, named) = ferris_idea_remote::paired::relay_path(&address).unwrap();
    assert_eq!((parsed, named), (route.clone(), host_key));

    // Pairing through the relay with the code the host shows.
    let code = {
        let lines = console.0.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
        line.rsplit(" code ")
            .next()
            .and_then(|r| r.split_whitespace().next())
            .unwrap()
            .to_owned()
    };
    let t0 = Instant::now();
    let pipe = loop {
        match dial(&route, &device, &host_key) {
            Ok(p) => break p,
            Err(RelayError::NoHost(_)) if t0.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("{e}"),
        }
    };
    let pending =
        start_pairing_on(pipe, &address, &code, Some(&host_key), &device, "laptop").unwrap();
    pending.confirm(&window).unwrap();
    assert_eq!(window.host_key(&address).unwrap(), Some(host_key));

    // A project over the relay path opens, reads and resumes after a break.
    let folder = project.to_str().unwrap();
    let mut p = PairedProject::open_with(
        &address,
        folder,
        None,
        Store::open_file(Side::Window, &root.join("window/remote")).unwrap(),
        device.clone(),
    )
    .unwrap();
    assert_eq!(p.label(), label);
    assert_eq!(
        p.session.open_doc("a.txt").unwrap().text(),
        format!("{MARKER}\n")
    );
    p.break_connection();
    p.reconnect().unwrap();
    assert!(p.session.connected());
    let _ = p.close(ferris_idea_remote::Unsaved::Discard);

    // A relay path whose `h` is another key than the pin is refused before anything is dialled.
    let other = format!(
        "{}@relay?k={}&h={}",
        route.address,
        hex(&relay_key),
        "07".repeat(32)
    );
    window.add_host(&other, &host_key).unwrap();
    let refused = PairedProject::open_with(&other, folder, None, window, device)
        .err()
        .unwrap()
        .to_string();
    assert!(refused.contains("is pinned for it; refused"), "{refused}");
    running.stop();
    relay.stop();
}
