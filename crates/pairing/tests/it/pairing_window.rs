//! The pairing window is held only by a handshake that could pair (`SPEC-0321` behaviour 17):
//! a connection that sends nothing, or only part of message 1, does not block a real pairing.
#![cfg(unix)]

use std::io::Write;
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{
    Console, Limits, ListenOptions, Side, Store, Timing, listen, start_pairing,
};
use ferris_idea_session::{Backend, BackendConfig, Right};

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

fn private_dir() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let p = t.path().canonicalize().unwrap();
    (t, p)
}

#[test]
fn a_stalled_connection_does_not_hold_the_pairing_window() {
    let (_dir, root) = private_dir();
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let backend = Backend::new(BackendConfig {
        state_dir: Some(state.clone()),
        folder: Some(project),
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
            timing: Timing::default(),
            limits: Limits::default(),
        },
        store,
        backend,
        console.clone(),
    )
    .unwrap();
    let code = {
        let lines = console.0.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
        line.rsplit(" code ")
            .next()
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_owned()
    };

    // One connection that sends nothing, one that stalls inside the length prefix of message 1.
    let silent = TcpStream::connect(running.addr).unwrap();
    let mut partial = TcpStream::connect(running.addr).unwrap();
    partial.write_all(&[0x06]).unwrap();
    // Before the fix the first of these claimed the window as soon as it was accepted.
    std::thread::sleep(Duration::from_millis(300));

    let (_wdir, wroot) = private_dir();
    let window = Store::open_file(Side::Window, &wroot.join("remote")).unwrap();
    let id = window.identity().unwrap();
    let started = Instant::now();
    let pending = start_pairing(&running.addr.to_string(), &code, &id, "laptop")
        .expect("pairing while two stalled connections are open");
    // The handshake did not wait for the stalled connections' 10 s limit.
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    pending.confirm(&window).unwrap();
    assert!(
        window
            .host_key(&running.addr.to_string())
            .unwrap()
            .is_some()
    );
    drop((silent, partial));
    running.stop();
}
