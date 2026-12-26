//! `SPEC-0323` v25 behaviours 26, 27, 103: a room whose files cannot be read is not taken for no
//! room, a server's keeper gets every file of a room, and a shortened journal loses no entry.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_session::room::keep::{RoomFiles, RoomKeeper};
use ferris_idea_session::room::{self, RoomConfig, Rooms};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, ErrorCode, RpcError, in_process};
use serde_json::{Value, json};

const DAY: u64 = 86_400_000;

struct Host {
    dir: PathBuf,
    now: Arc<AtomicU64>,
    keeper: Option<Arc<dyn RoomKeeper>>,
}

impl Host {
    fn new(tag: &str) -> Self {
        let dir = format!("ferris-idea-room-files-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("project")).unwrap();
        Self {
            dir: std::fs::canonicalize(dir).unwrap(),
            now: Arc::new(AtomicU64::new(100 * DAY)),
            keeper: None,
        }
    }

    /// A backend of its own on the same project and state folder, as after a restart.
    fn start(&self) -> (Backend, Arc<Rooms>) {
        let b = Backend::new(BackendConfig {
            folder: Some(self.dir.join("project")),
            state_dir: Some(self.dir.join("state")),
            peer: "ssh:owner@10.0.0.9".into(),
            rooms: self.keeper.clone(),
            ..BackendConfig::default()
        });
        let now = Arc::clone(&self.now);
        let cfg = RoomConfig {
            now: Arc::new(move || now.load(Ordering::SeqCst)),
            // The test itself says when: nothing is written behind its back.
            tick: Duration::from_secs(3600),
            ..RoomConfig::default()
        };
        let rooms = room::bind(&b, cfg);
        (b, rooms)
    }

    fn open(&self, b: &Backend) -> Result<ClientSession, RpcError> {
        let (window, server) = in_process();
        let bb = b.clone();
        std::thread::spawn(move || bb.serve(server));
        let project = self.dir.join("project").display().to_string();
        ClientSession::open(window, &project, "t", "h", None)
    }

    fn room_dir(&self) -> PathBuf {
        let rooms = std::fs::read_dir(self.dir.join("state/rooms")).unwrap();
        rooms.flatten().next().expect("a room folder").path()
    }

    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let all = std::fs::read_dir(self.room_dir()).unwrap().flatten();
        all.filter(|e| e.path().is_file() && e.file_name() != "room.lock")
            .map(|e| (e.path(), std::fs::read(e.path()).unwrap()))
            .collect()
    }
}

fn create_file(s: &ClientSession, path: &str) {
    let change = json!({"kind": "create", "path": path, "text": "secret text\n"});
    s.call("room.apply", json!({ "changes": [change] }))
        .unwrap();
}

fn history(s: &ClientSession) -> Vec<Value> {
    let all = s.call("room.history", json!({})).unwrap();
    all["entries"].as_array().unwrap().clone()
}

/// AK-73: a damaged `room.json`, a history without one, and files another server sealed: nobody is
/// let into the project, no new room is made over them, and no file changes.
#[test]
fn a_room_that_cannot_be_read_is_not_taken_for_no_room() {
    let host = Host::new("unreadable");
    // This one opened the project before there was a room.
    let (early, _) = host.start();
    let before = host.open(&early).unwrap();
    {
        let (b, rooms) = host.start();
        let own = host.open(&b).unwrap();
        own.call("room.create", json!({"name": "demo"})).unwrap();
        create_file(&own, "a.txt");
        rooms.flush(&b);
    }
    let e = before.call("room.create", json!({})).unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict, "a room is there by now: {e}");

    let meta = host.room_dir().join("room.json");
    let good = std::fs::read(&meta).unwrap();
    let cases: [(&str, Option<&[u8]>); 4] = [
        ("cut off", Some(&good[..good.len() / 2])),
        ("empty", Some(b"")),
        ("sealed by a server", Some(b"FIAR\x01\0\0\0\x02{}")),
        ("gone", None),
    ];
    for (what, bytes) in cases {
        match bytes {
            Some(bytes) => std::fs::write(&meta, bytes).unwrap(),
            None => std::fs::remove_file(&meta).unwrap(),
        }
        let files = host.files();
        let (b, _) = host.start();
        let Err(e) = host.open(&b) else {
            panic!("{what}: the project opened without its room")
        };
        assert_eq!(e.code, ErrorCode::Unavailable, "{what}: {e}");
        let folder = host.dir.display().to_string();
        assert!(!e.message.contains(&folder), "{what}: no path for guests");
        let e = before.call("room.create", json!({})).unwrap_err();
        assert!(!e.message.is_empty(), "{what}");
        assert_eq!(host.files(), files, "{what}: files changed");
    }
    std::fs::write(&meta, good).unwrap();
    let (b, _) = host.start();
    assert_eq!(history(&host.open(&b).unwrap()).len(), 1);
}

/// AK-73: once a server has sealed the files, a process that still has the plain room open writes
/// nothing plain over or beside them.
#[test]
fn a_plain_room_stops_writing_when_its_files_were_sealed() {
    let host = Host::new("sealed-meanwhile");
    let (b, rooms) = host.start();
    let own = host.open(&b).unwrap();
    let room = own.call("room.create", json!({"name": "demo"})).unwrap();
    assert_eq!(room["at_rest"], "plain");
    for name in ["room.json", "journal.jsonl"] {
        std::fs::write(host.room_dir().join(name), b"FIAR\x01 sealed").unwrap();
    }
    let sealed = host.files();
    create_file(&own, "a.txt");
    rooms.flush(&b);
    let e = own.call("room.share", json!({"role": "viewer"}));
    rooms.flush(&b);
    let del = json!({"changes": [{"kind": "delete", "path": "a.txt"}]});
    assert!(
        own.call("room.apply", del).is_err(),
        "no plain copy is kept"
    );
    assert_eq!(host.files(), sealed, "{e:?}");
    assert!(host.dir.join("project/a.txt").exists());
}

/// AK-74: the entry after a shortened journal is a line of its own; two entries earlier versions
/// wrote on one line are both read.
#[test]
fn a_shortened_journal_loses_no_entry() {
    let host = Host::new("shortened");
    let (b, rooms) = host.start();
    let own = host.open(&b).unwrap();
    own.call("room.create", json!({"name": "demo"})).unwrap();
    let later = |days: u64| host.now.fetch_add(days * DAY, Ordering::SeqCst);
    create_file(&own, "old.txt");
    later(20);
    create_file(&own, "kept.txt");
    later(15);
    rooms.tick(&b);
    create_file(&own, "new.txt");
    rooms.flush(&b);
    let expected = |s: &ClientSession| {
        let all = history(s);
        let paths: Vec<_> = all.iter().map(|e| e["path"].as_str().unwrap()).collect();
        assert_eq!(paths.len(), 2, "{paths:?}");
        assert!(paths.contains(&"kept.txt") && paths.contains(&"new.txt"));
    };
    expected(&own);
    let (again, _) = host.start();
    expected(&host.open(&again).unwrap());

    let journal = host.room_dir().join("journal.jsonl");
    let text = std::fs::read_to_string(&journal).unwrap();
    assert_eq!(text.lines().count(), 2);
    std::fs::write(&journal, text.replacen("}\n{", "}{", 1)).unwrap();
    let (again, _) = host.start();
    expected(&host.open(&again).unwrap());
}

/// What a keeper was given, by name.
#[derive(Default)]
struct Memory(Mutex<BTreeMap<String, Vec<u8>>>);

impl Memory {
    fn put(&self, name: &str, bytes: Vec<u8>) -> io::Result<()> {
        self.0.lock().unwrap().insert(name.into(), bytes);
        Ok(())
    }
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(name).cloned()
    }
}

struct Shared(Arc<Memory>);

impl RoomKeeper for Shared {
    fn open(&self, dir: &Path) -> io::Result<Arc<dyn RoomFiles>> {
        assert_eq!(dir.file_name().unwrap().len(), 32);
        Ok(self.0.clone())
    }
}

impl RoomFiles for Memory {
    fn sealed(&self) -> bool {
        true
    }
    fn meta(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.get("meta"))
    }
    fn set_meta(&self, text: &str) -> io::Result<()> {
        self.put("meta", text.into())
    }
    fn journal(&self, each: &mut dyn FnMut(&[u8])) -> io::Result<()> {
        let text = self.get("journal").unwrap_or_default();
        let lines = text.split(|b| *b == b'\n').filter(|l| !l.is_empty());
        lines.for_each(each);
        Ok(())
    }
    fn append(&self, lines: &[String]) -> io::Result<()> {
        let mut text = self.get("journal").unwrap_or_default();
        text.extend(lines.iter().flat_map(|l| [l.as_bytes(), b"\n"]).flatten());
        self.put("journal", text)
    }
    fn rewrite(&self, lines: &[String]) -> io::Result<()> {
        self.put("journal", Vec::new())?;
        self.append(lines)
    }
    fn keep(&self, id: &str, bytes: &[u8]) -> io::Result<()> {
        self.put(id, bytes.to_vec())
    }
    fn kept(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.get(id))
    }
}

/// AK-73: every file of a room goes through the server's keeper and none beside it, over a
/// restart too, deleted files included.
#[test]
fn a_servers_keeper_gets_every_file_of_the_room() {
    let mut host = Host::new("keeper");
    let memory = Arc::new(Memory::default());
    host.keeper = Some(Arc::new(Shared(memory.clone())));
    let (b, rooms) = host.start();
    let own = host.open(&b).unwrap();
    let room = own.call("room.create", json!({"name": "demo"})).unwrap();
    assert_eq!(room["at_rest"], "sealed");
    create_file(&own, "a.txt");
    let del = json!({"changes": [{"kind": "delete", "path": "a.txt"}]});
    own.call("room.apply", del).unwrap();
    rooms.flush(&b);
    assert_eq!(memory.0.lock().unwrap().len(), 3, "meta, journal, the file");

    let (again, _) = host.start();
    let own = host.open(&again).unwrap();
    assert_eq!(history(&own).len(), 2);
    own.call("room.undo", json!({})).unwrap();
    let back = std::fs::read_to_string(host.dir.join("project/a.txt")).unwrap();
    assert_eq!(back, "secret text\n");
    let beside = std::fs::read_dir(host.dir.join("state/rooms")).unwrap();
    assert_eq!(beside.count(), 0, "a file beside the keeper");
}
