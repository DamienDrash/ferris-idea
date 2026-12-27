//! SPEC-0323 v29 AK-83: the room of a project shared from its own window. Only the window begins it,
//! lets people in and ends it, and nothing of it reaches the disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_session::room::access::Role;
use ferris_idea_session::room::window::{MAX_KEPT, WindowRoom};
use ferris_idea_session::room::{RoomConfig, rights_of_role};
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, ErrorCode, Op, Peer, Right, Transport, in_process,
};
use serde_json::{Value, json};

struct Window {
    dir: PathBuf,
    backend: Backend,
    room: WindowRoom,
}

/// A folder `project` with the backend of its window, whose own session is the peer `local:window`.
fn window(tag: &str) -> Window {
    let dir = std::env::temp_dir().join(format!("ferris-idea-wroom-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    std::fs::write(dir.join("project/a.txt"), "0123456789\n").unwrap();
    let backend = Backend::new(BackendConfig {
        folder: Some(dir.join("project")),
        state_dir: Some(dir.join("state")),
        peer: "local:window".into(),
        watch_interval: Duration::from_millis(30),
        ..BackendConfig::default()
    });
    let cfg = RoomConfig {
        tick: Duration::from_millis(20),
        ..RoomConfig::default()
    };
    let room = WindowRoom::bind(&backend, cfg);
    Window { dir, backend, room }
}

impl Window {
    fn client(&self, serve: impl FnOnce(Backend, Transport) + Send + 'static) -> ClientSession {
        let (window, server) = in_process();
        let b = self.backend.clone();
        std::thread::spawn(move || serve(b, server));
        let folder = self.dir.join("project").display().to_string();
        ClientSession::open(window, &folder, "t", "h", None).unwrap()
    }

    fn owner(&self) -> ClientSession {
        self.client(|b, t| b.serve(t))
    }

    fn device(&self, name: &str, rights: Vec<Right>) -> ClientSession {
        let peer = Peer {
            name: peer(name),
            rights,
        };
        self.client(move |b, t| b.serve_as(t, peer))
    }

    /// Lets `name` in with `role` as the window does, with the device's rights of the role.
    fn guest(&self, name: &str, role: Role) -> ClientSession {
        self.room.seat(&peer(name), role).unwrap();
        self.device(name, rights_of_role(role.name()))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join("project").join(name)
    }

    fn text(&self) -> String {
        self.backend.document("a.txt").unwrap().text
    }
}

fn peer(name: &str) -> String {
    format!("device:{name}-key:{name}")
}

fn insert(at: usize, text: &str) -> [Op; 1] {
    [Op {
        at,
        delete: 0,
        insert: text.into(),
    }]
}

fn wait(mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(10) {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    f()
}

fn refused(s: &ClientSession, method: &str, params: Value) -> ErrorCode {
    s.call(method, params).unwrap_err().code
}

fn files_below(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            found.extend(files_below(&e.path()));
        } else {
            found.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    found
}

#[test]
fn only_the_window_makes_a_room_and_nothing_of_it_is_on_the_disk() {
    let w = window("only");
    let own = w.owner();
    let phone = w.device("phone", Right::ALL.to_vec());
    let create = |s: &ClientSession| refused(s, "room.create", json!({"name": "x"}));
    assert_eq!(create(&own), ErrorCode::NotGranted);
    assert_eq!(create(&phone), ErrorCode::NotGranted);
    assert_eq!(refused(&own, "room.status", json!({})), ErrorCode::NotFound);

    w.room.begin("demo", "Ada").unwrap();
    let status = own.call("room.status", json!({})).unwrap();
    assert_eq!(status["at_rest"], "memory");
    assert_eq!(status["participants"][0]["name"], "Ada");
    assert_eq!(status["participants"][0]["role"], "admin");
    assert_eq!(create(&own), ErrorCode::NotGranted);
    // Every right of the device counts for nothing without a place in the room.
    let read = json!({"doc": "a.txt"});
    assert_eq!(refused(&phone, "doc.open", read), ErrorCode::NotGranted);
    assert!(w.room.begin("again", "Ada").is_err());
    assert!(w.room.seat(&peer("eve"), Role::Admin).is_err());
    assert!(w.room.seat("local:window", Role::Viewer).is_err());

    let eve = w.guest("eve", Role::Editor);
    let gone = json!({"path": "a.txt"});
    eve.call("fs.delete", gone).unwrap();
    assert!(!w.file("a.txt").exists());
    eve.call("room.undo", json!({})).unwrap();
    assert!(wait(|| w.file("a.txt").exists()), "undo has the contents");

    w.room.end().unwrap();
    assert_eq!(create(&own), ErrorCode::NotGranted);
    let kept = files_below(&w.dir.join("state"));
    assert!(kept.iter().all(|f| f.contains("audit")), "{kept:?}");
}

#[test]
fn two_people_and_a_change_on_disk_come_to_one_order() {
    let w = window("order");
    let mut own = w.owner();
    own.open_doc("a.txt").unwrap();
    // Typed before the sharing began.
    own.edit("a.txt", &insert(0, "before ")).unwrap();
    w.room.begin("demo", "Ada").unwrap();
    let mut bob = w.guest("bob", Role::Editor);
    bob.open_doc("a.txt").unwrap();
    own.edit("a.txt", &insert(0, "O")).unwrap();
    bob.edit("a.txt", &insert(0, "B")).unwrap();
    let mut both = |w: &Window, own: &mut ClientSession, want: &str| {
        wait(|| {
            for s in [&mut *own, &mut bob] {
                s.pump(Duration::from_millis(15));
                s.settle(Duration::from_secs(5));
            }
            let text = w.text();
            text.contains(want)
                && own.doc("a.txt").unwrap().text() == text
                && bob.doc("a.txt").unwrap().text() == text
        })
    };
    assert!(both(&w, &mut own, "B"), "{}", w.text());
    let saved = || std::fs::read_to_string(w.file("a.txt")).unwrap();
    assert!(wait(|| saved() == w.text()), "the room saves by itself");
    std::fs::write(w.file("a.txt"), format!("{}outside\n", saved())).unwrap();
    assert!(both(&w, &mut own, "outside"), "{}", w.text());
    let log = own.call("room.since", json!({"seq": 0})).unwrap();
    let log = log["entries"].as_array().unwrap();
    for who in ["Ada", "bob", "disk"] {
        assert!(log.iter().any(|e| e["author"] == who), "{who}: {log:?}");
    }
}

#[test]
fn past_the_limit_of_kept_contents_a_file_is_not_deleted() {
    let w = window("kept");
    let own = w.owner();
    own.call("room.status", json!({})).unwrap_err();
    w.room.begin("demo", "Ada").unwrap();
    let eve = w.guest("eve", Role::Editor);
    let big = std::fs::File::create(w.file("big.bin")).unwrap();
    big.set_len(MAX_KEPT as u64 + 1).unwrap();
    let e = eve
        .call("fs.delete", json!({"path": "big.bin"}))
        .unwrap_err();
    assert!(e.message.contains("64 MiB"), "{e:?}");
    assert!(w.file("big.bin").exists());
}

#[test]
fn the_end_leaves_the_window_its_documents_and_the_next_sharing_nothing() {
    let w = window("end");
    let mut own = w.owner();
    own.open_doc("a.txt").unwrap();
    w.room.begin("demo", "Ada").unwrap();
    let mut bob = w.guest("bob", Role::Editor);
    bob.open_doc("a.txt").unwrap();
    bob.edit("a.txt", &insert(0, "bob ")).unwrap();
    assert!(bob.settle(Duration::from_secs(5)));
    w.room.end().unwrap();
    assert!(w.backend.connected_peers("device:").is_empty());
    assert_eq!(
        std::fs::read_to_string(w.file("a.txt")).unwrap(),
        "bob 0123456789\n"
    );
    assert!(bob.call("doc.open", json!({"doc": "a.txt"})).is_err());

    // The window goes on alone: nothing is saved by itself any more.
    own.pump(Duration::from_millis(50));
    assert!(own.settle(Duration::from_secs(5)));
    own.edit("a.txt", &insert(0, "alone ")).unwrap();
    assert!(own.settle(Duration::from_secs(5)));
    assert_eq!(w.text(), "alone bob 0123456789\n");
    std::thread::sleep(Duration::from_millis(1300));
    assert!(w.backend.document("a.txt").unwrap().modified);
    assert_eq!(refused(&own, "room.status", json!({})), ErrorCode::NotFound);

    w.room.begin("demo", "Ada").unwrap();
    let log = own.call("room.since", json!({"seq": 0})).unwrap();
    let log = log["entries"].as_array().unwrap();
    assert!(log.iter().all(|e| e["author"] != "bob"), "{log:?}");
    let again = w.device("bob", rights_of_role("editor"));
    let open = json!({"doc": "a.txt"});
    assert_eq!(refused(&again, "doc.open", open), ErrorCode::NotGranted);
}

#[test]
fn a_role_changes_with_the_session_and_a_removed_guest_stays_out() {
    let w = window("roles");
    w.backend.audit_devices_in(&w.dir.join("config"));
    let _own = w.owner();
    w.room.begin("demo", "Ada").unwrap();
    let eve = w.guest("eve", Role::Viewer);
    let write = || json!({"path": "new.txt"});
    assert_eq!(refused(&eve, "fs.create", write()), ErrorCode::NotGranted);
    w.room.seat(&peer("eve"), Role::Editor).unwrap();
    assert!(eve.call("room.status", json!({})).is_err(), "ended");
    let eve = w.device("eve", rights_of_role("editor"));
    eve.call("fs.create", write()).unwrap();
    w.room.unseat(&peer("eve")).unwrap();
    let eve = w.device("eve", rights_of_role("editor"));
    assert_eq!(refused(&eve, "fs.create", write()), ErrorCode::NotGranted);
    // A new invitation is a new place.
    let eve = w.guest("eve", Role::Viewer);
    let status = eve.call("room.status", json!({})).unwrap();
    assert_eq!(status["participants"].as_array().unwrap().len(), 1);
    w.room.end().unwrap();

    // The log of the devices says who was let in, with which role, and the end (behaviour 109).
    let log = std::fs::read_to_string(w.dir.join("config/remote/audit.jsonl")).unwrap();
    let lines: Vec<(String, String)> = (log.lines())
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|l| l["method"].as_str().unwrap().starts_with("room."))
        .filter(|l| l["peer"] == "local:window")
        .map(|l| {
            let text = |k: &str| l[k].as_str().unwrap_or_default().to_owned();
            (text("method"), text("outcome"))
        })
        .collect();
    let line = |m: &str, o: &str| (m.to_owned(), o.to_owned());
    assert_eq!(
        lines,
        [
            line("room.begin", "shared from the window"),
            line("room.set_role", "role none -> viewer"),
            line("room.set_role", "role viewer -> editor"),
            line("room.remove", "ok"),
            line("room.set_role", "role none -> viewer"),
            line("room.end", "sharing ended"),
        ]
    );
}

#[test]
fn a_guest_who_types_without_a_break_changes_nothing_after_the_end() {
    let w = window("race");
    let _own = w.owner();
    for round in 0..20 {
        w.room.begin("demo", "Ada").unwrap();
        let mut eve = w.guest("eve", Role::Editor);
        eve.open_doc("a.txt").unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&stop);
        let typing = std::thread::spawn(move || {
            while !seen.load(Ordering::SeqCst) {
                if eve.edit("a.txt", &insert(0, "e")).is_err() {
                    break;
                }
                eve.pump(Duration::from_millis(1));
            }
        });
        std::thread::sleep(Duration::from_millis(20));
        w.room.end().unwrap();
        let after = std::fs::read_to_string(w.file("a.txt")).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        stop.store(true, Ordering::SeqCst);
        typing.join().unwrap();
        let later = std::fs::read_to_string(w.file("a.txt")).unwrap();
        assert_eq!(later, after, "round {round}");
        assert!(
            w.backend.document("a.txt").is_none(),
            "round {round}: only the room held it"
        );
    }
}
