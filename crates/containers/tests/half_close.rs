//! SPEC-0119 behaviour 1, SPEC-0240 behaviour 4: an engine behind a forwarder (a virtual machine's
//! socket on macOS). The forwarder closes only its writing half when an answer is complete, and
//! macOS sometimes does not wake a reader that is already waiting for exactly that.
#![cfg(unix)]

use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_containers::{DockerHost, ExecOptions};

/// Rounds of each of the four threads.
const ROUNDS: usize = 1500;

/// Copies `from` to `to` and passes the end on as a half-close; `to` stays open for reading.
fn copy(mut from: UnixStream, mut to: UnixStream) {
    let mut buf = [0u8; 4096];
    while let Ok(n @ 1..) = from.read(&mut buf) {
        if to.write_all(&buf[..n]).is_err() {
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Write);
}

/// Forwards every connection on `socket` to `engine`.
fn forward(socket: &Path, engine: PathBuf) {
    let listener = UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let engine = engine.clone();
            std::thread::spawn(move || {
                let up = UnixStream::connect(engine).unwrap();
                let (c, u) = (client.try_clone().unwrap(), up.try_clone().unwrap());
                let back = std::thread::spawn(move || copy(u, c));
                copy(client, up);
                let _ = back.join();
            });
        }
    });
}

#[test]
fn every_answer_ends_behind_a_forwarder_that_half_closes() {
    // Unix socket paths are short: keep them under /tmp.
    let dir = PathBuf::from(format!("/tmp/ihc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    let socket = dir.join("f.sock");
    forward(&socket, engine.socket.clone());
    let host = DockerHost::Unix(socket);
    // The missed end is rare, about one read in some thousand: many rounds, a few at a time.
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for round in 0..ROUNDS {
                    let out = host.exec(
                        "web",
                        &["true".into()],
                        &ExecOptions::default(),
                        Duration::from_secs(20),
                    );
                    let out = out.unwrap_or_else(|e| panic!("round {round}: {e}"));
                    assert_eq!(out.exit_code, Some(0), "round {round}: {out:?}");
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}
