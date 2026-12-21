//! `serve --pair --relay --relay-key` as a program (`SPEC-0324` v6 behaviour 7g, AK-18): the real
//! process attached to the real relay on loopback, a device pairing and opening a session through
//! it, a wrong relay key and misuse of the options; the status file and `device key` (v7 AK-19).
#![cfg(unix)]

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::relay::{RelayError, RelayOptions, RunningRelay, dial, run_relay};
use ferris_idea_pairing::relay::{RelayPipe, RelayRoute};
use ferris_idea_pairing::{
    Identity, Limits, Side, Store, Timing, connect_known_on, fingerprint, start_pairing_on,
};
use ferris_idea_session::ClientSession;

const BIN: &str = env!("CARGO_BIN_EXE_ferris-idea-serve");
const MARKER: &str = "serve-relay-marker-8d41";

fn hex(k: &[u8; 32]) -> String {
    k.iter().map(|b| format!("{b:02x}")).collect()
}

fn scratch() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let p = t.path().canonicalize().unwrap();
    (t, p)
}

/// A host state folder with a project; returns the project and the host's key.
fn host_state(root: &Path) -> (PathBuf, PathBuf, [u8; 32]) {
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("a.txt"), format!("{MARKER}\n")).unwrap();
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    (project, state, store.identity().unwrap().public)
}

/// The relay on loopback admitting `allowed`, as `ferris-idea-relay` runs it.
fn relay(root: &Path, allowed: &[&[u8; 32]]) -> (RunningRelay, RelayRoute) {
    let state = root.join("relay");
    let identity = Store::open_file(Side::Serve, &state)
        .unwrap()
        .identity()
        .unwrap();
    let allow = state.join("allow");
    let text: String = allowed.iter().map(|k| format!("{}\n", hex(k))).collect();
    std::fs::write(&allow, text).unwrap();
    std::fs::set_permissions(&allow, std::fs::Permissions::from_mode(0o600)).unwrap();
    let key = identity.public;
    let running = run_relay(
        RelayOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            allow,
            // Host and device share 127.0.0.1: the per-address limit and back-off would count both.
            timing: Timing {
                attempts_per_minute: 1000,
                backoff: Duration::from_millis(1),
                backoff_cap: Duration::from_millis(1),
                ..Timing::default()
            },
            limits: Limits::default(),
            tap: None,
        },
        identity,
        Box::new(|_| {}),
    )
    .unwrap();
    let route = RelayRoute {
        address: running.addr.to_string(),
        key,
    };
    (running, route)
}

/// `serve` behind a pseudo terminal (`script`), so that it can ask to confirm the digits.
struct Serve {
    child: Child,
    stdin: ChildStdin,
    out: Arc<Mutex<String>>,
}

impl Serve {
    fn start(args: &[String], config: &Path) -> Self {
        let mut cmd = if cfg!(target_os = "macos") {
            let mut c = Command::new("script");
            c.args(["-q", "/dev/null", BIN]).args(args);
            c
        } else {
            let line: Vec<String> = std::iter::once(BIN.to_owned())
                .chain(args.iter().cloned())
                .map(|a| format!("'{}'", a.replace('\'', r"'\''")))
                .collect();
            let mut c = Command::new("script");
            c.args(["-qec", &line.join(" "), "/dev/null"]);
            c
        };
        let mut child = cmd
            .env("FERRIS_IDEA_CONFIG_DIR", config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("`script` gives the process a terminal");
        let stdin = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let out = Arc::new(Mutex::new(String::new()));
        let sink = Arc::clone(&out);
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n @ 1..) = stdout.read(&mut buf) {
                sink.lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        });
        Self { child, stdin, out }
    }

    /// The first line holding `needle`, once the process wrote it.
    fn line_with(&self, needle: &str) -> String {
        let t0 = Instant::now();
        loop {
            if let Some(l) = self
                .out
                .lock()
                .unwrap()
                .lines()
                .find(|l| l.contains(needle))
            {
                return l.trim().to_owned();
            }
            assert!(
                t0.elapsed() < Duration::from_secs(60),
                "no line with {needle:?} in:\n{}",
                self.out.lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        // The terminal hangs up with `script`, which ends `serve`.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn args(project: &Path, state: &Path, root: &Path, route: &RelayRoute) -> Vec<String> {
    let mut a: Vec<String> = ["serve"].map(String::from).to_vec();
    a.push(project.display().to_string());
    a.extend(
        [
            "--pair",
            "--listen",
            "127.0.0.1:0",
            "--key-file",
            "--grant",
            "view",
        ]
        .map(String::from),
    );
    a.extend(["--state-dir".into(), state.display().to_string()]);
    a.extend(["--run-dir".into(), root.join("run").display().to_string()]);
    a.extend(["--relay".into(), route.address.clone()]);
    a.extend(["--relay-key".into(), hex(&route.key)]);
    a
}

/// The relay status file once `ok` holds for it (`SPEC-0324` v7 behaviour 7i).
fn status_when(
    state: &Path,
    ok: impl Fn(&serde_json::Value) -> bool,
) -> (serde_json::Value, String) {
    let path = state.join("remote/relay-status.json");
    let t0 = Instant::now();
    loop {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            if ok(&value) {
                let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o600, "{text}");
                return (value, text);
            }
        }
        assert!(
            t0.elapsed() < Duration::from_secs(30),
            "status never matched: {path:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Dials until the host's waiting hops are at the relay.
fn dial_host(route: &RelayRoute, id: &Identity, host: &[u8; 32]) -> RelayPipe {
    let t0 = Instant::now();
    loop {
        match dial(route, id, host) {
            Ok(p) => return p,
            Err(RelayError::NoHost(_)) if t0.elapsed() < Duration::from_secs(30) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("{e}"),
        }
    }
}

#[test]
fn ak18_a_device_pairs_and_opens_a_session_through_the_relay_of_serve() {
    let (_t, root) = scratch();
    let (project, state, host_key) = host_state(&root);
    let window = Store::open_file(Side::Window, &root.join("window")).unwrap();
    let device = window.identity().unwrap();
    let (relay, route) = relay(&root, &[&host_key, &device.public]);
    let serve = Serve::start(&args(&project, &state, &root, &route), &root);

    // The start line names the relay and its key's fingerprint, never the key.
    let line = serve.line_with("relay key fingerprint");
    assert!(line.contains(&route.address), "{line}");
    assert!(line.contains(&fingerprint(&route.key)), "{line}");
    assert!(!serve.out.lock().unwrap().contains(&hex(&route.key)));

    let code_line = serve.line_with(" code ");
    let code = code_line
        .rsplit(" code ")
        .next()
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .to_owned();
    let path = format!(
        "paired://{}@relay?k={}&h={}",
        route.address,
        hex(&route.key),
        hex(&host_key)
    );
    let pipe = dial_host(&route, &device, &host_key);
    let pending = start_pairing_on(pipe, &path, &code, Some(&host_key), &device, "laptop").unwrap();
    let digits = pending.digits().to_owned();
    let confirmed = std::thread::spawn(move || pending.confirm(&window).map(|_| window));
    // The process shows the same digits and asks; the owner says yes.
    serve.line_with(&format!("Digits: {digits}"));
    let mut stdin = &serve.stdin;
    stdin.write_all(b"y\n").unwrap();
    let window = confirmed.join().unwrap().unwrap();
    assert_eq!(window.host_key(&path).unwrap(), Some(host_key));

    let pipe = dial_host(&route, &device, &host_key);
    let t = connect_known_on(pipe, &path, &host_key, &device, "laptop").unwrap();
    let mut s = ClientSession::open(t, project.to_str().unwrap(), "test", "paired", None).unwrap();
    assert_eq!(s.open_doc("a.txt").unwrap().text(), format!("{MARKER}\n"));
    drop(s);

    // AK-19: the status names the relay and its fingerprint, the joins and two waiting hops again.
    let (status, text) = status_when(&state, |v| {
        v["joined"].as_u64() >= Some(2) && v["waiting_hops"] == 2
    });
    assert_eq!(status["relay"], route.address.as_str());
    assert_eq!(
        status["relay_key_fingerprint"],
        fingerprint(&route.key).as_str()
    );
    assert!(status["last_error"].is_null(), "{text}");
    for secret in [
        hex(&route.key),
        hex(&host_key),
        hex(&device.public),
        code.clone(),
    ] {
        assert!(!text.contains(&secret), "{text}");
    }
    assert!(!text.contains("laptop"), "{text}");
    // Switching access off ends the listener, which removes the file.
    let off = Command::new(BIN)
        .args(["serve", "--access-off", "--key-file", "--state-dir"])
        .arg(&state)
        .env("FERRIS_IDEA_CONFIG_DIR", &root)
        .output()
        .unwrap();
    assert!(off.status.success(), "{off:?}");
    let file = state.join("remote/relay-status.json");
    let t0 = Instant::now();
    while file.exists() && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!file.exists(), "the ended listener removes its status");
    drop(serve);
    relay.stop();
}

#[test]
fn ak18_a_wrong_relay_key_is_reported_and_no_device_gets_through() {
    let (_t, root) = scratch();
    let (project, state, host_key) = host_state(&root);
    let (_w, keys) = scratch();
    let device = Store::open_file(Side::Window, &keys.join("window"))
        .unwrap()
        .identity()
        .unwrap();
    let (relay, route) = relay(&root, &[&host_key, &device.public]);
    let wrong = RelayRoute {
        address: route.address.clone(),
        key: [7u8; 32],
    };
    let serve = Serve::start(&args(&project, &state, &root, &wrong), &root);
    let line = serve.line_with("closed the connection");
    assert!(line.contains("not the one given"), "{line}");
    assert!(
        matches!(dial(&route, &device, &host_key), Err(RelayError::NoHost(_))),
        "no waiting hop of the host is at the relay"
    );
    let (status, text) = status_when(&state, |v| v["last_error"].is_string());
    assert!(text.contains("closed the connection"), "{text}");
    assert_eq!(status["waiting_hops"], 0);
    assert!(!text.contains(&hex(&wrong.key)), "{text}");
    drop(serve);
    relay.stop();
}

#[test]
fn ak18_relay_options_without_pair_alone_or_with_a_bad_key_are_refused() {
    let (_t, root) = scratch();
    let key = "ab".repeat(32);
    let folder = root.display().to_string();
    let cases: [(&[&str], &str); 5] = [
        (
            &["--stdio", "--relay", "127.0.0.1:47200", "--relay-key", &key],
            "--pair",
        ),
        (
            &[
                "--devices",
                "--relay",
                "127.0.0.1:47200",
                "--relay-key",
                &key,
            ],
            "--pair",
        ),
        (&["--pair", "--relay", "127.0.0.1:47200"], "--relay-key"),
        (&["--pair", "--relay-key", &key], "--relay "),
        (
            &[
                "--pair",
                "--relay",
                "127.0.0.1:47200",
                "--relay-key",
                "abc123",
            ],
            "64 hex digits",
        ),
    ];
    for (extra, why) in cases {
        let out = Command::new(BIN)
            .args(["serve", &folder, "--key-file", "--state-dir", &folder])
            .args(extra)
            .env("FERRIS_IDEA_CONFIG_DIR", &root)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{extra:?}: {err}");
        assert!(err.contains(why), "{extra:?}: {err}");
        assert!(!err.contains("listening"), "{extra:?}: {err}");
    }
}

/// AK-19: `device key` prints the public key of the device's key store and its fingerprint.
#[test]
fn ak19_device_key_prints_the_public_key_of_the_key_store() {
    let (_t, root) = scratch();
    let out = Command::new(BIN)
        .args(["device", "key"])
        .env("FERRIS_IDEA_CONFIG_DIR", &root)
        .env("FERRIS_IDEA_KEY_FILE", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let shown: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let public = Store::open_file(Side::Window, &root.join("remote"))
        .unwrap()
        .identity()
        .unwrap()
        .public;
    assert_eq!(shown["public_key"], hex(&public).as_str());
    assert_eq!(shown["fingerprint"], fingerprint(&public).as_str());
    assert_eq!(
        shown.as_object().unwrap().len(),
        2,
        "nothing else, no private key"
    );
}
