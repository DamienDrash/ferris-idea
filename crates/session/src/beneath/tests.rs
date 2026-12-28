//! Links swapped, inside and outside, and pipes (`SPEC-0317` behaviour 18b).

use std::collections::BTreeMap;
use std::os::unix::fs::symlink;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::json;

use crate::docs::{DocStore, SetChange};
use crate::fsops::{create, delete, list, read, rename, write};
use crate::ot::Op;
use crate::rpc::ErrorCode;

/// A project `p` beside a folder `outside`, both with `a.rs` and `sub/keep`.
fn beside(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("ferris-idea-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (folder, text) in [("p/swap", "inside"), ("outside", "secret")] {
        std::fs::create_dir_all(dir.join(folder).join("sub")).unwrap();
        std::fs::write(dir.join(folder).join("a.rs"), text).unwrap();
        std::fs::write(dir.join(folder).join("sub/keep"), text).unwrap();
    }
    std::fs::write(dir.join("outside/only-outside"), "secret").unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    (dir.join("p"), dir)
}

/// Every file below `dir` with its contents.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            found.extend(tree(&path));
        }
        found.insert(path.clone(), std::fs::read(&path).ok());
    }
    found
}

/// Holds the swapping thread of [`while_swapping`].
#[derive(Default)]
pub struct Swapper {
    wanted: AtomicBool,
    cycle: Mutex<()>,
    /// The swaps there and back that are complete.
    swaps: AtomicUsize,
}

impl Swapper {
    /// Waits for the swap under way to end and starts no other one while the result is held:
    /// `swap` is the real folder.
    pub fn hold(&self) -> MutexGuard<'_, ()> {
        // Without the flag the swapping thread could take the lock again and again.
        self.wanted.store(true, Ordering::SeqCst);
        let held = self.cycle.lock().unwrap_or_else(PoisonError::into_inner);
        self.wanted.store(false, Ordering::SeqCst);
        held
    }
}

/// Runs `work` while another thread keeps swapping `swap` with a link to `outside`, which must
/// stay as it is.
pub fn while_swapping(name: &str, work: impl FnOnce(&Path, &Swapper)) {
    let (root, dir) = beside(name);
    let outside = dir.join("outside");
    let before = tree(&outside);
    symlink(&outside, root.join("link")).unwrap();
    let stop = AtomicBool::new(false);
    let swapper = Swapper::default();
    std::thread::scope(|s| {
        s.spawn(|| {
            // `work` may have made a new `swap` in the gap.
            let mv = |a: &str, b: &str| {
                while std::fs::rename(root.join(a), root.join(b)).is_err() {
                    let _ = std::fs::remove_dir_all(root.join(b));
                }
            };
            while !stop.load(Ordering::Relaxed) {
                while swapper.wanted.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
                let _cycle = swapper.cycle.lock().unwrap_or_else(PoisonError::into_inner);
                mv("swap", "real");
                mv("link", "swap");
                mv("swap", "link");
                mv("real", "swap");
                swapper.swaps.fetch_add(1, Ordering::SeqCst);
            }
        });
        // A failed check must end the other thread too.
        let result = catch_unwind(AssertUnwindSafe(|| work(&root, &swapper)));
        stop.store(true, Ordering::Relaxed);
        if let Err(e) = result {
            resume_unwind(e);
        }
    });
    assert_eq!(tree(&outside), before);
    let _ = std::fs::remove_dir_all(dir);
}

/// `SPEC-0317/AK-38`.
#[test]
fn a_folder_swapped_for_a_link_never_leads_outside() {
    while_swapping("swap", |root, _| {
        let mut done = [0; 7];
        for i in 0..14_000 {
            let ok = match i % 7 {
                0 => read(root, &json!({"path": "swap/a.rs"})).map(|(v, _)| {
                    assert_eq!(v["text"], "inside");
                }),
                1 => list(root, &json!({"path": "swap"})).map(|v| {
                    assert!(!v.to_string().contains("only-outside"), "{v}");
                }),
                2 => write(root, &json!({"path": "swap/a.rs", "text": "inside"})).map(drop),
                3 => create(root, &json!({"path": "swap/sub/new/x"})).map(drop),
                4 => rename(root, &json!({"from": "swap/sub/keep", "to": "swap/k"})).map(drop),
                5 => rename(root, &json!({"from": "swap/k", "to": "swap/sub/keep"})).map(drop),
                _ => delete(root, &json!({"path": "swap/sub", "recursive": true})).map(drop),
            };
            done[i % 7] += usize::from(ok.is_ok());
        }
        // The race was one: the calls that need no other call before them also succeeded.
        assert!([0, 1, 2, 3, 6].iter().all(|i| done[*i] > 0), "{done:?}");
    });
}

/// `SPEC-0317/AK-39`: links inside the project work, others and pipes are refused.
#[test]
fn links_inside_work_and_pipes_are_refused() {
    let (root, dir) = beside("links");
    symlink("swap", root.join("rel")).unwrap();
    symlink(root.join("rel"), root.join("chain")).unwrap();
    symlink("../outside", root.join("out")).unwrap();
    symlink("out", root.join("out-chain")).unwrap();
    symlink(dir.join("gone"), root.join("nowhere")).unwrap();
    for inside in ["rel", "chain"] {
        let path = format!("{inside}/a.rs");
        write(&root, &json!({"path": path, "text": inside})).unwrap();
        let (v, _) = read(&root, &json!({"path": path})).unwrap();
        assert_eq!(
            (&v["path"], &v["text"]),
            (&json!("swap/a.rs"), &json!(inside))
        );
        let made = create(&root, &json!({"path": format!("{inside}/new/{inside}/x")}));
        assert_eq!(made.unwrap()["path"], format!("swap/new/{inside}/x"));
        let listed = list(&root, &json!({"path": inside})).unwrap();
        assert_eq!(listed["entries"][0]["path"], "swap/new");
    }
    for outside in ["out", "out-chain", "nowhere"] {
        let p = json!({"path": format!("{outside}/a.rs"), "text": "x"});
        assert!(read(&root, &p).is_err(), "{outside}");
        assert!(write(&root, &p).is_err(), "{outside}");
        assert!(create(&root, &json!({"path": format!("{outside}/n/x")})).is_err());
        assert!(list(&root, &json!({"path": outside})).is_err(), "{outside}");
    }
    assert!(!dir.join("gone").exists());
    // A folder goes with the links in it, not with what they name.
    symlink("../../outside", root.join("swap/new/out")).unwrap();
    delete(&root, &json!({"path": "swap/new", "recursive": true})).unwrap();
    assert!(dir.join("outside/sub/keep").exists() && !root.join("swap/new").exists());
    // A pipe is refused at once, not when somebody writes to it.
    nix::unistd::mkfifo(&root.join("pipe.rs"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let p = json!({"path": "pipe.rs", "text": "x"});
        let _ = tx.send((read(&root, &p).unwrap_err(), write(&root, &p).unwrap_err()));
    });
    let (r, w) = rx.recv_timeout(std::time::Duration::from_secs(1)).unwrap();
    assert_eq!((r.code, w.code), (ErrorCode::Invalid, ErrorCode::Invalid));
    let _ = std::fs::remove_dir_all(dir);
}

/// `SPEC-0317/AK-40`: documents, a room's file operations and the watch's listing.
#[test]
fn documents_and_the_watch_never_lead_outside() {
    while_swapping("docs", |root, swapper| {
        let blobs = root.with_file_name("blobs");
        std::fs::create_dir_all(&blobs).unwrap();
        let mut alone = DocStore::new(root.to_owned(), Default::default());
        let mut room = DocStore::new(root.to_owned(), Default::default());
        let files = crate::room::keep::PlainFiles::new(blobs.parent().unwrap());
        room.enter_room(std::sync::Arc::new(|_| {}), std::sync::Arc::new(files));
        let file = |path: &str, dir| SetChange::Create {
            path: path.into(),
            dir,
            text: Some("inside".into()),
            blob: None,
        };
        let moved = |from: &str, to: &str| SetChange::Rename {
            from: from.into(),
            to: to.into(),
        };
        let gone = |path: &str| SetChange::Delete { path: path.into() };
        // Successes of the held rounds by kind; successes, refusals and swaps of the others.
        let mut held = [0; 6];
        let (mut raced_ok, mut refused, mut swaps) = (0, 0, 0);
        // 1,500 rounds against the swaps, and every eleventh, the first one too, with `swap` held
        // still: on a loaded machine the swaps can otherwise spoil every single save.
        for round in 0..1_650 {
            let still = (round % 11 == 0).then(|| swapper.hold());
            let before = swapper.swaps.load(Ordering::SeqCst);
            let mut note = |kind: usize, ok: bool| match (&still, ok) {
                (Some(_), _) => held[kind] += usize::from(ok),
                (None, true) => raced_ok += 1,
                (None, false) => refused += 1,
            };
            let opened = alone.open("swap/a.rs", "c");
            if let Ok(info) = opened {
                assert!(!info.text.contains("secret"));
                let op = Op {
                    at: 0,
                    delete: info.text.len(),
                    insert: "inside".into(),
                };
                let edited = alone.edit(&info.doc, info.revision, "c", 1, &[op]).unwrap();
                note(0, alone.save(&info.doc, edited.revision, true).is_ok());
                let _ = alone.disk_check(&info.doc);
                let now = alone.snapshot(&info.doc).unwrap();
                assert!(!now.text.contains("secret"));
                alone.close(&info.doc, "c");
            } else {
                note(0, false);
            }
            // The second change of a set fails now and then, which undoes the first.
            let sets = [
                vec![file("swap/sub/d/x", false), file("swap/sub/e", true)],
                vec![moved("swap/sub/d", "swap/new/d"), file("swap/b.rs", false)],
                vec![gone("swap/b.rs"), gone("swap/new")],
                vec![gone("swap/sub")],
            ];
            for (i, set) in sets.iter().enumerate() {
                note(i + 1, room.apply_set("p", 1, set).is_ok());
            }
            let seen = crate::watch::snapshot(root, &["swap/only-outside".into()]);
            note(5, seen.is_ok());
            if let Ok(seen) = seen {
                let names = format!("{:?}", seen.files);
                assert!(!names.contains("only-outside"), "{names}");
            }
            if still.is_none() {
                swaps += swapper.swaps.load(Ordering::SeqCst) - before;
            }
        }
        for kept in std::fs::read_dir(blobs).unwrap() {
            assert_ne!(std::fs::read(kept.unwrap().path()).unwrap(), b"secret");
        }
        assert!(
            held[0] > 0 && held[1] > 0 && held[4] > 0 && held[5] > 0,
            "{held:?}"
        );
        // The other rounds really raced: the swaps went on and were felt both ways.
        eprintln!("swaps {swaps}, succeeded {raced_ok}, refused {refused}");
        assert!(
            swaps >= 100 && raced_ok > 0 && refused > 0,
            "swaps {swaps}, succeeded {raced_ok}, refused {refused}"
        );
    });
}

/// `SPEC-0317/AK-43`: the local history lies in the swapped folder while a document is saved; a save
/// without an entry is said.
#[test]
fn the_history_of_a_save_never_leads_outside() {
    while_swapping("history", |root, _| {
        std::fs::create_dir(root.join(".ferris-idea")).unwrap();
        symlink("../swap", root.join(".ferris-idea/history")).unwrap();
        std::fs::write(root.join("a.txt"), "start").unwrap();
        let mut store = DocStore::new(root.to_owned(), Default::default());
        let id = store.open("a.txt", "c").unwrap().doc;
        let (mut kept, mut gaps) = (0, 0);
        for i in 0..1_500 {
            let now = store.snapshot(&id).unwrap();
            let op = Op {
                at: 0,
                delete: now.text.len(),
                insert: format!("text {i}"),
            };
            let edited = store.edit(&id, now.revision, "c", i + 1, &[op]).unwrap();
            store.save(&id, edited.revision, false).unwrap();
            match store.take_history_gaps().as_slice() {
                [] => kept += 1,
                [gap] => {
                    assert!(gap.starts_with("a.txt was saved without"), "{gap}");
                    gaps += 1;
                }
                more => panic!("{more:?}"),
            }
        }
        assert!(kept > 0 && gaps > 0, "{kept} kept, {gaps} gaps");
    });
}

/// `SPEC-0317/AK-41`: in a room, a folder with links and a pipe in it goes without reading what
/// they name; undoing brings its files back.
#[test]
fn a_room_deletes_links_without_keeping_what_they_name() {
    let (root, dir) = beside("room-links");
    symlink("../../outside/a.rs", root.join("swap/out")).unwrap();
    symlink("a.rs", root.join("swap/in")).unwrap();
    nix::unistd::mkfifo(&root.join("swap/pipe"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    let blobs = dir.join("blobs");
    std::fs::create_dir_all(&blobs).unwrap();
    let mut room = DocStore::new(root.clone(), Default::default());
    let files = crate::room::keep::PlainFiles::new(blobs.parent().unwrap());
    room.enter_room(std::sync::Arc::new(|_| {}), std::sync::Arc::new(files));
    let delete = SetChange::Delete {
        path: "swap".into(),
    };
    room.apply_set("p", 1, &[delete]).unwrap();
    assert!(!root.join("swap").exists() && dir.join("outside/a.rs").exists());
    // `a.rs` and `sub/keep` have the same contents.
    assert_eq!(std::fs::read_dir(blobs).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// `SPEC-0317` behaviour 18b, v28: a file may have any size and take no room on the disk; the backend holds no more
/// of one than a document may have, and says so. The room keeps no such file and does not delete it.
#[test]
fn a_file_of_any_size_is_not_held_in_memory() {
    let (root, dir) = beside("sparse");
    let big = std::fs::File::create(root.join("big")).unwrap();
    big.set_len(1 << 40).unwrap();
    let e = read(&root, &json!({"path": "big"})).unwrap_err();
    assert_eq!(e.code, ErrorCode::TooLarge, "{e}");
    assert!(e.message.contains("32 MiB"), "{e}");
    big.set_len(crate::fsops::MAX_READ).unwrap();
    let (answer, bytes) = read(&root, &json!({"path": "big"})).unwrap();
    assert_eq!(answer["bytes"], crate::fsops::MAX_READ);
    assert_eq!(bytes.unwrap().len() as u64, crate::fsops::MAX_READ);
    std::fs::remove_dir_all(dir).unwrap();
}
