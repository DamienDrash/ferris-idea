//! `SPEC-0385` AK-47, AK-49, AK-50, AK-51: a room's files sealed, taken over, refused, rotated.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::*;
use crate::private::crash;
use crate::{KeyProvider, MemoryProvider};

const FOLDER: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "ffffffffffffffffffffffffffffffff";
const ENTRY: &str = r#"{"seq":1,"author":"Ada Marker","doc":"plans-marker.txt"}"#;
const CONTENT: &[u8] = b"content-marker";

/// A key store the process can die beside.
#[derive(Default)]
struct Dying(MemoryProvider);

impl KeyProvider for Dying {
    fn name(&self) -> String {
        self.0.name()
    }
    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        self.0.get(item)
    }
    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        private::step().map_err(|e| e.to_string())?;
        self.0.put(item, value)
    }
    fn delete(&self, item: &str) -> Result<(), String> {
        private::step().map_err(|e| e.to_string())?;
        self.0.delete(item)
    }
}

struct Server {
    state: tempfile::TempDir,
    keys: KeyRing,
}

fn hash(bytes: &[u8]) -> String {
    HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

impl Server {
    fn new() -> Self {
        Self {
            state: tempfile::Builder::new().prefix("rooms-").tempdir().unwrap(),
            keys: KeyRing::new(Arc::new(Dying::default())),
        }
    }

    fn dir(&self) -> PathBuf {
        self.state.path().join("rooms").join(FOLDER)
    }

    fn identity(&self) -> PathBuf {
        self.state.path().join("identity")
    }

    fn rooms(&self) -> Rooms {
        Rooms::new(self.state.path(), self.keys.clone())
    }

    /// A plain room as the versions before wrote it, with what a crash of theirs left.
    fn plain(&self) {
        let blobs = self.dir().join(PLAIN);
        std::fs::create_dir_all(&blobs).unwrap();
        std::fs::write(self.dir().join(META), "{\"name\":\"meta-marker\"}").unwrap();
        // A damaged line stays as it is.
        let journal = format!("{ENTRY}\n{{\"cut-marker\n{ENTRY}\n");
        std::fs::write(self.dir().join(JOURNAL), journal).unwrap();
        for content in [CONTENT, b"FIAR\x01 looks sealed, marker", b""] {
            std::fs::write(blobs.join(hash(content)), content).unwrap();
        }
        std::fs::write(self.dir().join("room.json.tmp-4711"), "half a marker").unwrap();
        std::fs::write(blobs.join("ab.tmp-4711"), "half a marker").unwrap();
    }

    /// The whole room is there and nothing of it is readable on the disk.
    fn whole(&self) {
        let room = self.rooms().open(&self.dir()).unwrap();
        self.reads(&room);
        for (path, bytes) in self.files() {
            let text = String::from_utf8_lossy(&bytes);
            let name = path.display().to_string();
            assert!(!text.contains("marker"), "{name} is plain");
            assert!(!name.contains(&hash(CONTENT)), "{name} tells the content");
            assert!(!name.contains(".tmp"), "{name} was left");
        }
        assert!(!self.dir().join(PLAIN).exists());
    }

    fn reads(&self, room: &Room) {
        let meta = room.meta().unwrap().unwrap();
        assert_eq!(&meta[..], b"{\"name\":\"meta-marker\"}");
        assert_eq!(lines(room), [ENTRY, "{\"cut-marker", ENTRY]);
        for content in [CONTENT, b"FIAR\x01 looks sealed, marker", b""] {
            assert_eq!(&room.kept(&hash(content)).unwrap().unwrap()[..], content);
        }
        assert!(room.kept(&hash(b"never kept")).unwrap().is_none());
    }

    fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            for e in private::list(dir).unwrap() {
                match e.file_type().unwrap().is_dir() {
                    true => walk(&e.path(), out),
                    false if e.file_name() == LOCK => {}
                    false => out.push((e.path(), std::fs::read(e.path()).unwrap())),
                }
            }
        }
        let mut out = Vec::new();
        walk(self.state.path(), &mut out);
        out.sort();
        out
    }

    /// The ids of every protected file: a new data key comes with a new id.
    fn ids(&self) -> BTreeSet<String> {
        let sealed = self.files();
        let heads = sealed.iter().filter_map(|(_, b)| at_rest::split(b).ok());
        heads.map(|(h, _)| h.file).collect()
    }
}

fn lines(room: &Room) -> Vec<String> {
    let mut out = Vec::new();
    let torn = room.journal(&mut |l| out.push(String::from_utf8(l.to_vec()).unwrap()));
    assert_eq!(torn.unwrap(), 0);
    out
}

/// AK-47: what is written is sealed and reads back, and the first write makes the room.
#[test]
fn a_new_room_is_sealed_from_its_first_write() {
    let s = Server::new();
    let room = s.rooms().open(&s.dir()).unwrap();
    assert!(room.meta().unwrap().is_none());
    assert!(!s.dir().exists(), "looking makes nothing");
    room.set_meta(b"{\"name\":\"meta-marker\"}").unwrap();
    room.append(&[ENTRY]).unwrap();
    let beside = s.rooms().open(&s.dir()).unwrap();
    beside.append(&["{\"cut-marker"]).unwrap();
    room.append(&[ENTRY]).unwrap();
    for content in [CONTENT, b"FIAR\x01 looks sealed, marker", b""] {
        room.keep(&hash(content), content).unwrap();
        beside.keep(&hash(content), content).unwrap();
    }
    s.reads(&room);
    s.whole();
    room.rewrite(&[ENTRY]).unwrap();
    beside.append(&["after"]).unwrap();
    assert_eq!(lines(&room), [ENTRY, "after"]);
    let e = s
        .rooms()
        .open(&s.state.path().join("elsewhere").join(FOLDER));
    assert!(e.is_err(), "a rotation would not find it");
}

/// AK-49: killed at every single change of the disk and the key store, once more while it
/// recovers, a plain room is there in full after the next start, and nothing plain is.
#[test]
fn taking_over_a_plain_room_survives_a_crash_at_every_step() {
    let mut n = 0;
    loop {
        let s = Server::new();
        s.plain();
        let (_, died) = crash::at(n, || s.rooms().seal_all().map(|_| ()));
        crash::at(n / 2, || s.rooms().seal_all().map(|_| ())).0.ok();
        let (_, failed) = s.rooms().seal_all().unwrap();
        assert!(failed.is_empty(), "step {n}: {failed:?}");
        s.whole();
        assert!(s.keys.item(&format!("room-{FOLDER}")).unwrap().is_some());
        if !died {
            break;
        }
        n += 1;
    }
    assert!(n > 25, "only {n} steps");
}

/// AK-50: a room that was sealed is never taken for a plain one or for none.
#[test]
fn a_sealed_room_never_becomes_plain_or_none() {
    let s = Server::new();
    s.plain();
    let old = s.files();
    s.rooms().open(&s.dir()).unwrap();
    let sealed = s.files();
    let refuse = |s: &Server, keys: &KeyRing, what: &str| {
        let before = s.files();
        let e = Rooms::new(s.state.path(), keys.clone()).open(&s.dir());
        let e = e.err().unwrap_or_else(|| panic!("{what} was opened"));
        assert_eq!(s.files(), before, "{what}: files changed");
        e.to_string()
    };
    let put = |files: &[(PathBuf, Vec<u8>)]| {
        let _ = std::fs::remove_dir_all(s.dir());
        for (p, b) in files {
            private::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
        }
    };

    let none = KeyRing::new(Arc::new(MemoryProvider::default()));
    let e = refuse(&s, &none, "a missing key");
    assert!(e.contains("key version 1 is missing"), "{e}");
    none.current().unwrap();
    let e = refuse(&s, &none, "another key");
    assert!(e.contains("another key store"), "{e}");
    assert!(none.item(&format!("room-{FOLDER}")).unwrap().is_none());

    // A forged or older plain room, in whole or in part, and no room.
    std::fs::write(s.dir().join(META), "{}").unwrap();
    let e = refuse(&s, &s.keys, "a plain room.json");
    assert!(e.contains("--accept-room"), "{e}");
    std::fs::remove_file(s.dir().join(META)).unwrap();
    refuse(&s, &s.keys, "no room.json");
    put(&sealed);
    std::fs::remove_file(s.dir().join(JOURNAL)).unwrap();
    refuse(&s, &s.keys, "no journal");
    put(&sealed);
    let mut damaged = std::fs::read(s.dir().join(META)).unwrap();
    *damaged.last_mut().unwrap() ^= 1;
    std::fs::write(s.dir().join(META), damaged).unwrap();
    refuse(&s, &s.keys, "a damaged room.json");
    std::fs::remove_dir_all(s.dir()).unwrap();
    let e = s.rooms().open(&s.dir()).err().unwrap().to_string();
    assert!(e.contains("is gone"), "{e}");
    assert_eq!(s.rooms().accept(&s.dir(), false).unwrap(), Found::Missing);
    assert!(s.rooms().open(&s.dir()).is_err(), "asking accepts nothing");

    // The owner accepts the older plain copy, then that there is no room.
    std::fs::create_dir_all(s.dir()).unwrap();
    put(&old);
    refuse(&s, &s.keys, "an older plain copy");
    assert_eq!(s.rooms().accept(&s.dir(), true).unwrap(), Found::Plain);
    s.whole();
    assert_eq!(s.rooms().accept(&s.dir(), true).unwrap(), Found::Nothing);
    std::fs::remove_dir_all(s.dir()).unwrap();
    assert_eq!(s.rooms().accept(&s.dir(), true).unwrap(), Found::Missing);
    assert!(s.rooms().open(&s.dir()).unwrap().meta().unwrap().is_none());

    // A copy of the sealed folder opens again on the same key store.
    put(&sealed);
    s.whole();
    // A history without its people is no new room, sealed or plain.
    let t = Server::new();
    t.plain();
    std::fs::remove_file(t.dir().join(META)).unwrap();
    refuse(&t, &t.keys, "a journal without room.json");
}

/// AK-48: a file of another room, or of another name, is refused although the key is the same.
#[test]
fn one_rooms_file_never_stands_in_for_anothers() {
    let s = Server::new();
    let dirs = [FOLDER, OTHER].map(|f| s.state.path().join("rooms").join(f));
    let rooms = dirs.clone().map(|d| s.rooms().open(&d).unwrap());
    for (i, r) in rooms.iter().enumerate() {
        r.set_meta(format!("{{\"room\":{i}}}").as_bytes()).unwrap();
        r.keep("one", b"first").unwrap();
        r.keep("two", b"second").unwrap();
    }
    let file = |r: &Room, id: &str| r.kept_file(id).unwrap().0;
    std::fs::copy(file(&rooms[0], "one"), file(&rooms[0], "two")).unwrap();
    assert!(rooms[0].kept("two").is_err());
    for name in [META, JOURNAL, NAMES] {
        std::fs::copy(dirs[1].join(name), dirs[0].join(name)).unwrap();
        let opened = s.rooms().open(&dirs[0]);
        let kept = opened.and_then(|r| r.meta().and(r.journal(&mut |_| {})).and(r.kept("one")));
        assert!(kept.is_err(), "{name}");
        match name {
            META => rooms[0].set_meta(b"{}").unwrap(),
            JOURNAL => rooms[0].rewrite(&[ENTRY]).unwrap(),
            _ => {}
        }
    }
}

/// AK-51: a rekey, which rotates first, killed at every step: every file opens at each moment, the
/// next start finishes it, and a process that goes on writing meanwhile loses nothing.
#[test]
fn a_rekey_survives_a_crash_at_every_step_beside_a_writer() {
    let mut n = 0;
    loop {
        let s = Server::new();
        s.plain();
        let people = s.identity().join("people.bin");
        at_rest::write(&s.keys, &people, "people", true, b"people-marker").unwrap();
        let writer = s.rooms().open(&s.dir()).unwrap();
        s.reads(&writer);
        let before = s.ids();
        let all = places(s.state.path());
        let (_, died) = crash::at(n, || {
            at_rest::rekey(&s.keys, &s.identity(), &all).map(|_| ())
        });
        // Before its mark is written a rekey has not begun.
        let begun = !died || s.identity().join("rekey.json").exists();
        s.reads(&s.rooms().open(&s.dir()).unwrap());
        let read = at_rest::read(&s.keys, &people, "people", true).unwrap();
        assert_eq!(&read.unwrap()[..], b"people-marker", "step {n}");
        writer.append(&["meanwhile"]).unwrap();
        writer.keep("new", b"kept-marker").unwrap();

        at_rest::maintain(&s.keys, &s.identity(), &all, 0).unwrap();
        writer.append(&["after"]).unwrap();
        let room = s.rooms().open(&s.dir()).unwrap();
        let now = lines(&room);
        assert_eq!(now.len(), 5, "step {n}: {now:?}");
        assert_eq!(now[3..], ["meanwhile", "after"]);
        assert_eq!(&room.kept("new").unwrap().unwrap()[..], b"kept-marker");
        let left: Vec<_> = s.files().into_iter().map(|(p, _)| p).collect();
        let marks = [".tmp", "rekey.json", "rotation.json"];
        assert!(
            !left
                .iter()
                .any(|p| marks.iter().any(|m| p.to_string_lossy().ends_with(m))),
            "step {n}: {left:?}"
        );
        if begun {
            assert!(
                s.keys.kek(1).is_err(),
                "step {n}: the old KEK is still there"
            );
            assert!(before.is_disjoint(&s.ids()), "step {n}: an old data key");
        }
        if !died {
            break;
        }
        n += 1;
    }
    assert!(n > 25, "only {n} steps");
}

/// AK-51: a rotation reaches the rooms of `selfhost` too, and a room folder that cannot be read
/// keeps the old key alive.
#[cfg(unix)]
#[test]
fn a_rotation_takes_every_room_along_or_does_not_happen() {
    use std::os::unix::fs::PermissionsExt;
    let s = Server::new();
    let dir = s.state.path().join("audit/rooms").join(OTHER);
    let room = s.rooms().open(&dir).unwrap();
    room.set_meta(b"{}").unwrap();
    room.append(&[ENTRY]).unwrap();
    let all = places(s.state.path());
    let mode = |m| {
        let to = std::fs::Permissions::from_mode(m);
        std::fs::set_permissions(dir.parent().unwrap(), to).unwrap();
    };
    if !nix::unistd::geteuid().is_root() {
        mode(0o000);
        assert!(at_rest::rotate(&s.keys, &s.identity(), &all).is_err());
        s.keys.kek(1).expect("the old key stays");
        mode(0o700);
    }
    assert_eq!(at_rest::rotate(&s.keys, &s.identity(), &all).unwrap(), 2);
    assert!(s.keys.kek(1).is_err());
    assert_eq!(lines(&s.rooms().open(&dir).unwrap()), [ENTRY]);

    // The state folder on another machine: no key is made up for its files.
    let fresh = KeyRing::new(Arc::new(MemoryProvider::default()));
    let e = at_rest::maintain(&fresh, &s.identity(), &all, 0).unwrap_err();
    assert!(e.to_string().contains("without its key store"), "{e}");
    assert!(fresh.current_version().unwrap().is_none());
}

/// What sealing costs: run by hand in a release build with `--ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn what_a_large_journal_costs() {
    use std::io::Write;
    use std::time::Instant;
    let entry = format!("{{\"seq\":1,\"text\":\"{}\"}}", "x".repeat(300));
    let count = 200_000;
    let s = Server::new();
    std::fs::create_dir_all(s.dir()).unwrap();
    std::fs::write(s.dir().join(META), "{}").unwrap();
    let text = format!("{entry}\n").repeat(count);
    std::fs::write(s.dir().join(JOURNAL), &text).unwrap();
    println!("journal: {count} entries, {} MB", text.len() / 1_000_000);
    let time = |what: &str, f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        println!("{what}: {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
    };
    let mut n = 0;
    time("read plain", &mut || {
        let text = std::fs::read_to_string(s.dir().join(JOURNAL)).unwrap();
        n = text.lines().count();
    });
    time("take over", &mut || {
        s.rooms().open(&s.dir()).map(drop).unwrap()
    });
    let room = s.rooms().open(&s.dir()).unwrap();
    time("open a sealed room", &mut || {
        s.rooms().open(&s.dir()).map(drop).unwrap();
    });
    time("read sealed", &mut || {
        room.journal(&mut |_| n += 1).unwrap();
    });
    assert_eq!(n, 2 * count);
    let each = |what: &str, f: &mut dyn FnMut()| {
        let mut took: Vec<f64> = (0..5000)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        took.sort_by(f64::total_cmp);
        println!(
            "{what}: {:.0} us median, {:.0} us p95",
            took[2500], took[4750]
        );
    };
    let plain = s.state.path().join("plain.jsonl");
    each("append plain", &mut || {
        let mut f = private::append(&plain).unwrap();
        f.write_all(entry.as_bytes()).unwrap();
        f.write_all(b"\n").unwrap();
    });
    each("append sealed", &mut || room.append(&[&entry]).unwrap());
    let all = places(s.state.path());
    time("rotate", &mut || {
        at_rest::rotate(&s.keys, &s.identity(), &all)
            .map(drop)
            .unwrap();
    });
    time("rekey", &mut || {
        at_rest::rekey(&s.keys, &s.identity(), &all)
            .map(drop)
            .unwrap();
    });
}
