//! The optional relay end to end (`SPEC-0324` v5 AK-13 to AK-17, SEC-12): real TCP, the real relay,
//! a real listener and backend, pairing and a session through the relay.
#![cfg(unix)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_pairing::relay::{
    RelayError, RelayOptions, RelayRoute, RunningRelay, dial, host_wait, run_relay,
};
use ferris_idea_pairing::{
    Console, Identity, Limits, ListenError, ListenOptions, Running, Side, Store, Timing,
    connect_known_on, connect_pinned, listen, start_pairing_on,
};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Right};

const MARKER: &str = "relay-marker-5c1e9a7d";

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

fn private_dir() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let p = t.path().canonicalize().unwrap();
    (t, p)
}

fn hex(k: &[u8; 32]) -> String {
    k.iter().map(|b| format!("{b:02x}")).collect()
}

fn write_allow(path: &Path, keys: &[&[u8; 32]]) {
    let text: String = keys
        .iter()
        .map(|k| format!("{} # test\n", hex(k)))
        .collect();
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

fn fast() -> Timing {
    Timing {
        attempts_per_minute: 1000,
        backoff: Duration::from_millis(1),
        backoff_cap: Duration::from_millis(1),
        poll: Duration::from_millis(50),
        ..Timing::default()
    }
}

type Tap = Arc<dyn Fn(&mut [u8]) + Send + Sync>;

struct Relay {
    _dir: tempfile::TempDir,
    allow: PathBuf,
    running: RunningRelay,
    route: RelayRoute,
    log: Arc<Mutex<Vec<String>>>,
}

fn relay(allowed: &[&[u8; 32]], tap: Option<Tap>) -> Relay {
    relay_with(allowed, tap, fast())
}

fn relay_with(allowed: &[&[u8; 32]], tap: Option<Tap>, timing: Timing) -> Relay {
    let (dir, root) = private_dir();
    let state = root.join("relay");
    let identity = Store::open_file(Side::Serve, &state)
        .unwrap()
        .identity()
        .unwrap();
    let allow = state.join("allow");
    write_allow(&allow, allowed);
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    let key = identity.public;
    let running = run_relay(
        RelayOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            allow: allow.clone(),
            timing,
            limits: Limits::default(),
            tap,
        },
        identity,
        Box::new(move |l| sink.lock().unwrap().push(l.to_owned())),
    )
    .unwrap();
    let route = RelayRoute {
        address: running.addr.to_string(),
        key,
    };
    Relay {
        _dir: dir,
        allow,
        running,
        route,
        log,
    }
}

struct Host {
    _dir: tempfile::TempDir,
    running: Running,
    console: Arc<Quiet>,
    key: [u8; 32],
    project: PathBuf,
}

fn host() -> Host {
    let (dir, root) = private_dir();
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("a.txt"), format!("{MARKER}\n")).unwrap();
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let identity = store.identity().unwrap();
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
        store,
        backend,
        console.clone(),
    )
    .unwrap();
    Host {
        _dir: dir,
        running,
        console,
        key: identity.public,
        project,
    }
}

fn code_of(h: &Host) -> String {
    let lines = h.console.0.lock().unwrap();
    let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
    line.rsplit(" code ")
        .next()
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

/// Dials until the host's waiting hops are at the relay.
fn dial_host(
    route: &RelayRoute,
    id: &Identity,
    host: &[u8; 32],
) -> ferris_idea_pairing::relay::RelayPipe {
    let t0 = Instant::now();
    loop {
        match dial(route, id, host) {
            Ok(p) => return p,
            Err(RelayError::NoHost(_)) if t0.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("{e}"),
        }
    }
}

fn path_of(route: &RelayRoute, host: &[u8; 32]) -> String {
    format!(
        "paired://{}@relay?k={}&h={}",
        route.address,
        hex(&route.key),
        hex(host)
    )
}

/// Pairs through the relay and opens a session; returns it with the window's store.
fn pair_and_open(r: &Relay, h: &Host, store: &Store, id: &Identity) -> ClientSession {
    let path = path_of(&r.route, &h.key);
    let pipe = dial_host(&r.route, id, &h.key);
    let pending = start_pairing_on(pipe, &path, &code_of(h), Some(&h.key), id, "laptop").unwrap();
    pending.confirm(store).unwrap();
    assert_eq!(store.host_key(&path).unwrap(), Some(h.key));
    let pipe = dial_host(&r.route, id, &h.key);
    let t = connect_known_on(pipe, &path, &h.key, id, "laptop").unwrap();
    ClientSession::open(t, h.project.to_str().unwrap(), "test", "paired", None).unwrap()
}

fn window() -> (tempfile::TempDir, Store, Identity) {
    let (t, root) = private_dir();
    let store = Store::open_file(Side::Window, &root.join("remote")).unwrap();
    let id = store.identity().unwrap();
    (t, store, id)
}

#[test]
fn ak13_ak14_pairing_and_a_session_through_the_relay_show_it_only_ciphertext() {
    let seen = Arc::new(Mutex::new(Vec::<u8>::new()));
    let flip = Arc::new(AtomicBool::new(false));
    let tap: Tap = {
        let (seen, flip) = (Arc::clone(&seen), Arc::clone(&flip));
        Arc::new(move |bytes: &mut [u8]| {
            seen.lock().unwrap().extend_from_slice(bytes);
            if flip.load(Ordering::SeqCst) && !bytes.is_empty() {
                let last = bytes.len() - 1;
                bytes[last] ^= 1;
            }
        })
    };
    let h = host();
    let (_w, store, id) = window();
    let r = relay(&[&h.key, &id.public], Some(tap));
    h.running.attach_relay(r.route.clone());

    let mut s = pair_and_open(&r, &h, &store, &id);
    let text = s.open_doc("a.txt").unwrap().text();
    assert_eq!(text, format!("{MARKER}\n"));

    // SEC-12: the relay copied the whole session and never saw the marker or the device name.
    let seen_now = seen.lock().unwrap().clone();
    assert!(
        seen_now.len() > 2 * 1568,
        "the handshakes went through the relay"
    );
    let has = |needle: &[u8]| seen_now.windows(needle.len()).any(|w| w == needle);
    assert!(!has(MARKER.as_bytes()));
    assert!(!has(b"laptop"));
    assert!(!r.log.lock().unwrap().iter().any(|l| l.contains(MARKER)));

    // The loopback listener still works beside the relay.
    let t = connect_pinned(&h.running.addr.to_string(), &h.key, &id, "laptop").unwrap();
    drop(t);

    // A relay that alters a byte ends the session.
    flip.store(true, Ordering::SeqCst);
    let t0 = Instant::now();
    let _ = s.ping_within(Duration::from_millis(500));
    while s.connected() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!s.connected(), "an altered byte must end the session");
    h.running.stop();
    r.running.stop();
}

#[test]
fn ak15_unlisted_keys_a_wrong_relay_key_plain_text_and_silence_are_refused() {
    let h = host();
    let (_w, store, id) = window();
    let (_x, _other, stranger) = window();
    let r = relay(&[&h.key, &id.public], None);
    h.running.attach_relay(r.route.clone());

    // A key not on the list.
    assert!(matches!(
        dial(&r.route, &stranger, &h.key),
        Err(RelayError::Refused(_))
    ));
    // A device that pins another relay key.
    let wrong = RelayRoute {
        address: r.route.address.clone(),
        key: [7u8; 32],
    };
    assert!(matches!(
        dial(&wrong, &id, &h.key),
        Err(RelayError::Refused(_))
    ));
    // Plain JSON and HTTP get the connection closed without a byte; a relay with a 1-s handshake
    // limit shows it quickly.
    let quick = relay_with(
        &[],
        None,
        Timing {
            handshake: Duration::from_secs(1),
            ..fast()
        },
    );
    for probe in [
        &b"{\"jsonrpc\":\"2.0\",\"method\":\"x\"}\n"[..],
        b"GET / HTTP/1.1\r\nHost: x\r\n\r\n",
    ] {
        let mut c = TcpStream::connect(quick.running.addr).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c.write_all(probe).unwrap();
        let mut buf = [0u8; 64];
        assert!(matches!(c.read(&mut buf), Ok(0) | Err(_)));
    }
    // A hop that sends nothing is closed within the handshake limit (1 s here).
    let mut silent = TcpStream::connect(quick.running.addr).unwrap();
    silent
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let t0 = Instant::now();
    let mut buf = [0u8; 8];
    assert!(matches!(silent.read(&mut buf), Ok(0) | Err(_)));
    assert!(t0.elapsed() < Duration::from_secs(4), "{:?}", t0.elapsed());

    // Taking the device off the list ends its joined session within a second.
    let mut s = pair_and_open(&r, &h, &store, &id);
    write_allow(&r.allow, &[&h.key]);
    let t0 = Instant::now();
    while s.connected() && t0.elapsed() < Duration::from_secs(3) {
        let _ = s.ping_within(Duration::from_millis(500));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!s.connected());
    assert!(
        t0.elapsed() < Duration::from_millis(1500),
        "{:?}",
        t0.elapsed()
    );
    assert!(matches!(
        dial(&r.route, &id, &h.key),
        Err(RelayError::Refused(_))
    ));
    h.running.stop();
    r.running.stop();
}

#[test]
fn ak16_no_waiting_host_is_none_and_a_fifth_waiting_hop_is_busy() {
    let (_a, _sa, host_id) = window();
    let (_b, _sb, device) = window();
    let r = relay(&[&host_id.public, &device.public], None);
    assert!(matches!(
        dial(&r.route, &device, &host_id.public),
        Err(RelayError::NoHost(_))
    ));
    let (tx, rx) = mpsc::channel();
    for _ in 0..5 {
        let (route, id, tx) = (r.route.clone(), host_id.clone(), tx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(host_wait(&route, &id, &|_| {}).err().map(|e| e.to_string()));
        });
    }
    let first = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("one hop is refused");
    assert!(first.is_some_and(|e| e.contains("limit")));
    assert!(
        rx.recv_timeout(Duration::from_millis(500)).is_err(),
        "four hops wait"
    );
    r.running.stop();
}

#[test]
fn ak17_loopback_by_default_and_a_wide_allow_list_refuses_the_start() {
    let (_d, root) = private_dir();
    let state = root.join("relay");
    let identity = Store::open_file(Side::Serve, &state)
        .unwrap()
        .identity()
        .unwrap();
    let allow = state.join("allow");
    let options = |addr: &str, allow: &Path| RelayOptions {
        addr: addr.parse().unwrap(),
        allow_network: false,
        allow: allow.to_path_buf(),
        timing: fast(),
        limits: Limits::default(),
        tap: None,
    };
    let quiet = || Box::new(|_: &str| {}) as Box<dyn Fn(&str) + Send + Sync>;
    assert!(matches!(
        run_relay(options("0.0.0.0:0", &allow), identity.clone(), quiet()),
        Err(ListenError::NotLoopback(_))
    ));
    std::fs::write(&allow, "").unwrap();
    std::fs::set_permissions(&allow, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(
        run_relay(options("127.0.0.1:0", &allow), identity.clone(), quiet()),
        Err(ListenError::Keys(_))
    ));
    std::fs::set_permissions(&allow, std::fs::Permissions::from_mode(0o600)).unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&lines);
    let running = run_relay(
        options("127.0.0.1:0", &allow),
        identity.clone(),
        Box::new(move |l| sink.lock().unwrap().push(l.to_owned())),
    )
    .unwrap();
    assert!(running.addr.ip().is_loopback());
    assert!(lines.lock().unwrap()[0].contains(&hex(&identity.public)));
    running.stop();
}
