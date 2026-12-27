//! SPEC-0386 v3 AK-23 and the host's part of AK-24: the server's forwarder into the workspace
//! checks every call before a byte reaches the inner backend, and while no workspace runs only the
//! methods that start one start it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_host::workspace::{
    InnerSession, MAX_DROPPED, Route, STOPPED, TABLE, Workspace, bind_forwarder,
};
use ferris_idea_session::backend::RoomLink;
use ferris_idea_session::frame::{Frame, FrameKind, read_frame};
use ferris_idea_session::hello::{MAJOR, PROTOCOL};
use ferris_idea_session::transport::INITIAL_CREDIT;
use ferris_idea_session::{
    Backend, BackendConfig, Call, ClientSession, Connection, ErrorCode, Handler, Inbound, Message,
    Right, RpcError, StreamIn, in_process,
};
use serde_json::{Value, json};

/// A workspace whose inner backend is the host's own families in process.
struct Fake {
    project: PathBuf,
    running: AtomicBool,
    /// Its container is still there although it does not run: it starts, stops or was not removed.
    left: AtomicBool,
    starts: AtomicUsize,
    attaches: AtomicUsize,
    inner: Backend,
    /// The project folder as the inner backend sees it.
    root: String,
    /// The hellos of the inner sessions, in order.
    hellos: Mutex<Vec<InnerSession>>,
    /// Each inner session's connection and a way to say anything from inside, as a hostile
    /// inner backend would.
    taps: Mutex<Vec<(Connection, mpsc::Sender<Inbound>)>>,
    /// When set, the next hello waits inside until something is sent, as a stalling container's.
    stall: Mutex<Option<mpsc::Receiver<()>>>,
}

impl Workspace for Fake {
    fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn gone(&self) -> Result<(), RpcError> {
        if self.left.load(Ordering::SeqCst) {
            return Err(RpcError::new(ErrorCode::Unavailable, "workspace-stopping"));
        }
        Ok(())
    }

    fn start(&self, _call: &Call) -> Result<(), RpcError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        self.running.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn attach(&self, s: &InnerSession) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
        // Before it counts: a test that sees this hello counted knows that no other one stalls.
        let stall = self.stall.lock().unwrap().take();
        self.attaches.fetch_add(1, Ordering::SeqCst);
        self.hellos.lock().unwrap().push(s.clone());
        if let Some(stall) = stall {
            let _ = stall.recv();
        }
        let (window, server) = in_process();
        let inner = self.inner.clone();
        std::thread::spawn(move || inner.serve(server));
        let (conn, inbox) = Connection::start(window);
        let hello = json!({
            "protocol": PROTOCOL, "majors": [MAJOR], "build": "test", "client": "window",
            "project": self.project.display().to_string(), "capabilities": ["fs", "event"],
        });
        conn.call("session.hello", hello, Duration::from_secs(10))?;
        let (tx, rx) = mpsc::channel();
        let real = tx.clone();
        std::thread::spawn(move || {
            for e in inbox {
                if real.send(e).is_err() {
                    break;
                }
            }
        });
        self.taps.lock().unwrap().push((conn.clone(), tx));
        Ok((conn, rx))
    }

    fn documents(&self) -> Result<Connection, RpcError> {
        crate::mirror::attach(&self.inner, &self.project, crate::mirror::documents_peer())
            .map(|(conn, _)| conn)
    }

    fn root(&self) -> String {
        self.root.clone()
    }
}

/// Every session is a guest of the room, or (`false`) a member named after its session; none has
/// a seat while `seated` is false.
struct Guests {
    guest: bool,
    seated: AtomicBool,
}

fn room(guest: bool) -> Arc<Guests> {
    Arc::new(Guests {
        guest,
        seated: AtomicBool::new(true),
    })
}

impl RoomLink for Guests {
    fn exists(&self) -> bool {
        true
    }

    fn workspace(&self, _root: &Path) -> Option<(ferris_idea_session::docs::StoreSink, PathBuf)> {
        None
    }
    fn gate(
        &self,
        _b: &Backend,
        _s: &ferris_idea_session::backend::SessionHandle,
        _peer: &str,
        _method: &str,
    ) -> Result<(), RpcError> {
        Ok(())
    }
    fn next_group(&self) -> u64 {
        0
    }
    fn anonymous_link_live(&self, _root: &Path, _link: &str) -> bool {
        false
    }
    fn seat(&self, sid: &str) -> Option<ferris_idea_session::RoomSeat> {
        self.seated
            .load(Ordering::SeqCst)
            .then(|| ferris_idea_session::RoomSeat {
                name: format!("person of {sid}"),
                client: sid.into(),
                guest: self.guest,
            })
    }
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-wsfwd-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    std::fs::write(dir.join("p/one.rs"), "fn needle() {}\n").unwrap();
    // No text, so that a read of it answers with a stream.
    std::fs::write(dir.join("p/one.bin"), [0xff]).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// An inner backend without families: a test binds what the workspace answers.
fn bare(dir: &Path) -> Backend {
    let inner = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("inner")),
        peer: "test:server".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    inner.take_documents_from(ferris_idea_host::mirror::PEER);
    inner
}

/// The server with `rights`, its fake workspace (`running` or not), and one open session.
fn server(dir: &Path, rights: Vec<Right>, running: bool) -> (Backend, Arc<Fake>, ClientSession) {
    let inner = bare(dir);
    let options = HostOptions {
        language_servers: false,
        shell: Some("/bin/sh".into()),
        ..HostOptions::default()
    };
    ferris_idea_host::bind(&inner, options);
    let root = dir.join("p").display().to_string();
    server_on(dir, rights, running, inner, root)
}

/// [`server`] whose workspace is `inner`, with its project folder at `root` inside.
fn server_on(
    dir: &Path,
    rights: Vec<Right>,
    running: bool,
    inner: Backend,
    root: String,
) -> (Backend, Arc<Fake>, ClientSession) {
    let fake = Arc::new(Fake {
        project: dir.join("p"),
        running: AtomicBool::new(running),
        left: AtomicBool::new(false),
        starts: AtomicUsize::new(0),
        attaches: AtomicUsize::new(0),
        inner,
        root,
        hellos: Mutex::default(),
        taps: Mutex::default(),
        stall: Mutex::default(),
    });
    let outer = Backend::new(BackendConfig {
        state_dir: Some(dir.join("outer")),
        peer: "test:window".into(),
        rights,
        ..BackendConfig::default()
    });
    bind_forwarder(&outer, fake.clone());
    let session = open(&outer, dir);
    (outer, fake, session)
}

/// Another session of a person on the server.
fn open(outer: &Backend, dir: &Path) -> ClientSession {
    let (window, srv) = in_process();
    let b = outer.clone();
    std::thread::spawn(move || b.serve(srv));
    let project = dir.join("p").display().to_string();
    ClientSession::open(window, &project, "test", "testhost", None).unwrap()
}

/// The `term.*` events that reach `s` within `wait`.
fn events(
    s: &mut ClientSession,
    rx: &mpsc::Receiver<(String, Value)>,
    wait: Duration,
) -> Vec<Value> {
    s.pump(wait);
    rx.try_iter().map(|(_, v)| v).collect()
}

fn call(s: &ClientSession, method: &str, params: Value) -> Result<Value, RpcError> {
    s.call_within(method, params, Duration::from_secs(30))
}

/// AK-23: for each method and each role, guest included, the refusal comes before the inner
/// side is reached; a method outside the table is refused.
#[test]
fn every_refusal_comes_before_the_workspace_is_reached() {
    let dir = scratch("refuse");
    let viewer = vec![Right::View];
    let editor = vec![Right::View, Right::Edit];
    let runner = vec![
        Right::View,
        Right::Edit,
        Right::Run,
        Right::Debug,
        Right::VcsWrite,
    ];
    for rights in [viewer, editor, runner] {
        let (_b, fake, s) = server(&dir, rights.clone(), true);
        for &(method, right, ..) in TABLE.iter().filter(|r| !rights.contains(&r.1)) {
            assert!(
                call(&s, method, json!({})).is_err(),
                "{method} without {right:?}"
            );
        }
        assert_eq!(fake.attaches.load(Ordering::SeqCst), 0, "{rights:?}");
    }
    let (b, fake, s) = server(&dir, Right::ALL.to_vec(), true);
    for (method, params) in [
        ("git.base", json!({"path": "/etc/passwd"})),
        ("term.open", json!({"cwd": "../.."})),
        ("run.start", json!({"context": {"doc": "../../x.rs"}})),
        (
            "lsp.hover",
            json!({"uri": "file:///etc/passwd", "line": 0, "character": 0}),
        ),
        ("run.list", json!({"path": "src"})),
        ("search.text", json!({"query": "x".repeat(1 << 20)})),
        ("run.trust", json!({})),
        ("ui.snapshot", json!({})),
    ] {
        assert!(call(&s, method, params).is_err(), "{method}");
    }
    assert_eq!(fake.attaches.load(Ordering::SeqCst), 0);
    b.attach_room(room(true));
    for &(method, ..) in TABLE {
        let e = call(&s, method, json!({})).expect_err(method);
        assert_eq!(e.code, ErrorCode::NotGranted, "{method}: {e:?}");
    }
    assert_eq!(fake.attaches.load(Ordering::SeqCst), 0);
    assert_eq!(fake.starts.load(Ordering::SeqCst), 0);
}

/// AK-24, the host's part: with a stopped workspace a viewer searches the server's text, the run
/// functions answer `workspace-stopped`, and only a method that starts one starts it; once it
/// runs, a request goes through one inner session and its answer comes back.
#[test]
fn a_stopped_workspace_answers_stopped_and_starts_only_for_a_run() {
    let dir = scratch("stopped");
    let (_b, fake, s) = server(&dir, Right::ALL.to_vec(), false);
    let found = call(&s, "search.text", json!({"query": "needle"})).unwrap();
    assert!(found.to_string().contains("one.rs"), "{found}");
    // Behaviour 48: not while its container may still be there, whose programs could change the files.
    fake.left.store(true, Ordering::SeqCst);
    let mut asked = 0;
    for row in TABLE.iter().filter(|r| r.3 == Route::Search) {
        let params = match row.0 {
            "search.excerpt" => json!({"path": "one.rs"}),
            _ => json!({"query": "needle"}),
        };
        let e = call(&s, row.0, params).expect_err(row.0);
        assert_eq!(e.message, "workspace-stopping", "{}: {e}", row.0);
        asked += 1;
    }
    assert_eq!(asked, 4, "search.text, .excerpt, .files, .everywhere");
    fake.left.store(false, Ordering::SeqCst);
    for method in ["git.status", "lsp.hover", "run.list", "term.list"] {
        let e = call(&s, method, json!({})).expect_err(method);
        assert_eq!(
            (e.code, e.message.as_str()),
            (ErrorCode::Unavailable, STOPPED)
        );
    }
    assert_eq!(fake.starts.load(Ordering::SeqCst), 0);
    assert_eq!(fake.attaches.load(Ordering::SeqCst), 0);
    let all = TABLE.iter().filter(|r| r.3 == Route::Starts).count();
    assert_eq!(
        all, 6,
        "term.open, run.start, dap.start, dap.attach, mcp.call, capabilities.call"
    );
    let opened = call(&s, "term.open", json!({"cols": 80, "rows": 24})).unwrap();
    let term = opened["term"].as_str().expect("a terminal id").to_owned();
    assert_eq!(fake.starts.load(Ordering::SeqCst), 1);
    let listed = call(&s, "term.list", json!({})).unwrap();
    assert!(listed.to_string().contains(&term), "{listed}");
    call(&s, "term.close", json!({ "term": term })).unwrap();
    assert_eq!(fake.attaches.load(Ordering::SeqCst), 1, "one inner session");
}

/// AK-25 and AK-26, the host's part: what comes from inside reaches only the session that owns
/// it. A container that sends one client's terminal event on another client's inner session, or
/// names another client's terminal, reaches nobody; a request from inside reaches nobody; a client
/// cannot name another client's terminal; a flood ends the inner session.
#[test]
fn a_foreign_id_from_inside_reaches_nobody() {
    let dir = scratch("foreign");
    let (outer, fake, mut a) = server(&dir, Right::ALL.to_vec(), true);
    let mut b = open(&outer, &dir);
    let size = json!({"cols": 80, "rows": 24});
    let ta = call(&a, "term.open", size.clone()).unwrap()["term"]
        .as_str()
        .unwrap()
        .to_owned();
    let tb = call(&b, "term.open", size).unwrap()["term"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        fake.attaches.load(Ordering::SeqCst),
        2,
        "one inner session each"
    );
    let e = call(&a, "term.close", json!({ "term": tb })).expect_err("another's terminal");
    assert_eq!(e.code, ErrorCode::NotFound, "{e:?}");
    let (rxa, rxb) = (a.listen_host("term."), b.listen_host("term."));
    let inside = fake.taps.lock().unwrap()[0].1.clone();
    let say = |method: &str, params: Value| {
        inside
            .send(Inbound::Notification {
                method: method.into(),
                params,
            })
            .unwrap();
    };
    say("term.exited", json!({ "term": tb, "code": 9 }));
    say("term.exited", json!({ "term": 7, "code": 9 }));
    say("room.term", json!({ "term": ta }));
    say("fs.changed", json!({ "path": "one.rs" }));
    inside
        .send(Inbound::Request {
            id: json!(1),
            method: "fs.write".into(),
            params: json!({}),
        })
        .unwrap();
    say("term.exited", json!({ "term": ta, "code": 0 }));
    let got = events(&mut a, &rxa, Duration::from_secs(2));
    assert_eq!(got.len(), 1, "only its own terminal's event: {got:?}");
    assert_eq!(got[0]["term"], json!(ta));
    assert!(events(&mut b, &rxb, Duration::from_millis(300)).is_empty());
    // What was dropped above counts too, so the inner session may end before the last of these is
    // sent; then nobody takes the rest.
    for _ in 0..=MAX_DROPPED {
        let (method, params) = ("term.exited".into(), json!({ "term": tb }));
        if (inside.send(Inbound::Notification { method, params })).is_err() {
            break;
        }
    }
    let a_inner = fake.taps.lock().unwrap()[0].0.clone();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while a_inner.alive() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!a_inner.alive(), "a flood ends the inner session");
    assert!(events(&mut b, &rxb, Duration::from_millis(300)).is_empty());
    call(&b, "term.close", json!({ "term": tb })).expect("the other client keeps working");
}

/// AK-26, the host's part: when a person's session ends, its inner session ends with it within
/// one second, and the other person's does not.
#[test]
fn the_inner_session_ends_with_the_persons_session() {
    let dir = scratch("ends");
    let (outer, fake, mut a) = server(&dir, Right::ALL.to_vec(), true);
    let b = open(&outer, &dir);
    call(&a, "term.list", json!({})).unwrap();
    call(&b, "term.list", json!({})).unwrap();
    let taps: Vec<Connection> = fake
        .taps
        .lock()
        .unwrap()
        .iter()
        .map(|t| t.0.clone())
        .collect();
    assert_eq!(taps.len(), 2);
    a.bye().unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(1);
    while taps[0].alive() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !taps[0].alive(),
        "the inner session outlived its person's session"
    );
    assert!(taps[1].alive());
    call(&b, "term.list", json!({})).unwrap();
}

/// Waits up to `limit` for `done`.
fn within(limit: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + limit;
    while !done() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    done()
}

/// AK-25, the host's part: a container that never ends a stream does not hold the person's
/// window. The answer comes at once with a stream of the server's, the bytes flow, other requests
/// answer meanwhile, and when the window closes its stream the container's stream is closed too.
#[test]
fn an_endless_stream_from_inside_does_not_hold_the_window() {
    let dir = scratch("endless");
    let inner = bare(&dir);
    let closed = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&closed);
    let open_term: Handler = Arc::new(move |call: &Call| {
        let out = call.session.open_stream().expect("a connection");
        let id = out.id();
        let (ended, stop) = (Arc::new(AtomicBool::new(false)), Arc::clone(&seen));
        let e = Arc::clone(&ended);
        call.session.on_input(
            id,
            Arc::new(move |i| {
                if let StreamIn::Closed(_) = i {
                    e.store(true, Ordering::SeqCst);
                    stop.store(true, Ordering::SeqCst);
                }
            }),
        );
        // Never closed: it writes until the window ends it.
        std::thread::spawn(move || {
            while !ended.load(Ordering::SeqCst) && out.write(&[b'x'; 512]) {
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        Ok(json!({ "term": "t1", "stream": id, "cwd": "." }))
    });
    inner.register("term", "term.open", Right::Run, open_term);
    inner.register(
        "term",
        "term.list",
        Right::View,
        Arc::new(|_: &Call| Ok(json!({ "terms": [] }))),
    );
    let root = dir.join("p").display().to_string();
    let (_outer, _fake, mut s) = server_on(&dir, Right::ALL.to_vec(), true, inner, root);
    let opened = call(&s, "term.open", json!({"cols": 80, "rows": 24})).unwrap();
    let stream = u32::try_from(opened["stream"].as_u64().expect("a stream")).unwrap();
    let conn = s.connection().expect("connected");
    let (bytes, done) = conn.read_stream(stream, Duration::from_secs(5));
    assert!(!bytes.is_empty() && done.is_none(), "{done:?}");
    call(&s, "term.list", json!({})).expect("the window is not held");
    assert!(
        !closed.load(Ordering::SeqCst),
        "both answers came while the container's stream went on"
    );
    conn.close_stream(stream, "closed");
    assert!(
        within(Duration::from_secs(2), || closed.load(Ordering::SeqCst)),
        "the container's stream outlived the window's"
    );
    s.bye().expect("the session ends at once");
}

/// Whether the end of `stream` was sent before this is asked, without a clock: a file read now comes
/// on a stream too, and streams leave a connection in the order they were written.
fn ended_by_now(s: &ClientSession, conn: &Connection, stream: u32) -> bool {
    let read = call(s, "fs.read", json!({"path": "one.bin"})).unwrap();
    let file = u32::try_from(read["stream"].as_u64().unwrap()).unwrap();
    conn.stream(file, Duration::from_secs(10)).unwrap();
    conn.read_stream(stream, Duration::ZERO).1.is_some()
}

/// AK-26, the host's part: a lost right ends that person's inner session at once, with its
/// streams; their next request goes through a new inner session that has only the rights left.
#[test]
fn a_lost_right_ends_the_inner_session_at_once() {
    let dir = scratch("lost");
    let (outer, fake, s) = server(&dir, Right::ALL.to_vec(), true);
    let other = open(&outer, &dir);
    let opened = call(&s, "term.open", json!({"cols": 80, "rows": 24})).unwrap();
    let stream = u32::try_from(opened["stream"].as_u64().unwrap()).unwrap();
    call(&other, "term.list", json!({})).unwrap();
    let conn = s.connection().unwrap();
    conn.open_sending(stream);
    conn.send_data(stream, b"echo typed-$((40+2))\n", Duration::from_secs(5))
        .expect("typing goes in");
    let mut shown = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    while !String::from_utf8_lossy(&shown).contains("typed-42") && Instant::now() < end {
        shown.extend(conn.read_stream(stream, Duration::from_millis(200)).0);
    }
    assert!(
        String::from_utf8_lossy(&shown).contains("typed-42"),
        "the terminal's own output"
    );
    let taps: Vec<Connection> = fake
        .taps
        .lock()
        .unwrap()
        .iter()
        .map(|t| t.0.clone())
        .collect();
    outer.narrow_session(&s.info.session, &[Right::View]);
    // Not within some time: when the right is gone, so is the inner session.
    assert!(
        !taps[0].alive(),
        "the inner session kept a right the person lost"
    );
    assert!(
        ended_by_now(&s, &conn, stream),
        "the terminal's stream kept going"
    );
    assert!(taps[1].alive(), "another person's inner session goes on");
    call(&s, "term.list", json!({})).expect("reading is left");
    let hellos = fake.hellos.lock().unwrap();
    assert_eq!(hellos.len(), 3);
    assert_eq!(hellos[2].rights, vec![Right::View]);
}

/// Behaviour 60 (AK-26): a window that takes nothing of a terminal's output (no credit) when its
/// person loses the right gets the end of the stream at once, and never the output that waited for
/// it, also when it takes more later.
#[test]
fn output_that_waited_never_goes_out_after_a_lost_right() {
    let dir = scratch("waited");
    let inner = bare(&dir);
    let open_term: Handler = Arc::new(|call: &Call| {
        let out = call.session.open_stream().expect("a connection");
        let id = out.id();
        std::thread::spawn(move || while out.write(&[b'x'; 4096]) {});
        Ok(json!({ "term": "t1", "stream": id, "cwd": "." }))
    });
    inner.register("term", "term.open", Right::Run, open_term);
    let root = dir.join("p").display().to_string();
    let (outer, _fake, _s) = server_on(&dir, Right::ALL.to_vec(), true, inner, root);

    // A window that decides itself when it takes more: the frames it got.
    let (window, srv) = in_process();
    let b = outer.clone();
    std::thread::spawn(move || b.serve(srv));
    let frames = Arc::new(Mutex::new(Vec::<Frame>::new()));
    let (seen, mut reader, writer) = (Arc::clone(&frames), window.reader, window.writer);
    std::thread::spawn(move || {
        while let Ok(Some(f)) = read_frame(&mut reader) {
            seen.lock().unwrap().push(f);
        }
    });
    let writer = Mutex::new(writer);
    let send = |f: Frame| f.write_to(&mut *writer.lock().unwrap()).unwrap();
    let credit = |stream: u32, bytes: u32| send(Frame::credit(stream, bytes));
    let ask = |id: u64, method: &str, params: Value| -> Value {
        send(Frame::message(
            Message::request(id, method, params).to_text(),
        ));
        let answer = || {
            let frames = frames.lock().unwrap();
            frames.iter().find_map(|f| match Message::parse(f.text()?) {
                Ok(Message::Response { id: of, result }) if of == json!(id) => Some(result),
                _ => None,
            })
        };
        assert!(within(Duration::from_secs(10), || answer().is_some()));
        answer().unwrap().unwrap()
    };
    let hello = json!({
        "protocol": PROTOCOL, "majors": [MAJOR], "build": "test", "client": "slow",
        "project": dir.join("p").display().to_string(), "capabilities": ["fs", "event"],
    });
    let sid = ask(1, "session.hello", hello)["session"]
        .as_str()
        .unwrap()
        .to_owned();
    let opened = ask(2, "term.open", json!({"cols": 80, "rows": 24}));
    let stream = u32::try_from(opened["stream"].as_u64().unwrap()).unwrap();
    let got = |of: u32, kind: FrameKind| {
        let frames = frames.lock().unwrap();
        let mine = frames.iter().filter(|f| f.stream == of && f.kind == kind);
        mine.map(|f| f.payload.len() as u64).collect::<Vec<_>>()
    };
    let bytes = || got(stream, FrameKind::Data).iter().sum::<u64>();
    assert!(
        within(Duration::from_secs(10), || bytes() == INITIAL_CREDIT),
        "the first credit is used up"
    );

    outer.narrow_session(&sid, &[Right::View]);
    // Without a clock: a file read after that comes on a stream too, and streams leave a connection in
    // the order they were written.
    let file = |id: u64| {
        let read = ask(id, "fs.read", json!({"path": "one.bin"}));
        let of = u32::try_from(read["stream"].as_u64().unwrap()).unwrap();
        assert!(within(Duration::from_secs(10), || !got(
            of,
            FrameKind::Close
        )
        .is_empty()));
    };
    file(3);
    assert_eq!(
        got(stream, FrameKind::Close).len(),
        1,
        "the stream went on after the right was lost"
    );
    credit(stream, 1 << 20);
    file(4);
    assert_eq!(
        bytes(),
        INITIAL_CREDIT,
        "bytes went out after the right was lost"
    );
}

/// The answers' paths of the container (step 10): beneath the workspace's project folder they
/// become the server's project paths; any other path of the container refuses the answer.
#[test]
fn container_paths_in_answers_become_project_paths_or_are_refused() {
    let dir = scratch("paths");
    let inner = bare(&dir);
    let plan: Handler = Arc::new(|call: &Call| {
        let (root, cwd) = match call.params["name"].as_str() {
            Some("ok") => ("/workspace/", "/workspace/src"),
            Some("up") => ("/workspace", "/workspace/../etc"),
            Some("other") => ("/etc", "src"),
            Some("near") => ("/workspace", "/workspacex/src"),
            _ => ("/workspace", "../src"),
        };
        Ok(json!({
            "root": root, "cwd": cwd, "program": "/workspace/src/main.py",
            "interpreter": "/usr/bin/python3", "args": ["/etc/passwd"],
        }))
    });
    inner.register("dap", "dap.plan", Right::Debug, plan);
    inner.register(
        "term",
        "term.list",
        Right::View,
        Arc::new(|_: &Call| Ok(json!({ "terms": [{ "term": "t", "cwd": "/tmp" }] }))),
    );
    let (_outer, _fake, s) = server_on(&dir, Right::ALL.to_vec(), true, inner, "/workspace".into());
    let p = dir.join("p");
    let got = call(&s, "dap.plan", json!({"name": "ok"})).unwrap();
    assert_eq!(got["root"], json!(p.display().to_string()));
    assert_eq!(got["cwd"], json!(p.join("src").display().to_string()));
    assert_eq!(
        got["program"],
        json!(p.join("src/main.py").display().to_string())
    );
    assert_eq!(
        got["interpreter"],
        json!("/usr/bin/python3"),
        "a program, not a path"
    );
    assert_eq!(got["args"], json!(["/etc/passwd"]), "text");
    for name in ["up", "other", "near", "rel"] {
        let e = call(&s, "dap.plan", json!({ "name": name })).expect_err(name);
        assert_eq!(e.code, ErrorCode::Internal, "{name}: {e:?}");
    }
    let e = call(&s, "term.list", json!({})).expect_err("a list item's path");
    assert!(e.message.contains("cwd"), "{e:?}");
}

/// The room's events from inside (behaviour 64): only about what another member opened, to a
/// member, and with the name the server knows; a made-up or own id reaches nobody.
#[test]
fn the_rooms_events_reach_members_with_the_servers_names() {
    let dir = scratch("room");
    let (outer, fake, mut a) = server(&dir, Right::ALL.to_vec(), true);
    outer.attach_room(room(false));
    let mut b = open(&outer, &dir);
    let size = json!({"cols": 80, "rows": 24});
    let ta = call(&a, "term.open", size).unwrap()["term"]
        .as_str()
        .unwrap()
        .to_owned();
    call(&b, "term.list", json!({})).unwrap();
    let e = call(&b, "term.attach", json!({ "term": ta })).expect_err("not shared yet");
    assert_eq!(e.code, ErrorCode::NotFound, "{e:?}");
    let (rxa, rxb) = (a.listen_host("room."), b.listen_host("room."));
    let taps: Vec<mpsc::Sender<Inbound>> = fake
        .taps
        .lock()
        .unwrap()
        .iter()
        .map(|t| t.1.clone())
        .collect();
    let say = |to: usize, params: Value| {
        let method = "room.term".into();
        taps[to]
            .send(Inbound::Notification { method, params })
            .unwrap();
    };
    say(1, json!({ "term": "made-up", "by": "x" }));
    say(0, json!({ "term": ta, "by": "x" }));
    say(
        1,
        json!({ "term": ta, "by": "someone else", "client": "x", "mode": "read" }),
    );
    let got = events(&mut b, &rxb, Duration::from_secs(2));
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["by"], json!(format!("person of {}", a.info.session)));
    assert_eq!(got[0]["client"], json!(a.info.session));
    assert!(events(&mut a, &rxa, Duration::from_millis(300)).is_empty());
    // Inside, the fake workspace has no room, so the attach fails there, past the server's check.
    let e = call(&b, "term.attach", json!({ "term": ta })).expect_err("no room inside");
    assert!(!e.message.contains("this session has no"), "{e:?}");
}

/// Behaviour 60 (v3.2): a seat gained later never reaches a running inner session; it keeps its
/// hello and its programs, and nothing opens a second one.
#[test]
fn a_gained_seat_keeps_the_inner_session_and_its_hello() {
    let dir = scratch("gained");
    let (outer, fake, s) = server(&dir, Right::ALL.to_vec(), true);
    let link = room(false);
    link.seated.store(false, Ordering::SeqCst);
    outer.attach_room(Arc::clone(&link) as Arc<dyn RoomLink>);
    call(&s, "term.list", json!({})).unwrap();
    link.seated.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(500));
    call(&s, "term.list", json!({})).unwrap();
    assert_eq!(fake.attaches.load(Ordering::SeqCst), 1);
    assert!(fake.taps.lock().unwrap()[0].0.alive());
    let hellos = fake.hellos.lock().unwrap();
    assert!(!hellos[0].seat, "the hello said no seat");
}

/// Behaviour 60 (v3.2): while one person's inner session is being opened (a hello round trip that a
/// container can stall), another person's request answers.
#[test]
fn opening_one_inner_session_does_not_hold_another() {
    let dir = scratch("opening");
    let (outer, fake, s) = server(&dir, Right::ALL.to_vec(), true);
    let other = open(&outer, &dir);
    let (release, stalled) = mpsc::channel();
    *fake.stall.lock().unwrap() = Some(stalled);
    let first = std::thread::spawn(move || call(&s, "term.list", json!({})));
    assert!(within(Duration::from_secs(5), || fake
        .attaches
        .load(Ordering::SeqCst)
        == 1));
    // The stalled hello ends only after this answer: were one held by the other, none would come.
    let answered = call(&other, "term.list", json!({}));
    release.send(()).unwrap();
    first
        .join()
        .unwrap()
        .expect("the stalled one answers after its hello");
    answered.expect("another person's request waited for the stalled opening");
}

/// AK-26 (behaviour 62, v3.8): a terminal shared for reading cannot be typed into, whatever the
/// container does: this one takes every byte of every stream. What a member types arrives only while
/// the one who opened the terminal shares it for writing, by what the server saw that person ask.
#[test]
fn a_terminal_takes_a_members_typing_only_while_its_owner_shares_it_for_writing() {
    let dir = scratch("typing");
    let inner = bare(&dir);
    let (tx, typed) = mpsc::channel::<Vec<u8>>();
    let tx = Mutex::new(tx);
    let stream: Handler = Arc::new(move |call| {
        let out = call.session.open_stream().unwrap();
        let tx = tx.lock().unwrap().clone();
        call.session.on_input(
            out.id(),
            Arc::new(move |i| {
                if let StreamIn::Data(bytes) = i {
                    let _ = tx.send(bytes);
                }
            }),
        );
        Ok(json!({"term": "t1", "session": "d1", "stream": out.id(), "mode": "write"}))
    });
    for (family, method) in [
        ("term", "term.open"),
        ("term", "term.attach"),
        ("dap", "dap.start"),
        ("dap", "dap.watch"),
    ] {
        inner.register(family, method, Right::View, Arc::clone(&stream));
    }
    let share: Handler = Arc::new(|call| match call.params["mode"].as_str() {
        Some("fail") => Err(RpcError::new(ErrorCode::Internal, "no")),
        mode => Ok(json!({"term": "t1", "mode": mode})),
    });
    inner.register("term", "term.share", Right::View, share);
    let root = dir.join("p").display().to_string();
    let (outer, fake, mut a) = server_on(&dir, Right::ALL.to_vec(), true, inner, root);
    outer.attach_room(room(false));
    let mut b = open(&outer, &dir);
    let own = call(&a, "term.open", json!({})).unwrap()["stream"].clone();
    call(&a, "dap.start", json!({})).unwrap();

    // The room's events make the ids known to the other member; the container claims a mode.
    let events_of_room = b.listen_host("room.");
    // Opens the member's inner session.
    let _ = call(&b, "term.list", json!({}));
    let say = |method: &str, params: Value| {
        let method = method.to_owned();
        let taps = fake.taps.lock().unwrap();
        let event = Inbound::Notification { method, params };
        taps[1].1.send(event).unwrap();
    };
    say("room.term", json!({"term": "t1", "mode": "write"}));
    say("room.debug", json!({"session": "d1", "mode": "control"}));
    let got = events(&mut b, &events_of_room, Duration::from_secs(2));
    assert!(!got.is_empty());
    let attached = call(&b, "term.attach", json!({"term": "t1"})).unwrap();
    let watched = call(&b, "dap.watch", json!({"session": "d1"})).unwrap();

    // Whether what `who` types into `stream` arrives inside.
    let arrives = |who: &ClientSession, stream: &Value, what: &str| {
        let n = u32::try_from(stream.as_u64().unwrap()).unwrap();
        let conn = who.connection().unwrap();
        conn.open_sending(n);
        conn.send_data(n, what.as_bytes(), Duration::from_secs(10))
            .unwrap();
        match typed.recv_timeout(Duration::from_millis(700)) {
            Ok(bytes) => {
                assert_eq!(bytes, what.as_bytes());
                true
            }
            Err(_) => false,
        }
    };
    let share = |who: &ClientSession, mode: &str| {
        call(who, "term.share", json!({"term": "t1", "mode": mode}))
    };
    let shared = &attached["stream"];
    assert!(arrives(&a, &own, "own"), "the owner types");
    assert!(!arrives(&b, shared, "claimed"), "nobody shared it");
    share(&a, "read").unwrap();
    assert!(!arrives(&b, shared, "read"), "shared for reading");
    // The member cannot share it, nor by that let their own typing in.
    let e = share(&b, "write").expect_err("not theirs");
    assert_eq!(e.code, ErrorCode::NotGranted, "{e:?}");
    assert!(!arrives(&b, shared, "self"), "shared by themselves");
    share(&a, "write").unwrap();
    assert!(arrives(&b, shared, "write"), "shared for writing");
    assert!(
        !arrives(&b, &watched["stream"], "watch"),
        "only for watching"
    );
    // One that does not go through still narrows; nothing widens it again but the owner.
    share(&a, "fail").expect_err("refused inside");
    assert!(!arrives(&b, shared, "failed"), "a failed change");
    share(&a, "write").unwrap();
    assert!(arrives(&b, shared, "again"));
    share(&a, "off").unwrap();
    assert!(!arrives(&b, shared, "off"), "not shared any more");
    assert!(arrives(&a, &own, "still own"));
    // When the owner is gone, so is the share.
    share(&a, "write").unwrap();
    a.bye().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert!(!arrives(&b, shared, "gone"), "the owner left");
}
