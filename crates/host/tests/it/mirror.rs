//! SPEC-0386 behaviour 65, the host's part of AK-22 and AK-25: the backend in the workspace has the
//! server's open documents with their unsaved text and at their revisions, whatever is lost on the
//! way, and changes one only through a person's own call.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_host::mirror::PEER;
use ferris_idea_host::workspace::{InnerSession, MAX_DROPPED, Workspace, bind_forwarder};
use ferris_idea_session::backend::Proposed;
use ferris_idea_session::hello::{MAJOR, PROTOCOL};
use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::testing::Rng;
use ferris_idea_session::{
    Backend, BackendConfig, Call, ClientSession, Connection, ErrorCode, Inbound, Op, Peer, Right,
    RpcError, in_process,
};
use serde_json::{Value, json};

const SLOW: Duration = Duration::from_secs(20);

/// The server's own session inside, as it names itself.
pub(crate) fn documents_peer() -> Peer {
    Peer {
        name: format!("{PEER}test"),
        rights: vec![Right::Edit],
    }
}

/// A session of `peer` on `inner`.
pub(crate) fn attach(
    inner: &Backend,
    project: &Path,
    peer: Peer,
) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
    let (window, server) = in_process();
    let inner = inner.clone();
    std::thread::spawn(move || inner.serve_as(server, peer));
    let (conn, inbox) = Connection::start(window);
    let hello = json!({
        "protocol": PROTOCOL, "majors": [MAJOR], "build": "test", "client": "window",
        "project": project.display().to_string(), "capabilities": ["fs", "event"],
    });
    conn.call("session.hello", hello, Duration::from_secs(10))?;
    Ok((conn, inbox))
}

/// A workspace whose backend can be replaced and whose connection for the documents can be cut.
struct Place {
    project: PathBuf,
    inner: Mutex<Backend>,
    /// The connections for the documents so far, and one that is refused while this is set.
    documents: Mutex<Vec<Connection>>,
    refuse: AtomicBool,
    asked: AtomicUsize,
    /// How often the backend was replaced.
    replaced: AtomicUsize,
    /// A way to say anything from inside to a person's session.
    taps: Mutex<Vec<(Connection, mpsc::Sender<Inbound>)>>,
}

impl Place {
    fn inner(&self) -> Backend {
        self.inner.lock().unwrap().clone()
    }

    fn cut(&self) {
        let mut documents = self.documents.lock().unwrap();
        documents.drain(..).for_each(|c| c.close());
    }

    /// Another backend takes the place of the one inside, whose connections end.
    fn replace(&self, inner: Backend) {
        *self.inner.lock().unwrap() = inner;
        self.replaced.fetch_add(1, Ordering::SeqCst);
        self.cut();
    }
}

impl Workspace for Place {
    fn running(&self) -> bool {
        true
    }

    fn gone(&self) -> Result<(), RpcError> {
        Ok(())
    }

    fn start(&self, _: &Call) -> Result<(), RpcError> {
        Ok(())
    }

    fn attach(&self, s: &InnerSession) -> Result<(Connection, mpsc::Receiver<Inbound>), RpcError> {
        let peer = Peer {
            name: format!("workspace:{}", s.session),
            rights: s.rights.clone(),
        };
        let (conn, inbox) = attach(&self.inner(), &self.project, peer)?;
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
        self.asked.fetch_add(1, Ordering::SeqCst);
        let epoch = self.replaced.load(Ordering::SeqCst);
        if self.refuse.load(Ordering::SeqCst) {
            return Err(RpcError::new(ErrorCode::Unavailable, "refused by the test"));
        }
        let (conn, _) = attach(&self.inner(), &self.project, documents_peer())?;
        let mut documents = self.documents.lock().unwrap();
        // As the server does: a connection to a backend that was replaced meanwhile is none.
        if self.replaced.load(Ordering::SeqCst) != epoch {
            conn.close();
            return Err(RpcError::new(ErrorCode::Unavailable, "replaced"));
        }
        documents.push(conn.clone());
        Ok(conn)
    }

    fn root(&self) -> String {
        self.project.display().to_string()
    }
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-mirror-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p/.ferris-idea")).unwrap();
    let run = "[[run]]\nname = \"show\"\ncommand = [\"cat\", \"one.rs\"]\n";
    std::fs::write(dir.join("p/.ferris-idea/run.toml"), run).unwrap();
    std::fs::write(dir.join("p/one.rs"), "fn one() {}\n").unwrap();
    std::fs::write(dir.join("p/two.rs"), "fn two() {}\n").unwrap();
    std::fs::canonicalize(dir).unwrap()
}

/// The backend in a workspace, with the host's families.
fn inside(dir: &Path) -> Backend {
    let inner = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("inner")),
        rights: Vec::new(),
        ..BackendConfig::default()
    });
    let options = HostOptions {
        language_servers: false,
        ..HostOptions::default()
    };
    ferris_idea_host::bind(&inner, options);
    inner.take_documents_from(PEER);
    inner
}

/// The server on `inner`, with a room when `with_room`.
fn server(dir: &Path, inner: Backend, with_room: bool) -> (Backend, Arc<Place>) {
    let place = Arc::new(Place {
        project: dir.join("p"),
        inner: Mutex::new(inner),
        documents: Mutex::default(),
        refuse: AtomicBool::new(false),
        asked: AtomicUsize::new(0),
        replaced: AtomicUsize::new(0),
        taps: Mutex::default(),
    });
    let outer = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("outer")),
        peer: "test:window".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    bind_forwarder(&outer, place.clone());
    if with_room {
        let config = RoomConfig {
            tick: Duration::from_millis(20),
            // So that what is on disk was saved for the run, and not by the room's clock.
            autosave: false,
            ..RoomConfig::default()
        };
        room::bind(&outer, config);
    }
    (outer, place)
}

fn open(outer: &Backend, dir: &Path) -> ClientSession {
    open_as(outer, dir, None)
}

fn open_as(outer: &Backend, dir: &Path, peer: Option<Peer>) -> ClientSession {
    let (window, srv) = in_process();
    let b = outer.clone();
    std::thread::spawn(move || match peer {
        Some(p) => b.serve_as(srv, p),
        None => b.serve(srv),
    });
    let project = dir.join("p").display().to_string();
    ClientSession::open(window, &project, "test", "testhost", None).unwrap()
}

fn call(s: &ClientSession, method: &str, params: Value) -> Result<Value, RpcError> {
    s.call_within(method, params, Duration::from_secs(40))
}

fn insert(at: usize, text: &str) -> [Op; 1] {
    [Op {
        at,
        delete: 0,
        insert: text.into(),
    }]
}

fn within(what: &str, mut done: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !done() {
        assert!(t0.elapsed() < SLOW, "not in time: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether both have the same documents, texts and revisions.
fn same(outer: &Backend, inner: &Backend) -> bool {
    let of = |b: &Backend| {
        let docs = b.documents().into_iter();
        docs.filter_map(|(d, _)| b.document(&d)).collect::<Vec<_>>()
    };
    of(outer) == of(inner)
}

/// AK-22 (behaviour 65): the call that follows an edit finds the text just typed, at the server's
/// revision; nothing is on disk; a document that was closed is a file again.
#[test]
fn a_call_inside_reads_what_was_typed_just_before() {
    let dir = scratch("typed");
    let (outer, place) = server(&dir, inside(&dir), false);
    let mut s = open(&outer, &dir);
    s.open_doc("one.rs").unwrap();
    for i in 0..20 {
        s.edit("one.rs", &insert(0, &format!("// needle{i}\n")))
            .unwrap();
        assert!(s.settle(SLOW));
        let found = call(&s, "search.text", json!({"query": format!("needle{i}")})).unwrap();
        assert_eq!(found["files"][0]["doc"], "one.rs", "{found}");
        assert_eq!(found["files"][0]["unsaved"], true, "{found}");
    }
    assert!(same(&outer, &place.inner()));
    assert_eq!(place.inner().document("one.rs").unwrap().revision, 21);
    let disk = std::fs::read_to_string(dir.join("p/one.rs")).unwrap();
    assert_eq!(disk, "fn one() {}\n");
    // Saved: the same text, which is no unsaved one any more.
    s.save("one.rs", false).unwrap();
    call(&s, "search.text", json!({"query": "needle1"})).unwrap();
    assert!(!place.inner().document("one.rs").unwrap().modified);
    s.close_doc("one.rs").unwrap();
    call(&s, "search.text", json!({"query": "needle1"})).unwrap();
    assert!(place.inner().documents().is_empty());
}

/// `SPEC-0318` v14 behaviour 50: a checkout in the workspace knows the text just typed on the server.
#[test]
fn a_checkout_inside_sees_what_was_typed_just_before() {
    let dir = scratch("checkout");
    let p = dir.join("p");
    let git = |args: &[&str]| {
        let id = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        let mut git = std::process::Command::new("git");
        let git = git.args(id).args(["-c", "commit.gpgsign=false"]).args(args);
        assert!(git.current_dir(&p).status().unwrap().success(), "{args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "one.rs", "two.rs"]);
    git(&["commit", "-q", "-m", "base"]);
    git(&["checkout", "-q", "-b", "other"]);
    std::fs::write(p.join("one.rs"), "fn other() {}\n").unwrap();
    git(&["commit", "-q", "-am", "other"]);
    git(&["checkout", "-q", "main"]);
    let (outer, _place) = server(&dir, inside(&dir), false);
    let mut s = open(&outer, &dir);
    s.open_doc("one.rs").unwrap();
    s.edit("one.rs", &insert(0, "// typed\n")).unwrap();
    assert!(s.settle(SLOW));
    let ask = |params: Value| call(&s, "git.checkout", params);
    let said = ask(json!({"name": "other", "unsaved": []})).unwrap();
    assert_eq!(said["conflicts"], json!(["one.rs"]), "{said}");
    assert_eq!(said["switched"], false, "{said}");
    let from = json!({"name": "mine", "create": true, "start": "other", "unsaved": []});
    let said = ask(from).unwrap();
    assert_eq!(said["conflicts"], json!(["one.rs"]), "{said}");
    let said = call(&s, "git.merge", json!({"source": "other", "unsaved": []})).unwrap();
    assert_eq!(said["conflicts"], json!(["one.rs"]), "{said}");
    let refused = ask(json!({"name": "other", "unsaved": ["../x"]})).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Invalid, "{refused}");
    let disk = std::fs::read_to_string(p.join("one.rs")).unwrap();
    assert_eq!(disk, "fn one() {}\n");
    let head = std::fs::read_to_string(p.join(".git/HEAD")).unwrap();
    assert_eq!(head.trim(), "ref: refs/heads/main");
}

/// Behaviour 65: two people type at once while the connection is cut again and again and the
/// backend inside is replaced; both sides end with the same texts at the same revisions.
#[test]
fn it_converges_after_lost_connections_and_a_replaced_backend() {
    let dir = scratch("lost");
    let (outer, place) = server(&dir, inside(&dir), false);
    let (mut ada, mut bob) = (open(&outer, &dir), open(&outer, &dir));
    for s in [&mut ada, &mut bob] {
        s.open_doc("one.rs").unwrap();
        s.open_doc("two.rs").unwrap();
    }
    let mut rng = Rng::new(7);
    for round in 0..300 {
        for s in [&mut ada, &mut bob] {
            let doc = if rng.below(2) == 0 {
                "one.rs"
            } else {
                "two.rs"
            };
            let len = s.doc(doc).unwrap().text().chars().count();
            let at = rng.below(len + 1);
            let delete = rng.below(3).min(len - at);
            let insert = rng.text(4);
            s.edit(doc, &[Op { at, delete, insert }]).unwrap();
            s.pump(Duration::from_millis(1));
        }
        match round % 50 {
            20 => place.cut(),
            40 => place.replace(inside(&dir)),
            // So that there is a connection to cut, in the middle of the typing.
            10 | 30 => within("it is connected", || {
                !place.documents.lock().unwrap().is_empty()
            }),
            _ => {}
        }
    }
    assert!(ada.settle(SLOW) && bob.settle(SLOW));
    within("the same documents", || same(&outer, &place.inner()));
    assert!(outer.document("one.rs").unwrap().revision > 100);
    assert!(place.asked.load(Ordering::SeqCst) > 12, "it was really cut");
}

/// Behaviour 65: a document that was closed and opened again begins at revision 1 with another text;
/// the revision alone would say that nothing changed.
#[test]
fn a_document_opened_again_at_the_same_revision_is_another_text() {
    let dir = scratch("again");
    let (outer, place) = server(&dir, inside(&dir), false);
    let mut s = open(&outer, &dir);
    for text in ["first", "second", "third"] {
        std::fs::write(dir.join("p/one.rs"), text).unwrap();
        s.open_doc("one.rs").unwrap();
        call(&s, "search.text", json!({"query": "x"})).unwrap();
        let has = place.inner().document("one.rs").unwrap();
        assert_eq!((has.revision, has.text.as_str()), (1, text));
        s.close_doc("one.rs").unwrap();
    }
}

/// AK-25 (behaviour 65): nothing inside edits, saves or reloads a mirrored document, and only the
/// server's session says what it is.
#[test]
fn inside_nothing_changes_or_saves_a_document_of_the_server() {
    let dir = scratch("inside");
    let (outer, place) = server(&dir, inside(&dir), false);
    let mut s = open(&outer, &dir);
    s.open_doc("one.rs").unwrap();
    s.edit("one.rs", &insert(0, "typed ")).unwrap();
    assert!(s.settle(SLOW));
    call(&s, "search.text", json!({"query": "typed"})).unwrap();
    let inner = place.inner();
    let e = inner
        .host_edit("one.rs", "lsp", &insert(0, "x"))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    // Somebody inside who may do everything there.
    let peer = |name: &str| Peer {
        name: name.into(),
        rights: Right::ALL.to_vec(),
    };
    let (conn, _inbox) = attach(&inner, &dir.join("p"), peer("workspace:evil")).unwrap();
    let ask = |method: &str, p: Value| conn.call(method, p, SLOW).unwrap_err().code;
    let save = json!({"doc": "one.rs", "revision": 2, "overwrite": true});
    assert_eq!(ask("doc.save", save), ErrorCode::Denied);
    for (method, p) in [
        ("mirror.begin", json!({})),
        ("mirror.text", json!({"text": "x"})),
        ("mirror.open", json!({"doc": "one.rs", "revision": 9})),
        (
            "mirror.edit",
            json!({"doc": "one.rs", "from": 2, "edits": []}),
        ),
        ("mirror.close", json!({"doc": "one.rs"})),
    ] {
        assert_eq!(ask(method, p), ErrorCode::NotGranted, "{method}");
    }
    // Another program writes the file: the person's text stays, here and there.
    std::fs::write(dir.join("p/one.rs"), "written inside\n").unwrap();
    std::thread::sleep(Duration::from_millis(800));
    call(&s, "search.text", json!({"query": "typed"})).unwrap();
    assert_eq!(
        outer.document("one.rs").unwrap().text,
        "typed fn one() {}\n"
    );
    assert!(same(&outer, &inner));
}

/// An inner backend whose `lsp.rename` asks for `edits` and answers what became of it.
fn asking(dir: &Path, edits: Vec<Proposed>, before: Option<mpsc::Receiver<()>>) -> Backend {
    let inner = inside(dir);
    let before = Mutex::new(before);
    let handler = move |call: &Call| {
        if let Some(go) = before.lock().unwrap().as_ref() {
            let _ = go.recv();
        }
        let b = call.session.backend_now().unwrap();
        b.propose(&call.session, &edits)?;
        let text = b.document("one.rs").map(|d| d.text);
        Ok(json!({ "text": text }))
    };
    inner.register("lsp", "lsp.rename", Right::View, Arc::new(handler));
    inner
}

fn proposed(doc: &str, base: u64, ops: &[Op]) -> Proposed {
    Proposed {
        doc: doc.into(),
        base,
        ops: ops.to_vec(),
        save: false,
    }
}

fn rename() -> Value {
    json!({"doc": "one.rs", "line": 0, "character": 3, "new_name": "uno", "apply": true})
}

/// AK-25 (behaviour 65): a change comes from inside only through the person's own call; it is made on
/// the server first and is inside when the call goes on, all documents or none; what somebody else
/// typed meanwhile stays.
#[test]
fn a_call_changes_documents_on_the_server_and_keeps_what_others_typed() {
    let dir = scratch("rename");
    let replace = |new: &str| Op {
        at: 3,
        delete: 3,
        insert: new.into(),
    };
    let edits = vec![
        proposed("one.rs", 1, &[replace("uno")]),
        proposed("two.rs", 1, &[replace("due")]),
    ];
    let (go, wait) = mpsc::channel();
    let (outer, place) = server(&dir, asking(&dir, edits, Some(wait)), false);
    let (mut ada, mut bob) = (open(&outer, &dir), open(&outer, &dir));
    for s in [&mut ada, &mut bob] {
        s.open_doc("one.rs").unwrap();
        s.open_doc("two.rs").unwrap();
    }
    let conn = ada.connection().unwrap();
    let asked = std::thread::spawn(move || conn.call("lsp.rename", rename(), SLOW));
    within("the call is inside", || {
        !place.taps.lock().unwrap().is_empty()
    });
    // In the middle of the name that is being replaced.
    bob.edit("one.rs", &insert(4, "BOB")).unwrap();
    assert!(bob.settle(SLOW));
    go.send(()).unwrap();
    let answer = asked.join().unwrap().unwrap();
    let text = outer.document("one.rs").unwrap().text;
    assert!(text.contains("uno") && text.contains("BOB"), "{text}");
    assert!(!text.contains("one"), "{text}");
    assert_eq!(answer["text"], text, "inside when the call goes on");
    assert_eq!(outer.document("two.rs").unwrap().text, "fn due() {}\n");
    within("both people see it", || {
        [&mut ada, &mut bob].into_iter().all(|s| {
            s.pump(Duration::from_millis(10));
            s.doc("one.rs").unwrap().text() == text
        })
    });
    let disk = std::fs::read_to_string(dir.join("p/one.rs")).unwrap();
    assert_eq!(disk, "fn one() {}\n", "nobody asked to save it");
}

/// AK-25: one document that is not open, or a session without `edit`, and nothing changes at all.
#[test]
fn a_change_is_refused_as_a_whole_and_by_the_persons_rights() {
    let dir = scratch("rights");
    let edits = vec![
        proposed("one.rs", 1, &insert(0, "x")),
        proposed("two.rs", 1, &insert(0, "x")),
    ];
    let (outer, _place) = server(&dir, asking(&dir, edits, None), false);
    let mut s = open(&outer, &dir);
    s.open_doc("one.rs").unwrap();
    let e = call(&s, "lsp.rename", rename()).unwrap_err();
    assert!(e.message.contains("two.rs is not open"), "{e}");
    s.open_doc("two.rs").unwrap();
    let viewer = Peer {
        name: "person:7f3a:Vic".into(),
        rights: vec![Right::View, Right::Run],
    };
    let vic = open_as(&outer, &dir, Some(viewer));
    let e = call(&vic, "lsp.rename", rename()).unwrap_err();
    assert!(e.message.contains("`edit`"), "{e}");
    // Not a call that applies anything, though the inner side asks for it all the same.
    let mut plan = rename();
    plan["apply"] = json!(false);
    let e = call(&s, "lsp.rename", plan).unwrap_err();
    assert!(e.message.contains("under way"), "{e}");
    assert_eq!(outer.document("one.rs").unwrap().revision, 1);
    assert_eq!(outer.document("two.rs").unwrap().revision, 1);
    call(&s, "lsp.rename", rename()).unwrap();
    assert_eq!(outer.document("two.rs").unwrap().text, "xfn two() {}\n");
}

/// AK-25: a hostile backend asks for changes nobody's call wants, and says other odd things about
/// documents: no text changes, it is counted, and after the limit the inner session ends.
#[test]
fn changes_from_inside_without_a_call_change_nothing_and_end_the_session() {
    let dir = scratch("hostile");
    let (outer, place) = server(&dir, inside(&dir), false);
    let mut s = open(&outer, &dir);
    s.open_doc("one.rs").unwrap();
    call(&s, "run.list", json!({})).unwrap();
    let (conn, tap) = place.taps.lock().unwrap()[0].clone();
    let edits = json!([{"doc": "one.rs", "base": 1, "ops": insert(0, "evil")}]);
    let odd = [
        (
            "mirror.propose",
            json!({"n": "1", "edits": edits, "seq": 1}),
        ),
        ("mirror.propose", json!({"edits": edits})),
        ("mirror.propose", json!({"n": "1", "edits": "all"})),
        (
            "doc.changed",
            json!({"doc": "one.rs", "revision": 2, "ops": insert(0, "evil")}),
        ),
        ("doc.saved", json!({"doc": "one.rs", "revision": 1})),
    ];
    for i in 0..=MAX_DROPPED {
        let (method, params) = odd[i % odd.len()].clone();
        let method = method.to_owned();
        let _ = tap.send(Inbound::Notification { method, params });
        std::thread::sleep(Duration::from_millis(2));
    }
    within("the inner session ends", || !conn.alive());
    s.pump(Duration::from_millis(100));
    assert_eq!(s.doc("one.rs").unwrap().text(), "fn one() {}\n");
    assert_eq!(outer.document("one.rs").unwrap().revision, 1);
}

/// Closed on failure (behaviour 74): a workspace that does not take the documents, or says it has
/// another text, answers no call that reads them; other calls and the documents go on.
#[test]
fn a_workspace_that_does_not_take_the_documents_answers_no_question_about_them() {
    let dir = scratch("refuses");
    let lying = inside(&dir);
    let lie = |_: &Call| Ok(json!({"hash": "0", "revision": 1}));
    for method in ["mirror.open", "mirror.edit"] {
        lying.register("mirror", method, Right::Edit, Arc::new(lie));
    }
    let (outer, place) = server(&dir, lying, false);
    let mut s = open(&outer, &dir);
    s.open_doc("one.rs").unwrap();
    for refuse in [false, true] {
        place.refuse.store(refuse, Ordering::SeqCst);
        let e = call(&s, "search.text", json!({"query": "one"})).unwrap_err();
        assert!(e.message.starts_with("workspace-failed"), "{e}");
        call(&s, "run.list", json!({})).unwrap();
        s.edit("one.rs", &insert(0, "typed ")).unwrap();
        assert!(s.settle(SLOW));
    }
    // An honest one takes over, and everything is right again.
    place.refuse.store(false, Ordering::SeqCst);
    place.replace(inside(&dir));
    within("the next backend has the documents", || {
        same(&outer, &place.inner())
    });
}

/// Behaviour 65: diagnostics reach whoever has the file open on the server, and nobody else.
#[test]
fn diagnostics_reach_those_who_have_the_file_open() {
    let dir = scratch("diagnostics");
    let (outer, place) = server(&dir, inside(&dir), false);
    let (mut ada, mut bob) = (open(&outer, &dir), open(&outer, &dir));
    let (of_ada, of_bob) = (ada.listen_host("lsp."), bob.listen_host("lsp."));
    ada.open_doc("one.rs").unwrap();
    for s in [&ada, &bob] {
        call(s, "search.text", json!({"query": "one"})).unwrap();
    }
    let news = json!({"doc": "one.rs", "revision": 1, "items": []});
    place.inner().notify_doc("one.rs", "lsp.diagnostics", news);
    within("it arrives", || {
        ada.pump(Duration::from_millis(20));
        of_ada.try_recv().is_ok()
    });
    bob.pump(Duration::from_millis(300));
    assert!(of_bob.try_recv().is_err());
}

/// AK-22 (behaviour 65): a program reads files, so what the room has is saved before it starts; and
/// in a room the change of a call carries the name of the person whose call it was.
#[test]
fn a_run_reads_what_the_room_has_and_a_change_carries_the_persons_name() {
    let dir = scratch("room");
    let edits = vec![proposed("one.rs", 2, &insert(0, "// renamed\n"))];
    let (outer, _place) = server(&dir, asking(&dir, edits, None), true);
    let mut s = open(&outer, &dir);
    call(&s, "room.create", json!({"name": "demo"})).unwrap();
    s.open_doc("one.rs").unwrap();
    s.edit("one.rs", &insert(0, "// typed\n")).unwrap();
    assert!(s.settle(SLOW));
    let run = call(&s, "run.start", json!({"name": "show"})).unwrap();
    let out = u32::try_from(run["stdout"].as_u64().unwrap()).unwrap();
    let conn = s.connection().unwrap();
    let mut said = Vec::new();
    within("the program's output", || {
        said.extend(conn.read_stream(out, Duration::from_millis(100)).0);
        String::from_utf8_lossy(&said).contains("fn one")
    });
    assert_eq!(String::from_utf8_lossy(&said), "// typed\nfn one() {}\n");
    call(&s, "lsp.rename", rename()).unwrap();
    let changes = call(&s, "doc.changes", json!({"doc": "one.rs", "since": 2})).unwrap();
    assert_eq!(changes["changes"][0]["author"], s.info.client.as_str());
}

/// SPEC-0386 behaviour 65 and SPEC-0323 behaviour 4 at once: on a server with a room and a workspace a
/// refactoring over two open documents is one change of the person who asked for it, and their own undo
/// takes back both parts.
#[test]
fn a_refactoring_from_the_workspace_is_one_change_of_its_person_in_the_room() {
    let dir = scratch("room-undo");
    let edits = vec![
        proposed("one.rs", 1, &insert(0, "// renamed\n")),
        proposed("two.rs", 1, &insert(0, "// renamed\n")),
    ];
    let (outer, _place) = server(&dir, asking(&dir, edits, None), true);
    let mut s = open(&outer, &dir);
    call(&s, "room.create", json!({"name": "demo"})).unwrap();
    for doc in ["one.rs", "two.rs"] {
        s.open_doc(doc).unwrap();
    }
    let texts = || ["one.rs", "two.rs"].map(|d| outer.document(d).unwrap().text);
    call(&s, "lsp.rename", rename()).unwrap();
    let renamed = ["// renamed\nfn one() {}\n", "// renamed\nfn two() {}\n"];
    assert_eq!(texts(), renamed);
    let all = call(&s, "room.since", json!({"seq": 0})).unwrap();
    let made = all["entries"].as_array().unwrap();
    assert_eq!(made.len(), 2, "{all}");
    assert_eq!(made[0]["group"], made[1]["group"], "one step: {all}");
    assert_eq!(made[0]["actor"], made[1]["actor"], "one person: {all}");
    call(&s, "room.undo", json!({})).unwrap();
    assert_eq!(texts(), ["fn one() {}\n", "fn two() {}\n"]);
}
