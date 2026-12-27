//! The listener of `ferris-idea serve --pair` end to end over loopback (`SPEC-0321` AK-5–AK-14,
//! AK-16): real TCP, real Noise, a real session backend.
#![cfg(unix)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{
    Console, Identity, Limits, ListenError, ListenOptions, PairError, Pipe, Side, Store, Timing,
    connect_known, connect_known_on, fingerprint, listen, start_pairing, start_pairing_on,
};
use ferris_idea_session::audit_sink::{AuditLine, AuditSink};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Connection, ErrorCode, Right};
use serde_json::json;

/// A console that answers as told and records everything shown, so a test can find the code.
struct TestConsole {
    confirm: bool,
    grant: Vec<Right>,
    /// How long the console user takes to pick the rights.
    slow_rights: Duration,
    /// How long the console user takes to compare the digits.
    slow_confirm: Mutex<Duration>,
    lines: Mutex<Vec<String>>,
}

impl Console for TestConsole {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, digits: &str) -> bool {
        self.show(&format!("digits {digits}"));
        std::thread::sleep(*self.slow_confirm.lock().unwrap());
        self.confirm
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        std::thread::sleep(self.slow_rights);
        self.grant.clone()
    }
}

struct Host {
    _dir: tempfile::TempDir,
    project: std::path::PathBuf,
    state: std::path::PathBuf,
    console: Arc<TestConsole>,
    running: ferris_idea_pairing::Running,
    addr: SocketAddr,
}

fn scratch() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let p = t.path().canonicalize().unwrap();
    (t, p)
}

fn start(confirm: bool, grant: Vec<Right>, timing: Timing, new_device: bool) -> Host {
    start_slow(confirm, grant, timing, new_device, Duration::ZERO)
}

fn start_slow(
    confirm: bool,
    grant: Vec<Right>,
    timing: Timing,
    new_device: bool,
    slow_rights: Duration,
) -> Host {
    start_audited(confirm, grant, timing, new_device, slow_rights, None)
}

fn start_audited(
    confirm: bool,
    grant: Vec<Right>,
    timing: Timing,
    new_device: bool,
    slow_rights: Duration,
    audit: Option<Arc<dyn AuditSink>>,
) -> Host {
    let (dir, root) = scratch();
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project.clone()),
        peer: "listener".into(),
        audit,
        ..BackendConfig::default()
    });
    let console = Arc::new(TestConsole {
        confirm,
        grant,
        slow_rights,
        slow_confirm: Mutex::new(Duration::ZERO),
        lines: Mutex::new(Vec::new()),
    });
    let running = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            qr: false,
            new_device,
            timing,
            limits: Limits::default(),
        },
        store,
        backend,
        console.clone(),
    )
    .unwrap();
    let addr = running.addr;
    Host {
        _dir: dir,
        project,
        state,
        console,
        running,
        addr,
    }
}

fn code_of(h: &Host) -> String {
    let lines = h.console.lines.lock().unwrap();
    let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
    line.rsplit(" code ")
        .next()
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

fn window_store() -> (tempfile::TempDir, Store, Identity) {
    let (t, root) = scratch();
    let store = Store::open_file(Side::Window, &root.join("remote")).unwrap();
    let id = store.identity().unwrap();
    (t, store, id)
}

fn wait(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

fn pair(h: &Host, store: &Store, id: &Identity) -> String {
    let p = start_pairing(&h.addr.to_string(), &code_of(h), id, "laptop").unwrap();
    assert_eq!(p.digits().len(), 6);
    p.confirm(store).unwrap()
}

fn open(h: &Host, store: &Store, id: &Identity) -> ClientSession {
    let t = connect_known(&h.addr.to_string(), store, id, "laptop").unwrap();
    ClientSession::open(t, h.project.to_str().unwrap(), "test", "paired", None).unwrap()
}

#[test]
fn ak16_pair_open_edit_save_and_resume() {
    let h = start(
        true,
        vec![Right::View, Right::Edit],
        Timing::default(),
        false,
    );
    let (_t, store, id) = window_store();
    let fp = pair(&h, &store, &id);
    assert_eq!(fp.len(), 16);
    assert_eq!(store.hosts().unwrap().len(), 1);
    // Host and window agree on the digits.
    assert!(!h.running.pairing_open());

    let mut s = open(&h, &store, &id);
    assert_eq!(s.info.rights, ["view", "edit"]);
    s.open_doc("a.txt").unwrap();
    s.edit(
        "a.txt",
        &[ferris_idea_session::Op {
            at: 0,
            delete: 0,
            insert: "new ".into(),
        }],
    )
    .unwrap();
    assert!(s.settle(Duration::from_secs(5)));
    s.save("a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(h.project.join("a.txt")).unwrap(),
        "new hello\n"
    );

    // A broken channel resumes through a new handshake on the same backend.
    s.drop_connection();
    let t = connect_known(&h.addr.to_string(), &store, &id, "laptop").unwrap();
    s.resume(t).unwrap();
    assert!(s.connected());
    // The audit log names the device, not the listener.
    let audit = std::fs::read_to_string(h.state.join("remote/audit.jsonl")).unwrap_or_default();
    assert!(audit.contains(&format!("device:{}", fingerprint(&id.public))));
    // The pairing itself is an audit line of the server (SPEC-0385 behaviour 52).
    assert!(
        audit.contains("\"method\":\"device.pair\"") && audit.contains("rights view,edit"),
        "{audit}"
    );
}

#[test]
fn ak8_sec4_a_view_only_device_gets_not_granted() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let t = connect_known(&h.addr.to_string(), &store, &id, "laptop").unwrap();
    let (c, _rx) = Connection::start(t);
    let hello = c
        .call(
            "session.hello",
            json!({"protocol": "idecraft-session", "majors": [1], "build": "t", "client": "window",
                   "project": h.project.to_str().unwrap()}),
            Duration::from_secs(5),
        )
        .unwrap();
    assert_eq!(hello["rights"], json!(["view"]));
    // Reading works; writing does not and leaves the file alone.
    assert!(
        c.call("fs.list", json!({"path": "."}), Duration::from_secs(5))
            .is_ok()
    );
    let e = c
        .call(
            "fs.write",
            json!({"path": "a.txt", "text": "stolen"}),
            Duration::from_secs(5),
        )
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted);
    assert_eq!(
        std::fs::read_to_string(h.project.join("a.txt")).unwrap(),
        "hello\n"
    );
}

/// The window pins the host only after the host has stored the device with its rights, so a
/// connection made right after pairing, with no retry, is accepted even when the host's user
/// takes a while to pick the rights (`SPEC-0321` behaviour 17, AK-21).
#[test]
fn ak21_a_connection_right_after_pairing_is_accepted() {
    let slow = Duration::from_millis(1500);
    let h = start_slow(
        true,
        vec![Right::View, Right::Edit],
        Timing::default(),
        false,
        slow,
    );
    let (_t, store, id) = window_store();
    let t0 = Instant::now();
    pair(&h, &store, &id);
    // Confirming waited for the rights prompt instead of returning early.
    assert!(t0.elapsed() >= slow, "{:?}", t0.elapsed());
    let s = open(&h, &store, &id);
    assert_eq!(s.info.rights, ["view", "edit"]);
}

/// A host that ends the pairing after both confirmed but before saying it stored the device (an
/// older host, or one that failed) leaves nothing pinned on the window.
#[test]
fn ak21_no_pin_without_the_hosts_stored_message() {
    use ferris_idea_pairing::noise::{Accept, pairing_key, prologue, respond};
    let (_d, root) = scratch();
    let host_store = Store::open_file(Side::Serve, &root.join("host")).unwrap();
    let host_id = host_store.identity().unwrap();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let code = "ABCDEFGHJK";
    let host = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let key = pairing_key(code);
        let pinned = |_: &[u8; 32]| false;
        let accept = Accept {
            pairing: Some(&*key),
            pinned: &pinned,
        };
        let (done, _) =
            respond(&mut stream, &host_id, &accept, &prologue("window", "serve")).unwrap();
        let mut channel =
            ferris_idea_pairing::Channel::new(stream, done.transport, Limits::default()).unwrap();
        channel.write_line("ok").unwrap();
        let _ = channel.read_line(32);
        // An older host stops here.
        channel.close();
    });
    let (_t, store, id) = window_store();
    let p = start_pairing(&addr.to_string(), code, &id, "laptop").unwrap();
    let e = p.confirm(&store).expect_err("not pinned");
    assert!(e.to_string().contains("did not confirm"), "{e}");
    assert!(store.hosts().unwrap().is_empty());
    host.join().unwrap();
}

#[test]
fn ak5_sec1_unpaired_and_changed_keys_are_refused() {
    // The refused attempts below start a backoff for this address; it is not what this test
    // checks, and under load a late-recorded failure let the backoff refuse the next attempt
    // before its handshake (a refusal without a byte instead of the changed key).
    let timing = Timing {
        backoff: Duration::from_millis(1),
        backoff_cap: Duration::from_millis(1),
        ..Timing::default()
    };
    let h = start(true, vec![Right::View], timing, false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);

    // A key that was never paired.
    let (_t2, other_store, other_id) = window_store();
    other_store
        .add_host(
            &h.addr.to_string(),
            &store
                .host_key(&store.hosts().unwrap()[0].address)
                .unwrap()
                .unwrap(),
        )
        .unwrap();
    let t = connect_known(&h.addr.to_string(), &other_store, &other_id, "other");
    // The handshake may pass the Noise checks on the window's side; the listener closes it.
    if let Ok(t) = t {
        let (c, _rx) = Connection::start(t);
        assert!(
            c.call(
                "session.hello",
                json!({"protocol": "idecraft-session", "majors": [1], "project": "x"}),
                Duration::from_secs(5)
            )
            .is_err()
        );
    }
    assert!(wait(Duration::from_secs(3), || {
        h.console
            .lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("not paired"))
    }));

    // A window pinned to another key: named as a changed key.
    let (_t3, wrong_store, wrong_id) = window_store();
    wrong_store
        .add_host(&h.addr.to_string(), &Identity::generate().unwrap().public)
        .unwrap();
    let e = connect_known(&h.addr.to_string(), &wrong_store, &wrong_id, "x")
        .err()
        .expect("refused");
    assert!(matches!(e, PairError::ChangedKey(_)), "{e}");
    assert!(e.to_string().contains("does not match"));
}

#[test]
fn ak6_sec5_plain_protocols_get_no_reply() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    for probe in [
        &b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"session.hello\"}\n"[..],
        b"GET / HTTP/1.1\r\nHost: x\r\n\r\n",
        b"SSH-2.0-OpenSSH_9.9\r\n",
    ] {
        let mut s = TcpStream::connect(h.addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(probe).unwrap();
        let mut back = Vec::new();
        let _ = s.read_to_end(&mut back);
        assert!(back.is_empty(), "replied to a plain probe");
    }
}

#[test]
fn ak11_sec9_rate_limit_and_stalled_handshake() {
    let timing = Timing {
        handshake: Duration::from_millis(300),
        attempts_per_minute: 3,
        backoff: Duration::from_millis(50),
        ..Timing::default()
    };
    let h = start(true, vec![Right::View], timing, false);
    // A stalled handshake is closed after the limit.
    let mut stalled = TcpStream::connect(h.addr).unwrap();
    let t0 = Instant::now();
    stalled
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut b = [0u8; 8];
    let n = stalled.read(&mut b).unwrap_or(0);
    assert_eq!(n, 0);
    assert!(t0.elapsed() < Duration::from_secs(3));
    // Further attempts within the minute are refused without a byte.
    std::thread::sleep(Duration::from_millis(100));
    let mut refused = 0;
    for _ in 0..6 {
        let mut s = TcpStream::connect(h.addr).unwrap();
        // A refused connection is closed without a byte as soon as it is accepted; under load
        // that took longer than the 400 ms this test used to wait.
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let _ = s.write_all(&[0xff; 4]);
        let mut b = [0u8; 8];
        if matches!(s.read(&mut b), Ok(0)) {
            refused += 1;
        }
    }
    assert!(refused >= 1, "no attempt was refused");
}

#[test]
fn ak11_three_wrong_codes_close_the_pairing_window() {
    let timing = Timing {
        backoff: Duration::from_millis(5),
        backoff_cap: Duration::from_millis(5),
        ..Timing::default()
    };
    let h = start(true, vec![Right::View], timing, false);
    let (_t, _store, id) = window_store();
    // The host finds a wrong code only in the third handshake message, after the window's side
    // is done; an attempt that comes while the host still checks the last one is not a pairing
    // attempt (one device at a time). So each attempt waits until the host has refused it; a
    // fixed 40 ms was too short under load.
    let refused = |h: &Host| {
        h.console
            .lines
            .lock()
            .unwrap()
            .iter()
            .filter(|l| l.starts_with("refused a connection"))
            .count()
    };
    for n in 1..=3 {
        let _ = start_pairing(&h.addr.to_string(), "WRONGCODE0", &id, "x");
        assert!(wait(Duration::from_secs(10), || refused(&h) >= n));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(wait(Duration::from_secs(2), || !h.running.pairing_open()));
    // The right code no longer works.
    let code = code_of(&h);
    std::thread::sleep(Duration::from_millis(40));
    assert!(start_pairing(&h.addr.to_string(), &code, &id, "x").is_err());
}

#[test]
fn ak11_an_expired_pairing_window_refuses() {
    let timing = Timing {
        pairing_window: Duration::from_millis(50),
        backoff: Duration::from_millis(1),
        ..Timing::default()
    };
    let h = start(true, vec![Right::View], timing, false);
    std::thread::sleep(Duration::from_millis(120));
    let (_t, _s, id) = window_store();
    assert!(start_pairing(&h.addr.to_string(), &code_of(&h), &id, "x").is_err());
}

#[test]
fn ak13_sec13_a_rejection_stores_nothing_on_either_side() {
    // The host's user declines.
    let h = start(false, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    let p = start_pairing(&h.addr.to_string(), &code_of(&h), &id, "laptop").unwrap();
    let answer = p.confirm(&store);
    assert!(matches!(answer, Err(PairError::Declined)), "{answer:?}");
    assert!(store.hosts().unwrap().is_empty());
    assert!(
        !std::fs::read_to_string(h.state.join("remote/paired-keys.toml"))
            .unwrap_or_default()
            .contains("laptop")
    );

    // The window's user declines.
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    let p = start_pairing(&h.addr.to_string(), &code_of(&h), &id, "laptop").unwrap();
    p.decline();
    assert!(
        wait(Duration::from_secs(3), || !h.running.pairing_open()),
        "{:?}",
        h.console.lines.lock().unwrap()
    );
    assert!(store.hosts().unwrap().is_empty());
    assert!(
        !std::fs::read_to_string(h.state.join("remote/paired-keys.toml"))
            .unwrap_or_default()
            .contains("laptop")
    );
}

/// SPEC-0321 v5 AK-13 (behaviour 17): the host declined and closed before the window's user
/// confirmed; the window still reads the host's `no` and reports the rejection, not a broken
/// connection.
#[test]
fn ak13_a_host_that_declined_first_is_reported_as_declined() {
    let h = start(false, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    let p = start_pairing(&h.addr.to_string(), &code_of(&h), &id, "laptop").unwrap();
    // The host's `no` and its close come first.
    assert!(wait(Duration::from_secs(3), || {
        h.console
            .lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("pairing declined"))
    }));
    std::thread::sleep(Duration::from_millis(200));
    let answer = p.confirm(&store);
    assert!(matches!(answer, Err(PairError::Declined)), "{answer:?}");
    assert!(store.hosts().unwrap().is_empty());
    assert!(!h.running.pairing_open());
}

/// SPEC-0321 v5 AK-13 (behaviour 17): the window declined and closed before the host's user
/// confirmed; the host's `ok` cannot be written, and the pairing window still closes and nothing
/// is stored.
#[test]
fn ak13_a_window_that_declined_first_closes_the_pairing_window() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    *h.console.slow_confirm.lock().unwrap() = Duration::from_millis(500);
    let (_t, store, id) = window_store();
    let p = start_pairing(&h.addr.to_string(), &code_of(&h), &id, "laptop").unwrap();
    p.decline();
    assert!(
        wait(Duration::from_secs(5), || !h.running.pairing_open()),
        "{:?}",
        h.console.lines.lock().unwrap()
    );
    assert!(store.hosts().unwrap().is_empty());
    assert!(
        !std::fs::read_to_string(h.state.join("remote/paired-keys.toml"))
            .unwrap_or_default()
            .contains("laptop")
    );
    // The used code opens nothing any more.
    let (_t2, _store2, id2) = window_store();
    assert!(start_pairing(&h.addr.to_string(), &code_of(&h), &id2, "other").is_err());
}

#[test]
fn ak9_sec3_revocation_closes_the_session_and_blocks_new_ones() {
    let h = start(
        true,
        vec![Right::View, Right::Edit],
        Timing::default(),
        false,
    );
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let s = open(&h, &store, &id);
    assert!(s.connected());
    let fp = fingerprint(&id.public);
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(host_store.revoke(&fp, "test").unwrap());
    let mut s = s;
    assert!(wait(Duration::from_millis(1000), || {
        s.pump(Duration::from_millis(10));
        !s.connected()
    }));
    // No new connection. The handshake itself may finish; the listener then closes it.
    let refused = match connect_known(&h.addr.to_string(), &store, &id, "laptop") {
        Err(_) => true,
        Ok(t) => {
            let (c, _rx) = Connection::start(t);
            c.call("session.ping", json!({}), Duration::from_secs(3))
                .is_err()
        }
    };
    assert!(refused);
    // A restored old list cannot bring it back: the revocation is kept with the list.
    assert!(host_store.is_revoked(&fp).unwrap());
    // The ended sessions are an audit line of the server (SPEC-0385 behaviour 52).
    let audit = std::fs::read_to_string(h.state.join("remote/audit.jsonl")).unwrap_or_default();
    assert!(
        audit
            .lines()
            .any(|l| l.contains("device.revoked") && l.contains(&fp)),
        "{audit}"
    );
}

/// The lines of `device.revoked` in the host's open log: the fingerprint and who revoked it.
fn revocations(state: &std::path::Path) -> Vec<(String, String)> {
    ferris_idea_pairing::audit::read_log(state, None, 1000)
        .iter()
        .filter(|l| l["method"] == "device.revoked")
        .map(|l| {
            let of = |key: &str| l[key].as_str().unwrap_or_default().to_owned();
            (of("path"), of("peer"))
        })
        .collect()
}

/// `SPEC-0321` v14 behaviour 19, AK-37 and AK-38: a revocation is in the log once with who made it,
/// also of a device without a connection, and its first call says what happened, in the words a
/// device gets that was never paired.
#[test]
fn ak37_ak38_every_revocation_is_logged_once_and_the_first_call_says_so() {
    // Two refused calls follow each other here; the wait after a failure is AK-11's.
    let timing = Timing {
        backoff: Duration::ZERO,
        ..Timing::default()
    };
    let h = start(true, vec![Right::View], timing, false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let fp = fingerprint(&id.public);
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(host_store.revoke(&fp, "window").unwrap());
    assert!(!host_store.revoke(&fp, "command line").unwrap());
    let said = |id: &Identity| {
        let t = connect_known(&h.addr.to_string(), &store, id, "laptop").unwrap();
        let project = h.project.to_str().unwrap();
        let e = ClientSession::open(t, project, "test", "paired", None).err();
        e.expect("refused").to_string()
    };
    let first = said(&id);
    assert!(
        first.contains("probably revoked this device") && first.contains("pair again"),
        "{first}"
    );
    assert_eq!(first, said(&Identity::generate().unwrap()));
    // The listener has seen the revocation by now and adds no line of its own.
    std::thread::sleep(Duration::from_millis(500));
    let once = vec![(fp.clone(), "window".to_owned())];
    assert_eq!(revocations(&h.state), once);
    let of_it = ferris_idea_pairing::audit::read_log(&h.state, Some(&fp), 1000);
    assert!(of_it.iter().any(|l| l["method"] == "device.revoked"));
}

/// `SPEC-0321` behaviour 19, AK-38, in the other order: the host has refused the device before it
/// makes its first call, as on a busy machine. The call says the same.
#[test]
fn ak38_a_first_call_after_the_refusal_says_so_too() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(
        host_store
            .revoke(&fingerprint(&id.public), "window")
            .unwrap()
    );
    let t = connect_known(&h.addr.to_string(), &store, &id, "laptop").unwrap();
    let (conn, _inbox) = Connection::start(t);
    assert!(wait(Duration::from_secs(5), || !conn.alive()));
    let e = conn.call("session.hello", json!({}), Duration::from_secs(5));
    let said = e.expect_err("refused").to_string();
    assert!(
        said.contains("probably revoked this device") && said.contains("pair again"),
        "{said}"
    );
}

/// `SPEC-0321` behaviours 21 and 22: a host that lets an address wait closes without a byte, and
/// without reading. What the window sent makes that close a reset, which says the same as a plain
/// close: the host refused. Both orders: the reset after message 1, and before it.
#[test]
fn a_refusal_that_arrives_as_a_reset_is_named_like_a_close() {
    let id = Identity::generate().unwrap();
    let host = Identity::generate().unwrap();
    for already in [false, true] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let refusing = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            // Bytes are there, unread, when the socket closes.
            assert!(s.peek(&mut [0u8; 1]).unwrap() > 0);
        });
        let mut s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut refusing = Some(refusing);
        if already {
            s.write_all(b"x").unwrap();
            refusing.take().unwrap().join().unwrap();
            let gone = s
                .peek(&mut [0u8; 1])
                .expect_err("the host reset the connection");
            assert_eq!(gone.kind(), std::io::ErrorKind::ConnectionReset);
        }
        let e = connect_known_on(s, "studio:7341", &host.public, &id, "laptop")
            .err()
            .expect("refused");
        assert!(matches!(e, PairError::ChangedKey(_)), "{already}: {e}");
        if let Some(t) = refusing {
            t.join().unwrap();
        }
    }
}

/// AK-37 with a connection: one line, also when a program hangs with the lock of the log, which
/// keeps the device connected no longer than the second.
#[test]
fn ak37_a_hanging_log_keeps_no_revoked_session() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let mut s = open(&h, &store, &id);
    let fp = fingerprint(&id.public);
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    let log = h.state.join("remote/audit.jsonl");
    let held = ferris_idea_core::file_lock::beside(&log).unwrap();
    let revoking = {
        let fp = fp.clone();
        std::thread::spawn(move || host_store.revoke(&fp, "mcp:x").unwrap())
    };
    assert!(wait(Duration::from_millis(1000), || {
        s.pump(Duration::from_millis(10));
        !s.connected()
    }));
    drop(held);
    assert!(revoking.join().unwrap());
    std::thread::sleep(Duration::from_millis(500));
    let lines = revocations(&h.state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].0, fp);
}

/// AK-37 with a sealed log: it has the line of a device without a connection, once, and the open
/// log says who revoked it.
#[test]
fn ak37_a_sealed_log_has_a_device_without_a_connection() {
    #[derive(Default)]
    struct Lines(Mutex<Vec<String>>);
    impl AuditSink for Lines {
        fn record(&self, line: &AuditLine<'_>) -> bool {
            if line.method == "device.revoked" {
                let fp = line.path.unwrap_or_default().to_owned();
                self.0.lock().unwrap().push(fp);
            }
            true
        }
    }
    let audit = Arc::new(Lines::default());
    let h = start_audited(
        true,
        vec![Right::View],
        Timing::default(),
        false,
        Duration::ZERO,
        Some(audit.clone()),
    );
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let fp = fingerprint(&id.public);
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(host_store.revoke(&fp, "command line").unwrap());
    assert!(wait(Duration::from_secs(5), || {
        !audit.0.lock().unwrap().is_empty()
    }));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(*audit.0.lock().unwrap(), std::slice::from_ref(&fp));
    let open = revocations(&h.state);
    assert_eq!(open, [(fp, "command line".to_owned())]);
}

/// SPEC-0321/AK-35: another process hangs with the lock of the list; the revoked device's session
/// ends within the second all the same.
#[test]
fn ak35_a_held_lock_keeps_no_revoked_session() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let mut s = open(&h, &store, &id);
    assert!(s.connected());
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    let held = ferris_idea_core::file_lock::beside(&host_store.list_path()).unwrap();
    let fp = fingerprint(&id.public);
    let revoking = std::thread::spawn(move || host_store.revoke(&fp, "test").unwrap());
    assert!(wait(Duration::from_millis(1000), || {
        s.pump(Duration::from_millis(10));
        !s.connected()
    }));
    assert!(revoking.join().unwrap());
    drop(held);
}

/// An audit log that looks, when it is asked for the line of a revocation, whether the device's
/// session is still connected.
#[derive(Default)]
struct LookingAudit {
    session: Mutex<Option<ClientSession>>,
    connected_when_asked: Mutex<Option<bool>>,
}

impl AuditSink for LookingAudit {
    fn record(&self, line: &AuditLine<'_>) -> bool {
        if line.method != "device.revoked" {
            return true;
        }
        if let Some(s) = self.session.lock().unwrap().as_mut() {
            s.pump(Duration::from_millis(100));
            *self.connected_when_asked.lock().unwrap() = Some(s.connected());
        }
        true
    }
}

/// `SPEC-0321` v12 behaviour 19, AK-33: the audit line of a revocation is written while the session
/// still runs, so nobody sees the end before it.
#[test]
fn ak33_a_revocation_is_recorded_before_the_session_ends() {
    let audit = Arc::new(LookingAudit::default());
    // Only the order counts here, so the log may take its time.
    let timing = Timing {
        record_wait: Duration::from_secs(60),
        ..Timing::default()
    };
    let h = start_audited(
        true,
        vec![Right::View],
        timing,
        false,
        Duration::ZERO,
        Some(audit.clone()),
    );
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let s = open(&h, &store, &id);
    assert!(s.connected());
    *audit.session.lock().unwrap() = Some(s);
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(host_store.revoke(&fingerprint(&id.public), "test").unwrap());
    assert!(wait(Duration::from_secs(10), || {
        audit.connected_when_asked.lock().unwrap().is_some()
    }));
    assert_eq!(
        *audit.connected_when_asked.lock().unwrap(),
        Some(true),
        "the session ended before its record"
    );
}

/// An audit log that hangs in the line of a revocation until it is let go.
#[derive(Default)]
struct HangingAudit {
    go: AtomicBool,
    written: AtomicBool,
}

impl AuditSink for HangingAudit {
    fn record(&self, line: &AuditLine<'_>) -> bool {
        if line.method == "device.revoked" {
            wait(Duration::from_secs(20), || self.go.load(Ordering::SeqCst));
            self.written.store(true, Ordering::SeqCst);
        }
        true
    }
}

/// `SPEC-0321` v12 behaviour 19, AK-33: an audit log that hangs keeps a revoked device connected no
/// longer than the second, and the line follows.
#[test]
fn ak33_an_audit_log_that_hangs_keeps_no_revoked_device() {
    let audit = Arc::new(HangingAudit::default());
    let h = start_audited(
        true,
        vec![Right::View],
        Timing::default(),
        false,
        Duration::ZERO,
        Some(audit.clone()),
    );
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let mut s = open(&h, &store, &id);
    assert!(s.connected());
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(host_store.revoke(&fingerprint(&id.public), "test").unwrap());
    assert!(wait(Duration::from_millis(1000), || {
        s.pump(Duration::from_millis(10));
        !s.connected()
    }));
    assert!(!audit.written.load(Ordering::SeqCst), "the log still hangs");
    audit.go.store(true, Ordering::SeqCst);
    assert!(wait(Duration::from_secs(3), || {
        audit.written.load(Ordering::SeqCst)
    }));
}

/// `SPEC-0321` v11 behaviour 19, AK-31: a device list that cannot be read ends the device
/// sessions instead of skipping the check.
#[test]
fn ak31_an_unreadable_device_list_ends_the_device_sessions() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let mut s = open(&h, &store, &id);
    assert!(s.connected());
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    let list = host_store.list_path();
    let damaged = list.with_extension("damaged");
    std::fs::write(&damaged, "this is [[ not a device list").unwrap();
    std::fs::set_permissions(&damaged, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::rename(&damaged, &list).unwrap();
    assert!(host_store.devices().is_err());
    assert!(wait(Duration::from_millis(1000), || {
        s.pump(Duration::from_millis(10));
        !s.connected()
    }));
    assert!(wait(Duration::from_millis(1000), || {
        h.console
            .lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("device list cannot be read"))
    }));
    let audit = std::fs::read_to_string(h.state.join("remote/audit.jsonl")).unwrap_or_default();
    assert!(
        audit.lines().any(|l| l.contains("device.list_unreadable")),
        "{audit}"
    );
    // No new connection. The handshake itself may finish; the listener then closes it.
    let refused = match connect_known(&h.addr.to_string(), &store, &id, "laptop") {
        Err(_) => true,
        Ok(t) => {
            let (c, _rx) = Connection::start(t);
            c.call("session.ping", json!({}), Duration::from_secs(3))
                .is_err()
        }
    };
    assert!(refused);
}

/// SPEC-0324 v12 AK-30, behaviour 9b: a revocation takes the device's agents from it within a second,
/// also while it has no connection; they run on for the person.
#[test]
fn v12_a_revoked_device_loses_its_agents() {
    use ferris_idea_core::agent_control::{Caller, ControlLimits};
    use ferris_idea_core::agent_host::{AgentDef, plan, sandbox_ready, shared};
    if let Err(why) = sandbox_ready() {
        if cfg!(target_os = "macos") {
            panic!("macOS always has a sandbox: {why}");
        }
        eprintln!("no agent is started here: {why}");
        return;
    }
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let fp = fingerprint(&id.public);
    let host = shared(&h.project);
    let def = AgentDef {
        id: "fake".into(),
        name: None,
        command: "/bin/sh".into(),
        args: vec!["-c".into(), "cat >/dev/null".into()],
        env: Vec::new(),
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: false,
        adapter: Default::default(),
    };
    let start_by = |peer: &str| {
        let caller = Caller::peer(peer);
        let p = plan(&def, &h.project, |n| std::env::var_os(n)).unwrap();
        let origin = host
            .conductors()
            .check_start(&caller, &ControlLimits::default(), &host.list())
            .unwrap();
        let id = host.start_for(&def, p, 4, None, origin).unwrap();
        (caller, id)
    };
    let (device, its) = start_by(&format!("device:{fp}:laptop"));
    let (other, others) = start_by("device:0123456789abcdef:phone");
    std::thread::sleep(Duration::from_millis(600));
    assert!(host.conductors().check_conductor(&device, &its).is_ok());
    let host_store = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    assert!(host_store.revoke(&fp, "test").unwrap());
    assert!(wait(Duration::from_millis(1000), || {
        host.conductors().check_conductor(&device, &its).is_err()
    }));
    assert!(host.conductors().check_conductor(&other, &its).is_err());
    assert!(host.conductors().check_conductor(&other, &others).is_ok());
    assert!(!host.snapshot(&its).unwrap().exited);
}

#[test]
fn ak10_sec7_loopback_only_unless_allowed() {
    let (_d, root) = scratch();
    let store = Store::open_file(Side::Serve, &root.join("remote")).unwrap();
    let console = Arc::new(TestConsole {
        confirm: true,
        grant: vec![],
        slow_rights: Duration::ZERO,
        slow_confirm: Mutex::new(Duration::ZERO),
        lines: Mutex::new(Vec::new()),
    });
    let e = listen(
        ListenOptions {
            addr: "192.0.2.1:47100".parse().unwrap(),
            allow_network: false,
            new_device: false,
            qr: false,
            timing: Timing::default(),
            limits: Limits::default(),
        },
        store,
        Backend::new(BackendConfig::default()),
        console,
    )
    .err()
    .unwrap();
    assert!(matches!(e, ListenError::NotLoopback(_)), "{e}");
    assert!(e.to_string().contains("--allow-network"));
}

#[test]
fn ak12_sec10_the_code_never_reaches_a_file_and_no_secret_in_the_store() {
    let h = start(true, vec![Right::View], Timing::default(), false);
    let (_t, store, id) = window_store();
    let code = code_of(&h);
    pair(&h, &store, &id);
    let mut seen = String::new();
    for f in walk(&h.state) {
        if let Ok(t) = std::fs::read_to_string(&f) {
            seen.push_str(&t);
        }
    }
    assert!(
        !seen.contains(&code),
        "the pairing code was written to disk"
    );
    let audit = std::fs::read_to_string(h.state.join("remote/audit.jsonl")).unwrap_or_default();
    let window_list = std::fs::read_to_string(store.list_path()).unwrap();
    assert!(!audit.contains(&code) && !window_list.contains(&code));
    // The list on the window's side has public material only.
    assert!(!window_list.contains("key = "), "{window_list}");
    assert!(
        h.console
            .lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains(&code))
    );
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                out.extend(walk(&e.path()));
            } else {
                out.push(e.path());
            }
        }
    }
    out
}

#[test]
fn ak14_sec14_paths_outside_and_oversized_frames_are_refused() {
    let h = start(
        true,
        vec![Right::View, Right::Edit],
        Timing::default(),
        false,
    );
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let outside = h.project.parent().unwrap().join("outside.txt");
    let t = connect_known(&h.addr.to_string(), &store, &id, "laptop").unwrap();
    let (c, _rx) = Connection::start(t);
    c.call(
        "session.hello",
        json!({"protocol": "idecraft-session", "majors": [1], "build": "t", "client": "window",
               "project": h.project.to_str().unwrap()}),
        Duration::from_secs(5),
    )
    .unwrap();
    let e = c
        .call(
            "fs.write",
            json!({"path": "../outside.txt", "text": "x"}),
            Duration::from_secs(5),
        )
        .unwrap_err();
    assert!(!outside.exists(), "{e}");
    let e = c
        .call(
            "fs.write",
            json!({"path": outside.to_str().unwrap(), "text": "x"}),
            Duration::from_secs(5),
        )
        .unwrap_err();
    assert!(!outside.exists(), "{e}");
    // An oversized frame closes the connection.
    let huge = vec![0u8; 8];
    let mut frame = (u32::MAX).to_be_bytes().to_vec();
    frame.extend_from_slice(&huge);
    c.send_raw(frame);
    assert!(wait(Duration::from_secs(3), || !c.alive()));
}

fn fast_backoff() -> Timing {
    // Refused attempts start a backoff for 127.0.0.1; these tests do not check it.
    Timing {
        backoff: Duration::from_millis(5),
        backoff_cap: Duration::from_millis(5),
        ..Timing::default()
    }
}

/// Unspecified and IPv4-mapped addresses are not loopback: without `--allow-network` the listener
/// refuses them before it reads or creates a key, makes a pairing code or binds anything
/// (`SPEC-0321` behaviour 13, AK-10; `SPEC-0324` behaviour 1).
#[test]
fn ak10_wildcard_and_mapped_addresses_need_the_switch_and_start_nothing() {
    for addr in [
        "0.0.0.0:47100",
        "[::]:47100",
        "[::ffff:127.0.0.1]:47100",
        "[::ffff:0.0.0.0]:47100",
    ] {
        let (_d, root) = scratch();
        let dir = root.join("remote");
        let store = Store::open_file(Side::Serve, &dir).unwrap();
        let console = Arc::new(TestConsole {
            confirm: true,
            grant: vec![],
            slow_rights: Duration::ZERO,
            slow_confirm: Mutex::new(Duration::ZERO),
            lines: Mutex::new(Vec::new()),
        });
        let e = listen(
            ListenOptions {
                addr: addr.parse().unwrap(),
                allow_network: false,
                new_device: true,
                qr: false,
                timing: Timing::default(),
                limits: Limits::default(),
            },
            store,
            Backend::new(BackendConfig::default()),
            console.clone(),
        )
        .err()
        .unwrap_or_else(|| panic!("{addr} was accepted without --allow-network"));
        assert!(matches!(e, ListenError::NotLoopback(_)), "{addr}: {e}");
        assert!(walk(&dir).is_empty(), "{addr}: {:?}", walk(&dir));
        assert!(
            console.lines.lock().unwrap().is_empty(),
            "{addr}: {:?}",
            console.lines.lock().unwrap()
        );
    }
}

/// The pairing window serves one device: a second window that comes with the same code while the
/// first one compares digits is refused, and once the first is stored the used code pairs no one
/// else (`SPEC-0321` behaviour 17, AK-11, AK-13).
#[test]
fn ak11_one_device_at_a_time_and_a_used_code_pairs_no_second() {
    let h = start(true, vec![Right::View], fast_backoff(), false);
    let code = code_of(&h);
    let addr = h.addr.to_string();
    let (_ta, store_a, id_a) = window_store();
    let (_tb, store_b, id_b) = window_store();
    let first = start_pairing(&addr, &code, &id_a, "laptop").unwrap();
    // The host compares digits with the first window now; it stays there until that window
    // answers.
    assert!(wait(Duration::from_secs(5), || {
        h.console
            .lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.starts_with("digits "))
    }));
    assert!(
        start_pairing(&addr, &code, &id_b, "intruder").is_err(),
        "a second window paired while the first compared digits"
    );
    first.confirm(&store_a).unwrap();
    assert!(!h.running.pairing_open());
    std::thread::sleep(Duration::from_millis(20));
    assert!(
        start_pairing(&addr, &code, &id_b, "intruder").is_err(),
        "a used code paired a second window"
    );
    let host = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    let devices = host.devices().unwrap();
    assert_eq!(devices.len(), 1, "{devices:?}");
    assert_eq!(devices[0].fingerprint, fingerprint(&id_a.public));
    assert_eq!(store_a.hosts().unwrap().len(), 1);
    assert!(store_b.hosts().unwrap().is_empty());
}

/// A TCP stream that keeps a copy of every byte the window sends, so a test can replay it as an
/// attacker on the network would.
struct Recorder {
    stream: TcpStream,
    sent: Arc<Mutex<Vec<u8>>>,
}

impl Recorder {
    fn connect(addr: SocketAddr) -> (Self, Arc<Mutex<Vec<u8>>>) {
        let stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let r = Self {
            stream,
            sent: Arc::clone(&sent),
        };
        (r, sent)
    }
}

impl Read for Recorder {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.stream.read(buf)
    }
}

impl Write for Recorder {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.stream.write(buf)?;
        self.sent.lock().unwrap().extend_from_slice(&buf[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

impl Pipe for Recorder {
    fn duplicate(&self) -> std::io::Result<Box<dyn Pipe>> {
        Ok(Box::new(Self {
            stream: self.stream.try_clone()?,
            sent: Arc::clone(&self.sent),
        }))
    }
    fn shut(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
    fn limit_reads(&self, limit: Duration) -> std::io::Result<()> {
        self.stream.set_read_timeout(Some(limit))?;
        self.stream.set_nodelay(true)
    }
}

/// Sends `bytes` to the listener as one stream and returns what came back before it closed.
fn replay(addr: SocketAddr, bytes: &[u8]) -> Vec<u8> {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    // The listener may close before it has read everything; that is the point.
    let _ = s.write_all(bytes);
    let mut back = Vec::new();
    let _ = s.read_to_end(&mut back);
    back
}

fn refusals(console: &TestConsole) -> usize {
    console
        .lines
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with("refused a connection"))
        .count()
}

/// A recorded connection of a paired window, replayed byte for byte, ends in the handshake: the
/// listener's fresh ephemeral key makes the old third message fail, so the write it carried is not
/// applied a second time (`SPEC-0321` AK-7, SEC-8).
#[test]
fn ak7_a_replayed_session_applies_nothing() {
    let h = start(true, vec![Right::View, Right::Edit], fast_backoff(), false);
    let (_t, store, id) = window_store();
    pair(&h, &store, &id);
    let pin = store.host_key(&h.addr.to_string()).unwrap().unwrap();

    let (rec, sent) = Recorder::connect(h.addr);
    let t = connect_known_on(rec, &h.addr.to_string(), &pin, &id, "laptop").unwrap();
    let (c, _rx) = Connection::start(t);
    c.call(
        "session.hello",
        json!({"protocol": "idecraft-session", "majors": [1], "build": "t", "client": "window",
               "project": h.project.to_str().unwrap()}),
        Duration::from_secs(5),
    )
    .unwrap();
    c.call(
        "fs.write",
        json!({"path": "a.txt", "text": "one\n"}),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(h.project.join("a.txt")).unwrap(),
        "one\n"
    );
    std::fs::write(h.project.join("a.txt"), "two\n").unwrap();
    let recorded = sent.lock().unwrap().clone();
    assert!(
        recorded.len() > 1616,
        "only {} bytes recorded",
        recorded.len()
    );

    let before = refusals(&h.console);
    replay(h.addr, &recorded);
    assert!(
        wait(Duration::from_secs(10), || refusals(&h.console) > before),
        "{:?}",
        h.console.lines.lock().unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(h.project.join("a.txt")).unwrap(),
        "two\n",
        "the replayed write was applied"
    );
    let audit = std::fs::read_to_string(h.state.join("remote/audit.jsonl")).unwrap_or_default();
    let writes = audit
        .lines()
        .filter(|l| l.contains("\"method\":\"fs.write\""))
        .count();
    assert_eq!(writes, 1, "{audit}");
}

/// A recorded pairing, replayed, pairs nothing: to the closed pairing window it gets no byte back,
/// and to a new pairing window with another code it fails in the handshake and stores nothing
/// (`SPEC-0321` AK-7, AK-13; behaviour 17).
#[test]
fn ak7_a_replayed_pairing_stores_nothing() {
    let h = start(true, vec![Right::View], fast_backoff(), false);
    let (_t, store, id) = window_store();
    let (rec, sent) = Recorder::connect(h.addr);
    let pending =
        start_pairing_on(rec, &h.addr.to_string(), &code_of(&h), None, &id, "laptop").unwrap();
    pending.confirm(&store).unwrap();
    assert!(!h.running.pairing_open());
    let recorded = sent.lock().unwrap().clone();
    let host_devices = || {
        Store::open_file(Side::Serve, &h.state.join("remote"))
            .unwrap()
            .devices()
            .unwrap()
            .len()
    };
    assert_eq!(host_devices(), 1);

    // The window is closed: the old first message opens nothing and gets no reply.
    let before = refusals(&h.console);
    let back = replay(h.addr, &recorded);
    assert!(back.is_empty(), "{} bytes came back", back.len());
    assert!(wait(Duration::from_secs(10), || refusals(&h.console) > before));

    // A new pairing window with another code: the replay fails in the handshake.
    h.running.stop();
    let console = Arc::new(TestConsole {
        confirm: true,
        grant: vec![Right::View],
        slow_rights: Duration::ZERO,
        slow_confirm: Mutex::new(Duration::ZERO),
        lines: Mutex::new(Vec::new()),
    });
    let again = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            qr: false,
            new_device: true,
            timing: fast_backoff(),
            limits: Limits::default(),
        },
        Store::open_file(Side::Serve, &h.state.join("remote")).unwrap(),
        Backend::new(BackendConfig {
            state_dir: Some(h.state.clone()),
            folder: Some(h.project.clone()),
            peer: "listener".into(),
            ..BackendConfig::default()
        }),
        console.clone(),
    )
    .unwrap();
    assert!(again.pairing_open());
    replay(again.addr, &recorded);
    assert!(
        wait(Duration::from_secs(10), || refusals(&console) >= 1),
        "{:?}",
        console.lines.lock().unwrap()
    );
    let lines = console.lines.lock().unwrap().clone();
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("digits ") || l.starts_with("paired ")),
        "{lines:?}"
    );
    assert_eq!(host_devices(), 1);
    again.stop();
}

/// A stop returns only once nothing listens on the address (`SPEC-0376` behaviour 12): checked
/// right after it returns, many times over, so a socket closed later by the accept thread fails.
#[test]
fn a_stopped_listener_no_longer_accepts() {
    for _ in 0..50 {
        let h = start(true, vec![Right::View], Timing::default(), false);
        h.running.stop_because("window-closed");
        assert!(h.running.stopped());
        assert!(
            TcpStream::connect_timeout(&h.addr, Duration::from_millis(300)).is_err(),
            "{} still accepts after the stop returned",
            h.addr
        );
    }
}

/// `SPEC-0376` behaviour 12: a process that is just starting holds a copy of every socket until
/// its `exec`, close-on-exec or not. A stop returns only once the address refuses connections all
/// the same, and the address can be used again at once.
#[test]
fn nothing_listens_after_a_stop_while_other_processes_start() {
    use std::process::{Child, Command};
    use std::sync::atomic::{AtomicBool, Ordering};
    let done = AtomicBool::new(false);
    let left_open = std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                let end = |mut child: Child| {
                    let _ = child.kill();
                    let _ = child.wait();
                };
                while !done.load(Ordering::Relaxed) {
                    end(Command::new("sleep").arg("30").spawn().unwrap());
                }
            });
        }
        let mut left_open = 0;
        for _ in 0..60 {
            let h = start(false, vec![], Timing::default(), false);
            h.running.stop();
            let refused = TcpStream::connect_timeout(&h.addr, Duration::from_millis(300))
                .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused);
            let free = std::net::TcpListener::bind(h.addr).is_ok();
            left_open += u32::from(!refused || !free);
        }
        done.store(true, Ordering::Relaxed);
        left_open
    });
    assert_eq!(left_open, 0, "of 60 stopped listeners");
}

/// A stop while the shared switch is already stopping the listener returns only with that one, so nothing
/// listens after it either (SPEC-0376 behaviour 12).
#[test]
fn a_second_stop_returns_with_the_first() {
    let h = start(true, vec![Right::View], Timing::default(), true);
    // The first stop says that it closed the listener, and waits here before it can.
    let held = h.console.lines.lock().unwrap();
    let own = Store::open_file(Side::Serve, &h.state.join("remote")).unwrap();
    own.set_access_off(true).unwrap();
    while !h.running.stopped() {
        std::thread::sleep(Duration::from_millis(1));
    }
    std::thread::scope(|s| {
        let second = s.spawn(|| h.running.stop());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!second.is_finished(), "the first is not done");
        drop(held);
        second.join().unwrap();
        assert!(TcpStream::connect(h.addr).is_err());
    });
}
