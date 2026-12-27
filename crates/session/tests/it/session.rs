//! SPEC-0317 AK-1, AK-2, AK-4 (in process) and the in-process parts of AK-5: the session protocol
//! end to end between a window half and a backend over the in-process transport and the reattach
//! socket.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_session::frame::{Frame, MAX_FRAME, read_frame};
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, Connection, ErrorCode, Inbound, Message, Op,
    Reconnected, Recovery, Right, in_process,
};
use serde_json::json;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-sess-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn backend(dir: &Path) -> Backend {
    Backend::new(BackendConfig {
        folder: Some(dir.join("project")),
        state_dir: Some(dir.join("state")),
        peer: "test:window".into(),
        ..BackendConfig::default()
    })
}

fn connect(b: &Backend) -> ferris_idea_session::Transport {
    let (window, server) = in_process();
    let b = b.clone();
    std::thread::spawn(move || b.serve(server));
    window
}

fn open(b: &Backend, dir: &Path, recovery: Option<Recovery>) -> ClientSession {
    ClientSession::open(
        connect(b),
        &dir.join("project").display().to_string(),
        "test",
        "testhost",
        recovery,
    )
    .unwrap()
}

fn op(at: usize, delete: usize, insert: &str) -> Op {
    Op {
        at,
        delete,
        insert: insert.into(),
    }
}

fn wait_until(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

fn raw_hello(
    conn: &Connection,
    project: &str,
    majors: serde_json::Value,
) -> Result<serde_json::Value, ferris_idea_session::RpcError> {
    conn.call(
        "session.hello",
        json!({"protocol": "idecraft-session", "majors": majors, "build": "t", "client": "window", "project": project}),
        Duration::from_secs(5),
    )
}

#[test]
fn hello_chooses_the_version_and_refuses_bad_folders() {
    let dir = scratch("hello");
    let b = backend(&dir);
    let project = dir.join("project").display().to_string();
    // No common major: refused with both versions.
    let (c, _rx) = Connection::start(connect(&b));
    let e = raw_hello(&c, &project, json!([7])).unwrap_err();
    assert_eq!(e.code, ErrorCode::UnsupportedVersion);
    assert!(
        e.message.contains("[7]") && e.message.contains("[1]"),
        "{e}"
    );
    // A folder that is missing or a file.
    let (c, _rx) = Connection::start(connect(&b));
    let e = raw_hello(&c, &dir.join("nope").display().to_string(), json!([1])).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    std::fs::write(dir.join("file"), "x").unwrap();
    let (c, _rx) = Connection::start(connect(&b));
    let e = raw_hello(&c, &dir.join("file").display().to_string(), json!([1])).unwrap_err();
    assert_eq!(e.code, ErrorCode::Invalid);
    // The real one: session id, token, rights and capabilities.
    let s = open(&b, &dir, None);
    assert_eq!(s.info.major, 1);
    assert_eq!(s.info.session.len(), 32);
    assert!(s.info.rights.contains(&"edit".to_owned()));
    assert!(s.info.capabilities.contains(&"doc.ops".to_owned()));
    assert!(!s.info.capabilities.contains(&"lsp".to_owned()));
    // A second workspace in the same backend is refused: a backend is one workspace, a workspace
    // set holds several (SPEC-0364, `workspaces.rs`).
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let (c, _rx) = Connection::start(connect(&b));
    let e = raw_hello(&c, &dir.join("other").display().to_string(), json!([1])).unwrap_err();
    assert_eq!(e.code, ErrorCode::Invalid);
    // Unknown methods are "method not found"; families not bound yet too.
    for m in ["lsp.start", "nope.nope"] {
        let e = s.call(m, json!({})).unwrap_err();
        assert_eq!(e.number, -32601, "{m}");
    }
    // Audit: open and refusals, never the token.
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    assert!(audit.contains("\"method\":\"session.hello\""), "{audit}");
    assert!(audit.contains("unsupported_version"));
    assert!(!audit.contains(&s.resume_token().expose()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn rights_cancellation_and_deadlines() {
    let dir = scratch("rights");
    std::fs::write(dir.join("project/a.txt"), "abc").unwrap();
    // A session with only `view` (paired rights arrive with M16; here the backend is told so).
    let b = Backend::new(BackendConfig {
        rights: vec![Right::View],
        state_dir: Some(dir.join("state")),
        ..BackendConfig::default()
    });
    let mut s = open(&b, &dir, None);
    s.open_doc("a.txt").unwrap();
    let e = s
        .call(
            "doc.edit",
            json!({"doc": "a.txt", "base": 1, "cseq": 1, "ops": []}),
        )
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted);
    assert!(e.message.contains("`edit`"), "{e}");
    let e = s
        .call("fs.write", json!({"path": "a.txt", "text": "x"}))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted);
    assert_eq!(
        std::fs::read_to_string(dir.join("project/a.txt")).unwrap(),
        "abc"
    );
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    assert!(audit.contains("not_granted"), "{audit}");

    // A long handler of a later family: `$/cancel` and `deadline_ms`.
    let started = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&started);
    b.register(
        "test",
        "test.wait",
        Right::View,
        Arc::new(move |call: &ferris_idea_session::Call| {
            flag.store(true, Ordering::SeqCst);
            while call.cancel.stopped().is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(json!("too late"))
        }),
    );
    let (c, _rx) = Connection::start(connect(&b));
    raw_hello(&c, &dir.join("project").display().to_string(), json!([1])).unwrap();
    let c2 = c.clone();
    let waiter =
        std::thread::spawn(move || c2.call("test.wait", json!({}), Duration::from_secs(10)));
    assert!(wait_until(Duration::from_secs(5), || started.load(Ordering::SeqCst)));
    // The request was the second one on this connection (after the hello).
    c.cancel(2).unwrap();
    assert_eq!(
        waiter.join().unwrap().unwrap_err().code,
        ErrorCode::Cancelled
    );
    let e = c
        .call(
            "test.wait",
            json!({"deadline_ms": 50}),
            Duration::from_secs(10),
        )
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::DeadlineExceeded);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn edits_of_two_windows_meet_and_large_texts_stream_with_credit() {
    let dir = scratch("two");
    std::fs::write(dir.join("project/a.txt"), "hello").unwrap();
    let big = "x".repeat(700 << 10);
    std::fs::write(dir.join("project/big.txt"), &big).unwrap();
    let registry = ferris_idea_editor::documents::DocumentRegistry::default();
    let b = Backend::new(BackendConfig {
        registry: registry.clone(),
        ..BackendConfig::default()
    });
    let mut w1 = open(&b, &dir, None);
    let mut w2 = open(&b, &dir, None);
    w1.open_doc("a.txt").unwrap();
    w2.open_doc("a.txt").unwrap();
    // Both type at the same place before either sees the other.
    w1.edit("a.txt", &[op(5, 0, " world")]).unwrap();
    w2.edit("a.txt", &[op(0, 0, ">> ")]).unwrap();
    w2.edit("a.txt", &[op(8, 0, "!")]).unwrap();
    assert_eq!(w2.doc("a.txt").unwrap().text(), ">> hello!");
    assert!(wait_until(Duration::from_secs(5), || {
        w1.pump(Duration::from_millis(10));
        w2.pump(Duration::from_millis(10));
        w1.pending_edits() == 0
            && w2.pending_edits() == 0
            && w1.doc("a.txt").unwrap().text() == w2.doc("a.txt").unwrap().text()
            && w1.doc("a.txt").unwrap().server_rev == 4
            && w2.doc("a.txt").unwrap().server_rev == 4
    }));
    // Both inserted right after `hello` at once; whichever the backend received first comes first
    // there. Both windows end with the same text and keep every edit.
    let text = w1.doc("a.txt").unwrap().text();
    assert!(
        text == ">> hello world!" || text == ">> hello! world",
        "{text:?}"
    );
    // Agents on the host read the same unsaved text from the registry.
    let doc = registry.get(&dir.join("project/a.txt")).unwrap();
    assert_eq!(doc.text.to_string(), text);
    assert!(doc.modified);
    w1.save("a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("project/a.txt")).unwrap(),
        text
    );
    assert!(wait_until(Duration::from_secs(5), || {
        w2.pump(Duration::from_millis(10));
        !w2.doc("a.txt").unwrap().modified
    }));
    // A text above 512 KiB arrives through a stream with credit (256 KiB at first).
    let d = w1.open_doc("big.txt").unwrap();
    assert_eq!(d.text().len(), big.len());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn malformed_and_oversized_frames_close_and_replays_apply_once() {
    let dir = scratch("frames");
    std::fs::write(dir.join("project/a.txt"), "abc").unwrap();
    let b = backend(&dir);
    let (c, rx) = Connection::start(connect(&b));
    let hello = raw_hello(&c, &dir.join("project").display().to_string(), json!([1])).unwrap();
    c.call("doc.open", json!({"path": "a.txt"}), Duration::from_secs(5))
        .unwrap();
    let edit = json!({"doc": "a.txt", "base": 1, "cseq": 1, "ops": [{"at": 3, "insert": "d"}]});
    let first = c
        .call("doc.edit", edit.clone(), Duration::from_secs(5))
        .unwrap();
    // The same edit again (a replay): acknowledged, not applied twice.
    let again = c.call("doc.edit", edit, Duration::from_secs(5)).unwrap();
    assert_eq!(again["duplicate"], true);
    assert_eq!(again["revision"], first["revision"]);
    let snap = c
        .call(
            "doc.snapshot",
            json!({"doc": "a.txt"}),
            Duration::from_secs(5),
        )
        .unwrap();
    assert_eq!(snap["text"], "abcd");
    // An oversized frame closes the connection; the session waits for reattachment.
    let mut huge = ((MAX_FRAME + 1) as u32).to_be_bytes().to_vec();
    huge.extend_from_slice(&[1, 0, 0, 0, 0]);
    c.send_raw(huge);
    let closed = loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Inbound::Closed(why)) => break why,
            Ok(_) => continue,
            Err(_) => panic!("not closed"),
        }
    };
    assert!(!closed.is_empty());
    let sid = hello["session"].as_str().unwrap();
    assert!(wait_until(Duration::from_secs(5), || b.connected(sid) == Some(false)));
    // A frame with an unknown type closes too.
    let (c, rx) = Connection::start(connect(&b));
    raw_hello(&c, &dir.join("project").display().to_string(), json!([1])).unwrap();
    c.send_raw(vec![0, 0, 0, 5, 9, 0, 0, 0, 0]);
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5)),
        Ok(Inbound::Closed(_))
    ));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn stalled_hellos_and_wrong_tokens_end_connections_and_sessions() {
    let dir = scratch("limits");
    assert_eq!(
        BackendConfig::default().hello_timeout,
        Duration::from_secs(10)
    );
    assert_eq!(BackendConfig::default().reattach, Duration::from_secs(600));
    let quiet = Backend::new(BackendConfig {
        hello_timeout: Duration::from_millis(300),
        ..BackendConfig::default()
    });
    // Nothing sent: closed after the hello time.
    let mut t = connect(&quiet);
    let t0 = Instant::now();
    let mut buf = [0u8; 16];
    assert_eq!(t.reader.read(&mut buf).unwrap(), 0);
    assert!(
        t0.elapsed() >= Duration::from_millis(250),
        "{:?}",
        t0.elapsed()
    );

    // The wrong tokens on a backend with the usual hello time: with 300 ms, a connection whose
    // first message came late on a loaded machine was closed before it was refused.
    let b = Backend::new(BackendConfig::default());
    let mut s = open(&b, &dir, None);
    let sid = s.info.session.clone();
    s.drop_connection();
    assert!(wait_until(Duration::from_secs(5), || b.connected(&sid) == Some(false)));
    // Three wrong tokens end the waiting session.
    for i in 0..3 {
        let (c, _rx) = Connection::start(connect(&b));
        let e = c
            .call(
                "session.resume",
                json!({"session": sid, "token": "00".repeat(32), "last_seq": 0}),
                Duration::from_secs(5),
            )
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied, "{i}");
    }
    assert_eq!(b.connected(&sid), None);
    let e = s.resume(connect(&b)).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_break_keeps_every_edit_and_resumes_with_replay_or_resync() {
    let dir = scratch("resume");
    std::fs::write(dir.join("project/a.txt"), "one\n").unwrap();
    let b = backend(&dir);
    let recovery = Recovery {
        dir: dir.join("window-state/recovery"),
        host: "testhost".into(),
        folder: dir.join("project").display().to_string(),
    };
    let mut w = open(&b, &dir, Some(recovery.clone()));
    let mut other = open(&b, &dir, None);
    w.open_doc("a.txt").unwrap();
    other.open_doc("a.txt").unwrap();
    w.edit("a.txt", &[op(4, 0, "two\n")]).unwrap();
    assert!(w.settle(Duration::from_secs(5)));
    // The connection breaks during typing; the window keeps editing.
    w.drop_connection();
    assert!(!w.connected());
    w.edit("a.txt", &[op(8, 0, "three\n")]).unwrap();
    w.edit("a.txt", &[op(0, 0, "# ")]).unwrap();
    assert_eq!(w.pending_edits(), 2);
    assert!(w.has_recovery("a.txt"));
    let e = w.save("a.txt", false).unwrap_err();
    assert!(
        e.message
            .starts_with("Not saved — reconnecting to testhost"),
        "{e}"
    );
    // Meanwhile another window edits; the replay brings it.
    other.edit("a.txt", &[op(0, 0, "zero\n")]).unwrap();
    assert!(other.settle(Duration::from_secs(5)));
    let r = w.resume(connect(&b)).unwrap();
    assert!(
        matches!(r, Reconnected::Resumed { resync: false, .. }),
        "{r:?}"
    );
    assert!(w.settle(Duration::from_secs(5)));
    let text = w.doc("a.txt").unwrap().text();
    assert_eq!(text, "zero\n# one\ntwo\nthree\n");
    // The save asked for during the break was carried out after the resume.
    assert_eq!(
        std::fs::read_to_string(dir.join("project/a.txt")).unwrap(),
        text
    );
    assert!(!w.has_recovery("a.txt"));
    assert!(
        w.log
            .iter()
            .any(|l| l.contains("saved a.txt after the resume")),
        "{:?}",
        w.log
    );
    assert!(wait_until(Duration::from_secs(5), || {
        other.pump(Duration::from_millis(10));
        other.doc("a.txt").unwrap().text() == text
    }));

    // Resuming after the ring buffer overflowed goes through a resync.
    let small = Backend::new(BackendConfig {
        ring: (2, 1 << 20),
        ..BackendConfig::default()
    });
    std::fs::write(dir.join("project/b.txt"), "b").unwrap();
    let mut w = open(&small, &dir, None);
    let mut other = open(&small, &dir, None);
    w.open_doc("b.txt").unwrap();
    other.open_doc("b.txt").unwrap();
    w.drop_connection();
    w.edit("b.txt", &[op(1, 0, "W")]).unwrap();
    for i in 0..5 {
        other.edit("b.txt", &[op(0, 0, &i.to_string())]).unwrap();
        assert!(other.settle(Duration::from_secs(5)));
    }
    let r = w.resume(connect(&small)).unwrap();
    assert!(
        matches!(r, Reconnected::Resumed { resync: true, .. }),
        "{r:?}"
    );
    assert!(w.tree_stale);
    let mine = w.doc("b.txt").unwrap();
    assert_eq!(mine.text(), "43210bW");
    assert!(mine.local_version.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_new_backend_reconciles_unchanged_and_changed_files() {
    let dir = scratch("gone");
    std::fs::write(dir.join("project/same.txt"), "same\n").unwrap();
    std::fs::write(dir.join("project/changed.txt"), "old\n").unwrap();
    let recovery = Recovery {
        dir: dir.join("window-state/recovery"),
        host: "testhost".into(),
        folder: dir.join("project").display().to_string(),
    };
    let b = Backend::new(BackendConfig {
        reattach: Duration::from_millis(200),
        ..BackendConfig::default()
    });
    let mut w = open(&b, &dir, Some(recovery.clone()));
    w.open_doc("same.txt").unwrap();
    w.open_doc("changed.txt").unwrap();
    w.drop_connection();
    w.edit("same.txt", &[op(5, 0, "mine\n")]).unwrap();
    w.edit("changed.txt", &[op(4, 0, "mine\n")]).unwrap();
    // The reattach period passes; the host file of one document changes meanwhile.
    assert!(b.wait_idle(Duration::from_secs(5)));
    std::fs::write(dir.join("project/changed.txt"), "theirs\n").unwrap();
    assert_eq!(w.resume(connect(&b)).unwrap_err().code, ErrorCode::NotFound);
    let fresh = backend(&dir);
    let r = w.replace_backend(connect(&fresh)).unwrap();
    assert_eq!(
        r,
        Reconnected::NewBackend {
            followed: vec!["same.txt".into()],
            kept: vec!["changed.txt".into()],
        }
    );
    assert_eq!(w.doc("same.txt").unwrap().text(), "same\nmine\n");
    let kept = w.doc("changed.txt").unwrap();
    assert_eq!(kept.text(), "theirs\n");
    assert_eq!(kept.local_version.as_deref(), Some("old\nmine\n"));
    assert!(kept.modified);
    assert!(
        w.log.iter().any(|l| l.contains("kept as local versions")),
        "{:?}",
        w.log
    );
    // Recovery copies exist for both until saved; they never hold the token.
    let copies = Recovery::list(&recovery.dir);
    assert_eq!(copies.len(), 2, "{copies:?}");
    for f in std::fs::read_dir(&recovery.dir).unwrap() {
        let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
        assert!(!text.contains(&w.resume_token().expose()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            std::fs::metadata(&recovery.dir).unwrap().mode() & 0o777,
            0o700
        );
        for f in std::fs::read_dir(&recovery.dir).unwrap() {
            assert_eq!(f.unwrap().metadata().unwrap().mode() & 0o777, 0o600);
        }
    }
    w.save("same.txt", false).unwrap();
    assert_eq!(Recovery::list(&recovery.dir).len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_tree_and_the_disk_reach_the_window() {
    let dir = scratch("watch");
    std::fs::write(dir.join("project/a.txt"), "a\n").unwrap();
    std::fs::write(dir.join("project/b.txt"), "b\n").unwrap();
    let b = backend(&dir);
    let mut w = open(&b, &dir, None);
    let listed = w.list(".").unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(w.list("../").unwrap_err().code, ErrorCode::Invalid);
    w.watch(&["build"]).unwrap();
    w.open_doc("a.txt").unwrap();
    w.open_doc("b.txt").unwrap();
    // A host-side create appears within 1 s; excluded folders stay out.
    let t0 = Instant::now();
    std::fs::create_dir_all(dir.join("project/build")).unwrap();
    std::fs::write(dir.join("project/build/out.o"), "o").unwrap();
    std::fs::write(dir.join("project/new.rs"), "fn x() {}").unwrap();
    assert!(wait_until(Duration::from_secs(3), || {
        w.pump(Duration::from_millis(10));
        w.tree_events
            .iter()
            .any(|e| e["path"] == "new.rs" && e["kind"] == "created")
    }));
    assert!(
        t0.elapsed() < Duration::from_millis(1500),
        "{:?}",
        t0.elapsed()
    );
    assert!(
        !w.tree_events
            .iter()
            .any(|e| e["path"].as_str().unwrap().starts_with("build"))
    );
    // Unmodified document changed on the host: reloaded silently.
    std::fs::write(dir.join("project/a.txt"), "a changed\n").unwrap();
    assert!(wait_until(Duration::from_secs(3), || {
        w.pump(Duration::from_millis(10));
        w.doc("a.txt").unwrap().text() == "a changed\n"
    }));
    assert!(!w.doc("a.txt").unwrap().modified);
    // Modified document changed on the host: the window is told, saving refuses with conflict.
    w.edit("b.txt", &[op(0, 0, "mine ")]).unwrap();
    assert!(w.settle(Duration::from_secs(5)));
    std::fs::write(dir.join("project/b.txt"), "theirs\n").unwrap();
    assert!(wait_until(Duration::from_secs(3), || {
        w.pump(Duration::from_millis(10));
        w.doc("b.txt").unwrap().disk_changed
    }));
    assert_eq!(
        w.save("b.txt", false).unwrap_err().code,
        ErrorCode::Conflict
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("project/b.txt")).unwrap(),
        "theirs\n"
    );
    w.save("b.txt", true).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("project/b.txt")).unwrap(),
        "mine b\n"
    );
    // Paths that leave the project are refused by the backend.
    for bad in ["../outside.txt", "/etc/hosts"] {
        let e = w
            .call("fs.write", json!({"path": bad, "text": "x"}))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Invalid, "{bad}");
        assert_eq!(w.open_doc(bad).unwrap_err().code, ErrorCode::Invalid);
    }
    assert!(!dir.join("outside.txt").exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// A fake backend from before the revision check, as a stale file on a host: the window refuses it
/// when connecting, with what to do, and ends the session it had just opened.
#[test]
fn the_window_refuses_a_backend_older_than_itself() {
    let (window, mut server) = in_process();
    let backend = std::thread::spawn(move || {
        let Ok(Some(f)) = read_frame(&mut server.reader) else {
            return false;
        };
        let Ok(Message::Request { id, .. }) = Message::parse(f.text().unwrap()) else {
            return false;
        };
        let answer = Message::Response {
            id,
            result: Ok(json!({
                "session": "ab", "client": "c1", "major": 1, "build": "ferris-idea 0.11.0",
                "token": "11".repeat(32),
            })),
        };
        let mut w = server.writer;
        Frame::message(answer.to_text()).write_to(&mut w).unwrap();
        let Ok(Some(f)) = read_frame(&mut server.reader) else {
            return false;
        };
        let Ok(Message::Request { id, method, .. }) = Message::parse(f.text().unwrap()) else {
            return false;
        };
        let answer = Message::Response {
            id,
            result: Ok(json!({"unsaved": []})),
        };
        Frame::message(answer.to_text()).write_to(&mut w).unwrap();
        method == "session.bye"
    });
    let Err(e) = ClientSession::open(window, "/p", "t", "stale", None) else {
        panic!("a backend without a revision was accepted");
    };
    assert_eq!(e.code, ErrorCode::UnsupportedVersion);
    assert!(e.message.contains("ferris-idea 0.11.0"), "{e}");
    assert!(e.message.contains("build-backends.sh"), "{e}");
    assert!(backend.join().unwrap(), "the window ended the session");
}

/// A fake backend that answers the hello and then sends a path leaving the project and an
/// oversized frame: the window refuses the path and closes the connection.
#[test]
fn the_window_refuses_what_a_hostile_backend_sends() {
    let (window, mut server) = in_process();
    std::thread::spawn(move || {
        let Ok(Some(f)) = read_frame(&mut server.reader) else {
            return;
        };
        let Ok(Message::Request { id, .. }) = Message::parse(f.text().unwrap()) else {
            return;
        };
        let answer = Message::Response {
            id,
            result: Ok(json!({
                "session": "ab", "client": "c1", "major": 1,
                "minor": ferris_idea_session::hello::MINOR, "token": "11".repeat(32),
            })),
        };
        let mut w = server.writer;
        Frame::message(answer.to_text()).write_to(&mut w).unwrap();
        let bad = Message::notification(
            "fs.changed",
            json!({"seq": 1, "events": [{"kind": "created", "path": "../../.ssh/authorized_keys"},
                                         {"kind": "created", "path": "/etc/passwd"},
                                         {"kind": "created", "path": "ok.txt"}]}),
        );
        Frame::message(bad.to_text()).write_to(&mut w).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let mut huge = ((MAX_FRAME + 1) as u32).to_be_bytes().to_vec();
        huge.extend_from_slice(&[2, 0, 0, 0, 1]);
        let _ = w.write_all(&huge);
        std::thread::sleep(Duration::from_millis(500));
    });
    let mut s = ClientSession::open(window, "/p", "t", "evil", None).unwrap();
    assert!(wait_until(Duration::from_secs(3), || {
        s.pump(Duration::from_millis(10));
        !s.connected()
    }));
    assert_eq!(s.tree_events.len(), 1);
    assert_eq!(s.tree_events[0]["path"], "ok.txt");
    assert_eq!(s.refused.len(), 2, "{:?}", s.refused);
}

#[cfg(unix)]
#[test]
fn the_reattach_socket_is_private_and_speaks_only_resume() {
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixStream;
    let dir = scratch("sock");
    // Unix socket paths are short; the run folder lives below /tmp for this test.
    let run = PathBuf::from(format!("/tmp/idc-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&run);
    std::fs::write(dir.join("project/a.txt"), "a").unwrap();
    let b = Backend::new(BackendConfig {
        run_dir: Some(run.clone()),
        ..BackendConfig::default()
    });
    let mut w = open(&b, &dir, None);
    let sock = b.socket_of(&w.info.session).unwrap();
    assert_eq!(std::fs::metadata(&run).unwrap().mode() & 0o777, 0o700);
    // The socket is 0600 under its name, and only it lies there: it was bound under a hidden name
    // and renamed once private, so no client meets it between bind and chmod.
    assert_eq!(std::fs::metadata(&sock).unwrap().mode() & 0o777, 0o600);
    let names: Vec<_> = std::fs::read_dir(&run)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().all(|n| !n.ends_with(".new")), "{names:?}");
    // Plain JSON and an HTTP request: closed without any content in reply.
    for probe in [
        &b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"session.resume\"}\n"[..],
        &b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"[..],
        &b"SSH-2.0-OpenSSH_9.6\r\n"[..],
    ] {
        let mut s = UnixStream::connect(&sock).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(probe).unwrap();
        let mut got = Vec::new();
        let _ = s.read_to_end(&mut got);
        assert!(got.is_empty(), "{:?}", String::from_utf8_lossy(&got));
    }
    // A framed hello is not accepted on the reattach socket either.
    let mut s = UnixStream::connect(&sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    Frame::message(Message::request(1, "session.hello", json!({})).to_text())
        .write_to(&mut s)
        .unwrap();
    let mut got = Vec::new();
    let _ = s.read_to_end(&mut got);
    assert!(got.is_empty());
    // The real resume works through the socket.
    w.open_doc("a.txt").unwrap();
    w.drop_connection();
    w.edit("a.txt", &[op(1, 0, "b")]).unwrap();
    let stream = UnixStream::connect(&sock).unwrap();
    let reader = stream.try_clone().unwrap();
    let closing = stream.try_clone().unwrap();
    let t = ferris_idea_session::Transport {
        reader: Box::new(reader),
        writer: Box::new(stream),
        closer: Arc::new(move || {
            let _ = closing.shutdown(std::net::Shutdown::Both);
        }),
    };
    assert!(matches!(w.resume(t).unwrap(), Reconnected::Resumed { .. }));
    assert!(w.settle(Duration::from_secs(5)));
    w.save("a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("project/a.txt")).unwrap(),
        "ab"
    );
    // Ending the session removes its socket.
    assert!(w.bye().unwrap().is_empty());
    assert!(wait_until(Duration::from_secs(3), || !sock.exists()));
    let _ = std::fs::remove_dir_all(run);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-0317 AK-2 and AK-7: rounds of breaks, typing during them, an agent's edits and changes on
/// the host, for two windows and an agent: everyone ends with the same text, which is the host's
/// after a save, and no edit is lost.
#[test]
fn breaks_host_changes_and_concurrent_writers_converge() {
    let dir = scratch("stress");
    let file = dir.join("project/s.txt");
    std::fs::write(&file, "start\n").unwrap();
    let b = backend(&dir);
    let mut w = open(&b, &dir, None);
    let mut other = open(&b, &dir, None);
    let mut agent = open(&b, &dir, None);
    for c in [&mut w, &mut other, &mut agent] {
        c.open_doc("s.txt").unwrap();
    }
    let limit = Duration::from_secs(10);
    for round in 0..60 {
        w.drop_connection();
        if round % 3 == 0 {
            other.drop_connection();
        }
        // The agent works while the windows are away, and saves.
        agent.edit("s.txt", &[op(0, 0, "a")]).unwrap();
        assert!(agent.settle(limit), "round {round}");
        agent.save("s.txt", false).unwrap();
        // The host changes the file behind everyone's back.
        let line = format!("host {round}\n");
        std::fs::write(&file, &line).unwrap();
        assert!(
            wait_until(limit, || {
                agent.pump(Duration::from_millis(2));
                agent.doc("s.txt").unwrap().text() == line
            }),
            "round {round}: the backend did not follow the host"
        );
        // The window types during the break on the text it still has.
        if round % 2 == 1 {
            w.edit("s.txt", &[op(0, 0, "w")]).unwrap();
        }
        let r = w.resume(connect(&b)).unwrap();
        assert!(
            matches!(r, Reconnected::Resumed { resync: false, .. }),
            "{r:?}"
        );
        if !other.connected() {
            other.resume(connect(&b)).unwrap();
        }
        assert!(w.settle(limit), "round {round}");
        // The host's text and the window's typing both survive, the same for everyone.
        let typed = round % 2 == 1;
        let complete = |t: &str| t.contains(line.trim_end()) && t.contains('w') == typed;
        assert!(
            wait_until(limit, || {
                w.pump(Duration::from_millis(2));
                other.pump(Duration::from_millis(2));
                agent.pump(Duration::from_millis(2));
                let text = w.doc("s.txt").unwrap().text();
                complete(&text)
                    && other.doc("s.txt").unwrap().text() == text
                    && agent.doc("s.txt").unwrap().text() == text
            }),
            "round {round}: {:?} / {:?} / {:?}",
            w.doc("s.txt").unwrap().text(),
            other.doc("s.txt").unwrap().text(),
            agent.doc("s.txt").unwrap().text(),
        );
        if typed {
            w.save("s.txt", false).unwrap();
            assert_eq!(
                std::fs::read_to_string(&file).unwrap(),
                w.doc("s.txt").unwrap().text()
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// `SPEC-0321` behaviour 18: a session of a paired device has that device's rights and only that
/// device can resume it, even with the right token.
#[test]
fn a_session_of_a_device_cannot_be_taken_over_by_another_device() {
    use ferris_idea_session::{Peer, Right, in_process};
    let dir = scratch("takeover");
    let b = backend(&dir);
    let peer = |name: &str| Peer {
        name: name.to_owned(),
        rights: vec![Right::View],
    };
    let (window, server) = in_process();
    let (me, p) = (b.clone(), peer("device:aaaa:one"));
    std::thread::spawn(move || me.serve_as(server, p));
    let (c, _rx) = Connection::start(window);
    let project = dir.join("project").display().to_string();
    let hello = raw_hello(&c, &project, json!([1])).unwrap();
    assert_eq!(hello["rights"], json!(["view"]));
    let (session, token) = (hello["session"].clone(), hello["token"].clone());
    c.close();

    let resume = |who: &str| {
        let (window, server) = in_process();
        let (me, p) = (b.clone(), peer(who));
        std::thread::spawn(move || me.serve_as(server, p));
        let (c, _rx) = Connection::start(window);
        c.call(
            "session.resume",
            json!({"session": session, "token": token, "last_seq": 0}),
            Duration::from_secs(5),
        )
    };
    let e = resume("device:bbbb:two").unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("another device"), "{e}");
    assert!(resume("device:aaaa:one").is_ok());
}

/// `SPEC-0326` v4 behaviour 14: a paired device may leave `project` empty and gets the served
/// folder; a window without a peer still has to name it.
#[test]
fn a_paired_device_gets_the_served_folder_without_naming_it() {
    let dir = scratch("peer-folder");
    let b = backend(&dir);
    let (window, server) = in_process();
    let me = b.clone();
    let peer = ferris_idea_session::backend::Peer {
        name: "device:test:phone".into(),
        rights: vec![Right::View],
    };
    std::thread::spawn(move || me.serve_as(server, peer));
    let (c, _rx) = Connection::start(window);
    let hello = raw_hello(&c, "", json!([1])).unwrap();
    let served = dir.join("project").display().to_string();
    assert_eq!(hello["root"], served.as_str());
    assert_eq!(hello["rights"], json!(["view"]));
    let (c, _rx) = Connection::start(connect(&b));
    assert_eq!(
        raw_hello(&c, "", json!([1])).unwrap_err().code,
        ErrorCode::NotFound
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// `SPEC-0326` v4 behaviour 22, AK-25: a stream passing the limit while it arrives ends with
/// `too_large`, gets no more credit (the sender stops), and the connection still answers.
#[test]
fn a_stream_passing_the_limit_ends_while_it_arrives() {
    use std::sync::atomic::AtomicUsize;
    let dir = scratch("stream-limit");
    let b = backend(&dir);
    let sent = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&sent);
    b.register(
        "test",
        "test.flood",
        Right::View,
        Arc::new(move |call: &ferris_idea_session::Call| {
            let out = call.session.open_stream().unwrap();
            let id = out.id();
            let counter = Arc::clone(&counter);
            std::thread::spawn(move || {
                let chunk = vec![b'x'; 64 << 10];
                for _ in 0..48 {
                    if !out.write(&chunk) {
                        return;
                    }
                    counter.fetch_add(chunk.len(), Ordering::SeqCst);
                }
                out.close("done");
            });
            Ok(json!({ "stream": id }))
        }),
    );
    let (c, _rx) = Connection::start(connect(&b));
    raw_hello(&c, &dir.join("project").display().to_string(), json!([1])).unwrap();
    c.limit_streams(1 << 20, 2 << 20);
    let v = c
        .call("test.flood", json!({}), Duration::from_secs(5))
        .unwrap();
    let id = v["stream"].as_u64().unwrap() as u32;
    let e = c.stream(id, Duration::from_secs(10)).unwrap_err();
    assert_eq!(e.code, ErrorCode::TooLarge, "{e:?}");
    std::thread::sleep(Duration::from_millis(500));
    // At most the limit, the credit the sender held and one chunk in flight.
    let total = sent.load(Ordering::SeqCst);
    assert!(total < (1 << 20) + (512 << 10), "{total} bytes were sent");
    assert!(
        c.call("session.ping", json!({}), Duration::from_secs(5))
            .is_ok()
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-0385 behaviour 52: with the server's sealed audit log as sink, the lines go there and no
/// plain `remote/audit.jsonl` is written.
#[test]
fn audit_lines_go_to_the_servers_sink_and_not_to_a_plain_file() {
    use ferris_idea_session::audit_sink::{AuditLine, AuditSink};

    #[derive(Default)]
    struct Collect(std::sync::Mutex<Vec<(String, String, String)>>);
    impl AuditSink for Collect {
        fn record(&self, l: &AuditLine<'_>) -> bool {
            self.0.lock().unwrap().push((
                l.peer.to_owned(),
                l.method.to_owned(),
                l.outcome.to_owned(),
            ));
            true
        }
    }

    let dir = scratch("audit-sink");
    let sink = Arc::new(Collect::default());
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("project")),
        state_dir: Some(dir.join("state")),
        peer: "person:prs_abc:Ada".into(),
        audit: Some(sink.clone()),
        ..BackendConfig::default()
    });
    let s = open(&b, &dir, None);
    assert!(wait_until(Duration::from_secs(5), || {
        sink.0
            .lock()
            .unwrap()
            .iter()
            .any(|(_, m, o)| m == "session.hello" && o == "ok")
    }));
    let lines = sink.0.lock().unwrap().clone();
    assert!(
        lines.iter().all(|(p, _, _)| p == "person:prs_abc:Ada"),
        "{lines:?}"
    );
    let token = s.resume_token().expose().to_owned();
    assert!(
        lines
            .iter()
            .all(|(p, m, o)| !(p.clone() + m + o).contains(&token))
    );
    assert!(!dir.join("state/remote/audit.jsonl").exists());
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
}

/// `SPEC-0317` v26 AK-48: a file another client moves, then the folder it is in, while its document
/// is open with unsaved changes. What the first client sends before it hears of the move reaches
/// the file at its new place.
#[test]
fn a_document_follows_a_file_another_client_moves() {
    let dir = scratch("member-move");
    let at = |rel: &str| dir.join("project").join(rel);
    std::fs::create_dir_all(at("sub")).unwrap();
    std::fs::write(at("a.txt"), "alpha\n").unwrap();
    std::fs::write(at("held.txt"), "held\n").unwrap();
    let b = backend(&dir);
    let recovery = Recovery {
        dir: dir.join("recovery"),
        host: "testhost".into(),
        folder: "p".into(),
    };
    let mut mine = open(&b, &dir, Some(recovery));
    let mut other = open(&b, &dir, None);
    mine.open_doc("a.txt").unwrap();
    other.open_doc("a.txt").unwrap();
    mine.edit("a.txt", &[op(0, 0, "one ")]).unwrap();
    assert!(mine.settle(Duration::from_secs(5)));
    assert!(mine.has_recovery("a.txt"));

    other
        .call("fs.rename", json!({"from": "a.txt", "to": "sub/a.txt"}))
        .unwrap();
    // `mine` has read nothing since: it edits and saves by the old name.
    assert!(mine.doc_renames.is_empty());
    mine.edit("a.txt", &[op(0, 0, "two ")]).unwrap();
    mine.save("a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(at("sub/a.txt")).unwrap(),
        "two one alpha\n"
    );
    assert!(!at("a.txt").exists(), "nothing at the old place");
    let moved = vec![("a.txt".to_owned(), "sub/a.txt".to_owned())];
    assert_eq!(std::mem::take(&mut mine.doc_renames), moved);
    let doc = mine.doc("sub/a.txt").unwrap();
    assert!(!doc.modified && !doc.disk_changed);
    assert!(!mine.has_recovery("a.txt") && !mine.has_recovery("sub/a.txt"));

    // The folder moves; unsaved text goes along, with its recovery copy, and both clients agree.
    mine.edit("sub/a.txt", &[op(0, 0, "three ")]).unwrap();
    assert!(mine.settle(Duration::from_secs(5)));
    mine.call("fs.rename", json!({"from": "sub", "to": "new"}))
        .unwrap();
    for s in [&mut mine, &mut other] {
        assert!(wait_until(Duration::from_secs(5), || {
            s.pump(Duration::from_millis(10));
            s.doc("new/a.txt")
                .is_some_and(|d| d.doc == "new/a.txt" && d.text() == "three two one alpha\n")
        }));
    }
    assert!(mine.doc("new/a.txt").unwrap().modified);
    assert!(mine.has_recovery("new/a.txt") && !mine.has_recovery("sub/a.txt"));
    // The watcher sees the move as well, which is no change of the document.
    std::thread::sleep(Duration::from_millis(600));
    other.save("new/a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(at("new/a.txt")).unwrap(),
        "three two one alpha\n"
    );
    assert!(!at("sub").exists());

    // The name of a document that is still open is not free, though its file is gone.
    mine.open_doc("held.txt").unwrap();
    std::fs::remove_file(at("held.txt")).unwrap();
    let e = other
        .call("fs.rename", json!({"from": "new/a.txt", "to": "held.txt"}))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict, "{e}");
    assert!(at("new/a.txt").exists());

    // The old name is a new file's now: it is a document of its own.
    std::fs::write(at("a.txt"), "again\n").unwrap();
    assert_eq!(mine.open_doc("a.txt").unwrap().text(), "again\n");
    mine.close_doc("a.txt").unwrap();
    assert!(mine.doc("new/a.txt").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

/// A window that says goodbye while it still writes (credit for a stream, a last key) gets the
/// answer to `session.bye`, with what is unsaved, however slowly the backend writes it.
#[test]
fn the_answer_to_bye_arrives_while_the_window_still_writes() {
    struct Slow(Box<dyn Write + Send>);
    impl Write for Slow {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            std::thread::sleep(Duration::from_millis(100));
            self.0.write(data)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flush()
        }
    }
    let dir = scratch("bye");
    let b = backend(&dir);
    let (window, mut server) = in_process();
    server.writer = Box::new(Slow(server.writer));
    std::thread::spawn(move || b.serve(server));
    let project = dir.join("project").display().to_string();
    let mut w = ClientSession::open(window, &project, "test", "testhost", None).unwrap();
    let conn = w.connection().unwrap();
    let writing = std::thread::spawn(move || {
        while conn.send_raw(Frame::credit(9, 1).encode().unwrap()) {
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    assert!(w.bye().expect("the answer to bye").is_empty());
    writing.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-0321 behaviour 19: the connection ended before the first call. The call says why, as one
/// does that was already waiting.
#[test]
fn a_call_after_the_end_says_why_the_connection_ended() {
    struct Refused;
    impl Read for Refused {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("the host gave its reason"))
        }
    }
    let (conn, inbox) = Connection::start(ferris_idea_session::Transport {
        reader: Box::new(Refused),
        writer: Box::new(std::io::sink()),
        closer: Arc::new(|| {}),
    });
    // The last thing the reading side does: the end is known before the call.
    let end = inbox.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(&end, Inbound::Closed(why) if why.contains("the host gave its reason")));
    assert!(!conn.alive());
    for _ in 0..2 {
        let e = conn.call("session.hello", json!({}), Duration::from_secs(5));
        let e = e.expect_err("the connection ended");
        assert_eq!(e.code, ErrorCode::Unavailable);
        assert!(e.to_string().contains("the host gave its reason"), "{e}");
    }
}
