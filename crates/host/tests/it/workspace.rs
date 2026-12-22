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
use ferris_idea_session::hello::{MAJOR, PROTOCOL};
use ferris_idea_session::{
    Backend, BackendConfig, Call, ClientSession, Connection, ErrorCode, Handler, Inbound, Right,
    RpcError, StreamIn, in_process,
};
use serde_json::{Value, json};

/// A workspace whose inner backend is the host's own families in process.
struct Fake {
    project: PathBuf,
    running: AtomicBool,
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

    fn start(&self, _call: &Call) -> Result<(), RpcError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        self.running.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn attach(&self, s: &InnerSession) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
        self.attaches.fetch_add(1, Ordering::SeqCst);
        self.hellos.lock().unwrap().push(s.clone());
        let stall = self.stall.lock().unwrap().take();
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
    std::fs::canonicalize(dir).unwrap()
}

/// An inner backend without families: a test binds what the workspace answers.
fn bare(dir: &Path) -> Backend {
    Backend::new(BackendConfig {
        state_dir: Some(dir.join("inner")),
        peer: "test:server".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    })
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
    for _ in 0..=MAX_DROPPED {
        say("term.exited", json!({ "term": tb }));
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
    let started = Instant::now();
    let opened = call(&s, "term.open", json!({"cols": 80, "rows": 24})).unwrap();
    let stream = u32::try_from(opened["stream"].as_u64().expect("a stream")).unwrap();
    let conn = s.connection().expect("connected");
    let (bytes, done) = conn.read_stream(stream, Duration::from_secs(5));
    assert!(!bytes.is_empty() && done.is_none(), "{done:?}");
    call(&s, "term.list", json!({})).expect("the window is not held");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    conn.close_stream(stream, "closed");
    assert!(
        within(Duration::from_secs(2), || closed.load(Ordering::SeqCst)),
        "the container's stream outlived the window's"
    );
    s.bye().expect("the session ends at once");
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
    assert!(
        within(Duration::from_secs(1), || !taps[0].alive()),
        "the inner session kept a right the person lost"
    );
    let end = Instant::now() + Duration::from_secs(1);
    let mut done = None;
    while done.is_none() && Instant::now() < end {
        done = conn.read_stream(stream, Duration::from_millis(100)).1;
    }
    assert!(done.is_some(), "the terminal's stream kept going");
    assert!(taps[1].alive(), "another person's inner session goes on");
    call(&s, "term.list", json!({})).expect("reading is left");
    let hellos = fake.hellos.lock().unwrap();
    assert_eq!(hellos.len(), 3);
    assert_eq!(hellos[2].rights, vec![Right::View]);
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
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(call(&other, "term.list", json!({}))));
    let answered = rx.recv_timeout(Duration::from_secs(2));
    release.send(()).unwrap();
    first
        .join()
        .unwrap()
        .expect("the stalled one answers after its hello");
    answered
        .expect("another person's request waited for the stalled opening")
        .unwrap();
}
