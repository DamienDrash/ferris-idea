//! SPEC-0323 v12 AK-46: the latency budget of typing together. Two people in one room over real
//! sessions in the process (the store, the room's journal and the transport are real; the network
//! is not): every keystroke of one appears in the other's replica within the budget at the 95th
//! percentile.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Op, Peer, Right, in_process};
use serde_json::json;

/// The budget at the 95th percentile, without the network (`SPEC-0323` v12 behaviour 74).
const BUDGET_P95: Duration = Duration::from_millis(100);
/// Keystrokes measured.
const KEYS: usize = 200;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-room-latency-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(dir.join("project/a.txt"), "start\n").unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn session(b: &Backend, folder: &str, peer: Option<Peer>) -> ClientSession {
    let (window, server) = in_process();
    let bb = b.clone();
    std::thread::spawn(move || match peer {
        Some(p) => bb.serve_as(server, p),
        None => bb.serve(server),
    });
    ClientSession::open(window, folder, "t", "h", None).unwrap()
}

/// The `q` quantile of sorted `v`.
fn quantile(v: &[Duration], q: f64) -> Duration {
    v[((v.len() - 1) as f64 * q).round() as usize]
}

#[test]
fn another_persons_keystroke_arrives_within_the_budget() {
    let dir = scratch();
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("project")),
        state_dir: Some(dir.join("state")),
        peer: "ssh:owner@10.0.0.9".into(),
        ..BackendConfig::default()
    });
    room::bind(
        &b,
        RoomConfig {
            tick: Duration::from_millis(20),
            ..RoomConfig::default()
        },
    );
    let folder = dir.join("project").display().to_string();
    let mut own = session(&b, &folder, None);
    own.call("room.create", json!({"name": "demo"})).unwrap();
    let link = own.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
    let peer = Peer {
        name: "device:bob:bob".into(),
        rights: Right::ALL.to_vec(),
    };
    let mut bob = session(&b, &folder, Some(peer));
    bob.call("room.join", json!({"link": link})).unwrap();
    own.open_doc("a.txt").unwrap();
    bob.open_doc("a.txt").unwrap();

    let mut took = Vec::with_capacity(KEYS);
    for i in 0..KEYS {
        let at = own.doc("a.txt").unwrap().text().chars().count();
        let want = bob.doc("a.txt").unwrap().text().chars().count() + 1;
        let key = char::from(b'a' + (i % 26) as u8).to_string();
        let t0 = Instant::now();
        own.edit(
            "a.txt",
            &[Op {
                at,
                delete: 0,
                insert: key,
            }],
        )
        .unwrap();
        loop {
            own.pump(Duration::ZERO);
            bob.pump(Duration::from_millis(1));
            if bob.doc("a.txt").unwrap().text().chars().count() >= want {
                break;
            }
            assert!(
                t0.elapsed() < Duration::from_secs(10),
                "keystroke {i} never arrived"
            );
        }
        took.push(t0.elapsed());
        // Typing pace: about 12 keys a second.
        std::thread::sleep(Duration::from_millis(80).saturating_sub(t0.elapsed()));
    }
    assert!(own.settle(Duration::from_secs(10)));
    bob.pump(Duration::from_millis(50));
    assert_eq!(
        own.doc("a.txt").unwrap().text(),
        bob.doc("a.txt").unwrap().text()
    );
    took.sort();
    let (median, p95, max) = (quantile(&took, 0.5), quantile(&took, 0.95), took[KEYS - 1]);
    eprintln!(
        "room keystroke latency over {KEYS} keys: median {median:?}, p95 {p95:?}, max {max:?}"
    );
    assert!(
        p95 <= BUDGET_P95,
        "p95 {p95:?} over the budget {BUDGET_P95:?} (median {median:?}, max {max:?})"
    );
    let _ = own.bye();
    let _ = bob.bye();
    let _ = std::fs::remove_dir_all(&dir);
}
