//! `SPEC-0323` v18 AK-60: the owner stops sharing a terminal at the very moment another member
//! joins it or types into it. `BEFORE_LOCK` runs the owner's `term.share` at exactly that point of
//! the member's request, so the order is forced and nothing sleeps.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{BackendConfig, ClientSession, Connection, Peer, in_process};

use super::*;

const LIMIT: Duration = Duration::from_secs(30);

fn open(b: &Backend, folder: &str, peer: Option<&str>) -> ClientSession {
    let (window, server) = in_process();
    let bb = b.clone();
    let peer = peer.map(|n| Peer {
        name: format!("device:{n}:{n}"),
        rights: Right::ALL.to_vec(),
    });
    std::thread::spawn(move || match peer {
        Some(p) => bb.serve_as(server, p),
        None => bb.serve(server),
    });
    ClientSession::open(window, folder, "t", "h", None).unwrap()
}

/// The hook and the counter are the module's; one test at a time uses them.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A room with its owner and a runner, and the owner's terminal with its stream.
fn shared_room(dir: &PathBuf) -> (Backend, ClientSession, ClientSession, String, u32) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("state")),
        peer: "ssh:owner@10.0.0.9".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    room::bind(&b, RoomConfig::default());
    let options = HostOptions {
        language_servers: false,
        shell: Some("/bin/sh".into()),
        ..HostOptions::default()
    };
    bind(&b, &options);
    let folder = dir.join("p").display().to_string();
    let own = open(&b, &folder, None);
    own.call("room.create", json!({"name": "demo"})).unwrap();
    let link = own.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
    let rita = open(&b, &folder, Some("rita"));
    rita.call("room.join", json!({"link": link})).unwrap();
    // Only an admin makes a runner; the session ends and she comes back with the role.
    own.call(
        "room.set_role",
        json!({"person": "device:rita", "role": "runner"}),
    )
    .unwrap();
    let rita = open(&b, &folder, Some("rita"));
    let back = rita.call("room.join", json!({})).unwrap();
    assert_eq!(back["role"], "runner");
    let t = own.call("term.open", json!({})).unwrap();
    let (id, stream) = (
        t["term"].as_str().unwrap().to_owned(),
        t["stream"].as_u64().unwrap() as u32,
    );
    own.connection().unwrap().open_sending(stream);
    (b, own, rita, id, stream)
}

/// Lets the owner stop sharing at the point where the member's next request has passed its checks.
fn unshare_before_the_lock(owner: Connection, term: &str) {
    let params = json!({"term": term, "mode": "off"});
    *BEFORE_LOCK.lock().unwrap() = Some(Box::new(move || {
        owner.call("term.share", params, LIMIT).unwrap();
    }));
}

fn read_until(conn: &Connection, stream: u32, needle: &str) -> String {
    let t0 = Instant::now();
    let mut all = Vec::new();
    while t0.elapsed() < LIMIT && !String::from_utf8_lossy(&all).contains(needle) {
        all.extend(conn.read_stream(stream, Duration::from_millis(100)).0);
    }
    String::from_utf8_lossy(&all).into_owned()
}

#[test]
fn unsharing_at_the_moment_a_member_joins_or_types_wins() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("idc-term-unshare-{}", std::process::id()));
    let (_b, own, rita, term, stream) = shared_room(&dir);
    let (oc, rc) = (own.connection().unwrap(), rita.connection().unwrap());
    let share = |mode: &str| {
        own.call("term.share", json!({"term": term, "mode": mode}))
            .unwrap()
    };

    // Joining: the first checks saw the terminal shared, the owner stopped before the stream was
    // joined. The member is refused and nobody watches.
    share("read");
    unshare_before_the_lock(oc.clone(), &term);
    let e = rita
        .call("term.attach", json!({"term": term}))
        .expect_err("joining a terminal that was just unshared");
    assert_eq!(e.code, ErrorCode::NotFound, "{e}");
    assert!(BEFORE_LOCK.lock().unwrap().is_none(), "the owner acted");

    // Typing: the chunk was checked while typing was allowed, the owner stopped before it reached
    // the shell. The shell never gets it: what the owner types next is the first line it runs.
    share("write");
    let joined = rita.call("term.attach", json!({"term": term})).unwrap();
    let watching = joined["stream"].as_u64().unwrap() as u32;
    rc.open_sending(watching);
    unshare_before_the_lock(oc.clone(), &term);
    rc.send_data(watching, b"echo sneaked-$((40+2))\n", LIMIT)
        .unwrap();
    // The stream ends once the owner has stopped sharing.
    let t0 = Instant::now();
    let mut end = None;
    while end.is_none() && t0.elapsed() < LIMIT {
        end = rc.read_stream(watching, Duration::from_millis(100)).1;
    }
    assert_eq!(end.as_deref(), Some("unshared"));
    // A request of the member after the typed chunk is answered only once the chunk was handled.
    rita.call("session.ping", json!({})).unwrap();
    oc.send_data(stream, b"echo own-$((40+2))\n", LIMIT)
        .unwrap();
    let seen = read_until(&oc, stream, "own-42");
    assert!(seen.contains("own-42"), "{seen}");
    assert!(!seen.contains("sneaked"), "{seen}");
    drop((own, rita));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0323 v23 AK-69: `runner` taken away between the check of a typed chunk and the shell.
#[test]
fn taking_runner_away_at_the_moment_a_member_types_wins() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("idc-term-role-{}", std::process::id()));
    let (_b, own, rita, term, stream) = shared_room(&dir);
    let (oc, rc) = (own.connection().unwrap(), rita.connection().unwrap());
    // A terminal the runner opened, which runs with the owner's account.
    let hers = rita.call("term.open", json!({})).unwrap()["stream"]
        .as_u64()
        .unwrap() as u32;
    rc.open_sending(hers);
    let alive = dir.join("p/alive");
    let gone = dir.join("p/gone");
    rc.send_data(
        hers,
        format!(
            "trap 'touch {0}; exit' HUP; touch {1}; while :; do sleep 0.05; done\n",
            gone.display(),
            alive.display()
        )
        .as_bytes(),
        LIMIT,
    )
    .unwrap();
    let appears = |p: &PathBuf| {
        let t0 = Instant::now();
        while !p.exists() && t0.elapsed() < LIMIT {
            std::thread::sleep(Duration::from_millis(20));
        }
        p.exists()
    };
    assert!(appears(&alive), "her shell runs");

    own.call("term.share", json!({"term": term, "mode": "write"}))
        .unwrap();
    let joined = rita.call("term.attach", json!({"term": term})).unwrap();
    let watching = joined["stream"].as_u64().unwrap() as u32;
    rc.open_sending(watching);
    // While she is a runner, what she types arrives.
    rc.send_data(watching, b"echo rita-$((40+1))\n", LIMIT)
        .unwrap();
    assert!(read_until(&oc, stream, "rita-41").contains("rita-41"));

    let before = HANDED_OVER.load(Ordering::SeqCst);
    let owner = oc.clone();
    *BEFORE_LOCK.lock().unwrap() = Some(Box::new(move || {
        let params = json!({"person": "device:rita", "role": "editor"});
        owner.call("room.set_role", params, LIMIT).unwrap();
    }));
    rc.send_data(watching, b"echo sneaked-$((40+2))\n", LIMIT)
        .unwrap();
    let t0 = Instant::now();
    while HANDED_OVER.load(Ordering::SeqCst) == before && t0.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(HANDED_OVER.load(Ordering::SeqCst) > before);
    assert!(BEFORE_LOCK.lock().unwrap().is_none(), "the owner acted");
    oc.send_data(stream, b"echo own-$((40+2))\n", LIMIT)
        .unwrap();
    let seen = read_until(&oc, stream, "own-42");
    assert!(seen.contains("own-42"), "{seen}");
    assert!(!seen.contains("sneaked"), "{seen}");
    assert!(rita.call("session.ping", json!({})).is_err());
    assert!(appears(&gone), "her shell ended with her role");
    drop((own, rita));
    let _ = std::fs::remove_dir_all(&dir);
}
