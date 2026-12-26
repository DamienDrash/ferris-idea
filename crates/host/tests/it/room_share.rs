//! SPEC-0323 v11 AK-42, AK-43 and AK-45 (session part): runs and terminals in a project room,
//! end to end over real sessions in the process with a real shell and real runs. Members watch
//! read-only, only `runner` and above act, a guest sees nothing, and the owner alone shares.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, Connection, ErrorCode, Peer, Right, in_process,
};
use serde_json::{Value, json};

const SLOW: Duration = Duration::from_secs(15);

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-room-share-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p/.ferris-idea")).unwrap();
    std::fs::write(
        dir.join("p/.ferris-idea/run.toml"),
        "[[run]]\nname = \"slow\"\ncommand = [\"sh\", \"-c\", \"echo first-line; sleep 30\"]\n",
    )
    .unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn backend(dir: &Path, with_room: bool) -> Backend {
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("state")),
        peer: "ssh:owner@10.0.0.9".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    if with_room {
        room::bind(
            &b,
            RoomConfig {
                tick: Duration::from_millis(20),
                ..RoomConfig::default()
            },
        );
    }
    ferris_idea_host::bind(
        &b,
        HostOptions {
            language_servers: false,
            poll: Duration::from_millis(200),
            shell: Some("/bin/sh".into()),
            ..HostOptions::default()
        },
    );
    b
}

fn open(b: &Backend, dir: &Path, peer: Option<&str>) -> ClientSession {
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
    ClientSession::open(window, &dir.join("p").display().to_string(), "t", "h", None).unwrap()
}

fn call(
    s: &ClientSession,
    method: &str,
    params: Value,
) -> Result<Value, ferris_idea_session::RpcError> {
    s.call_within(method, params, Duration::from_secs(30))
}

fn refused(s: &ClientSession, method: &str, params: Value) -> ErrorCode {
    call(s, method, params).expect_err(method).code
}

fn read_until(conn: &Connection, id: u32, needle: &str) -> (String, Option<String>) {
    let t0 = Instant::now();
    let mut all = Vec::new();
    let mut end = None;
    while t0.elapsed() < SLOW && end.is_none() {
        let (data, done) = conn.read_stream(id, Duration::from_millis(100));
        all.extend(data);
        end = done;
        if !needle.is_empty() && String::from_utf8_lossy(&all).contains(needle) {
            break;
        }
    }
    (String::from_utf8_lossy(&all).into_owned(), end)
}

fn heard(
    s: &mut ClientSession,
    rx: &Receiver<(String, Value)>,
    want: impl Fn(&str, &Value) -> bool,
) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < SLOW {
        s.pump(Duration::from_millis(20));
        while let Ok((m, p)) = rx.try_recv() {
            if want(&m, &p) {
                return true;
            }
        }
    }
    false
}

fn type_in(conn: &Connection, stream: u32, text: &str) {
    conn.send_data(stream, text.as_bytes(), Duration::from_secs(5))
        .unwrap();
}

#[test]
fn members_watch_runs_and_shared_terminals_and_only_runners_act() {
    let dir = scratch("room");
    let b = backend(&dir, true);
    let mut own = open(&b, &dir, None);
    call(&own, "room.create", json!({"name": "demo"})).unwrap();
    let link = |role: &str| {
        call(&own, "room.share", json!({"role": role})).unwrap()["link"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let (viewer_link, editor_link) = (link("viewer"), link("editor"));
    let anon = call(
        &own,
        "room.share",
        json!({"audience": "anonymous", "ttl_seconds": 3600}),
    )
    .unwrap()["link"]
        .clone();
    let join = |name: &str, link: Value| {
        let s = open(&b, &dir, Some(name));
        call(&s, "room.join", json!({"link": link})).unwrap();
        s
    };
    let mut viewer = join("vera", json!(viewer_link));
    let editor = join("eddie", json!(editor_link));
    let _editor_too = join("rita", json!(editor_link));
    let role = json!({"person": "device:rita", "role": "runner"});
    call(&own, "room.set_role", role).unwrap();
    let runner = open(&b, &dir, Some("rita"));
    assert_eq!(
        call(&runner, "room.join", json!({})).unwrap()["role"],
        "runner"
    );
    let mut guest = join("visitor", anon);
    let viewer_rx = viewer.listen_host("room.");
    let guest_rx = guest.listen_host("room.");

    // AK-42: a run of the owner, seen and watched by every member.
    let r = call(&own, "run.start", json!({"name": "slow"})).unwrap();
    let id = r["run"].as_str().unwrap().to_owned();
    assert!(heard(&mut viewer, &viewer_rx, |m, p| m == "room.run"
        && p["run"] == id.as_str()
        && p["state"] == "running"
        && p["client"] == own.info.client.as_str()));
    let mine = call(&own, "run.list", json!({})).unwrap();
    assert_eq!(mine["runs"][0]["own"], true, "{mine}");
    assert_eq!(mine["runs"][0]["stop"], true, "{mine}");
    assert!(mine["runs"][0]["seconds"].is_u64(), "{mine}");
    // SPEC-0382 AK-8: the list says of each caller what `run.stop` answers below.
    for (s, may) in [(&viewer, false), (&editor, false), (&runner, true)] {
        let l = call(s, "run.list", json!({})).unwrap();
        let run = &l["runs"][0];
        assert_eq!(
            (run["run"].as_str(), run["own"].as_bool()),
            (Some(id.as_str()), Some(false)),
            "{l}"
        );
        assert_eq!(run["stop"], may, "{l}");
        assert!(run["by"].as_str().is_some_and(|n| !n.is_empty()), "{l}");
    }
    let a = call(&viewer, "run.attach", json!({"run": id})).unwrap();
    let (out, _) = read_until(
        &viewer.connection().unwrap(),
        a["stdout"].as_u64().unwrap() as u32,
        "first-line",
    );
    assert!(out.contains("first-line"), "{out}");
    let a2 = call(&runner, "run.attach", json!({"run": id})).unwrap();
    let (out2, _) = read_until(
        &runner.connection().unwrap(),
        a2["stdout"].as_u64().unwrap() as u32,
        "first-line",
    );
    assert!(out2.contains("first-line"), "{out2}");
    assert_eq!(
        refused(&viewer, "run.stop", json!({"run": id})),
        ErrorCode::NotGranted
    );
    assert_eq!(
        refused(&editor, "run.stop", json!({"run": id})),
        ErrorCode::NotGranted
    );
    // A guest sees no one's runs.
    assert_eq!(
        call(&guest, "run.list", json!({})).unwrap()["runs"],
        json!([])
    );
    assert_eq!(
        refused(&guest, "run.attach", json!({"run": id})),
        ErrorCode::NotGranted
    );
    call(&runner, "run.stop", json!({"run": id})).unwrap();
    assert!(heard(&mut viewer, &viewer_rx, |m, p| m == "room.run"
        && p["run"] == id.as_str()
        && p["state"] == "finished"));
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    assert!(
        audit
            .lines()
            .any(|l| l.contains("\"run.stop\"") && l.contains("rita") && l.contains("\"ok\"")),
        "{audit}"
    );

    // AK-43: the owner's terminal, shared only by the owner.
    let t = call(&own, "term.open", json!({})).unwrap();
    let (tid, own_stream) = (
        t["term"].as_str().unwrap().to_owned(),
        t["stream"].as_u64().unwrap() as u32,
    );
    let own_conn = own.connection().unwrap();
    own_conn.open_sending(own_stream);
    let listed = |s: &ClientSession| {
        call(s, "term.list", json!({})).unwrap()["terminals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["term"] == tid.as_str())
            .cloned()
    };
    assert_eq!(listed(&viewer), None);
    assert_eq!(
        refused(&viewer, "term.attach", json!({"term": tid})),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(&viewer, "term.share", json!({"term": tid, "mode": "read"})),
        ErrorCode::NotGranted
    );
    assert_eq!(
        refused(&runner, "term.share", json!({"term": tid, "mode": "write"})),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(&own, "term.share", json!({"term": tid, "mode": "all"})),
        ErrorCode::Invalid
    );
    call(&own, "term.share", json!({"term": tid, "mode": "read"})).unwrap();
    assert!(heard(&mut viewer, &viewer_rx, |m, p| m == "room.term"
        && p["mode"] == "read"));
    assert_eq!(listed(&viewer).unwrap()["mode"], "read");
    let (vc, rc) = (viewer.connection().unwrap(), runner.connection().unwrap());
    let vs = call(&viewer, "term.attach", json!({"term": tid})).unwrap()["stream"]
        .as_u64()
        .unwrap() as u32;
    let rs = call(&runner, "term.attach", json!({"term": tid})).unwrap()["stream"]
        .as_u64()
        .unwrap() as u32;
    vc.open_sending(vs);
    rc.open_sending(rs);
    type_in(&own_conn, own_stream, "echo hello-$((6*7))\n");
    assert!(read_until(&vc, vs, "hello-42").0.contains("hello-42"));
    assert!(read_until(&rc, rs, "hello-42").0.contains("hello-42"));
    // Read-only: nobody else's typing reaches the shell.
    type_in(&vc, vs, "echo viewer-$((1+1))\n");
    type_in(&rc, rs, "echo runner-$((1+2))\n");
    std::thread::sleep(Duration::from_millis(500));
    type_in(&own_conn, own_stream, "echo mark-$((2*2))\n");
    let (seen, _) = read_until(&own_conn, own_stream, "mark-4");
    assert!(
        seen.contains("mark-4") && !seen.contains("viewer-2") && !seen.contains("runner-3"),
        "{seen}"
    );
    // Write: the runner types, the viewer still does not.
    call(&own, "term.share", json!({"term": tid, "mode": "write"})).unwrap();
    type_in(&vc, vs, "echo viewer-$((2+3))\n");
    std::thread::sleep(Duration::from_millis(300));
    type_in(&rc, rs, "echo runner-$((3+3))\n");
    let (seen, _) = read_until(&own_conn, own_stream, "runner-6");
    assert!(
        seen.contains("runner-6") && !seen.contains("viewer-5"),
        "{seen}"
    );
    assert_eq!(
        refused(
            &runner,
            "term.resize",
            json!({"term": tid, "cols": 90, "rows": 20})
        ),
        ErrorCode::NotGranted
    );
    assert_eq!(
        refused(&runner, "term.close", json!({"term": tid})),
        ErrorCode::NotGranted
    );
    // SPEC-0382 AK-8: the list says so before, also to one who may type into it.
    let offered = [&own, &runner, &viewer].map(|s| listed(s).unwrap()["stop"] == true);
    assert_eq!(offered, [true, false, false]);
    // Off: both watchers' streams end at once, the owner's goes on.
    call(&own, "term.share", json!({"term": tid, "mode": "off"})).unwrap();
    assert_eq!(read_until(&vc, vs, "").1.as_deref(), Some("unshared"));
    assert_eq!(read_until(&rc, rs, "").1.as_deref(), Some("unshared"));
    type_in(&own_conn, own_stream, "echo still-$((4+4))\n");
    assert!(
        read_until(&own_conn, own_stream, "still-8")
            .0
            .contains("still-8")
    );
    assert_eq!(listed(&viewer), None);

    // AK-45: the guest heard none of it.
    guest.pump(Duration::from_millis(200));
    let guest_heard: Vec<String> = guest_rx.try_iter().map(|(m, _)| m).collect();
    assert!(
        !guest_heard
            .iter()
            .any(|m| m == "room.run" || m == "room.term"),
        "{guest_heard:?}"
    );
    let _ = own.bye();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn without_a_room_only_own_runs_are_listed() {
    let dir = scratch("alone");
    let b = backend(&dir, false);
    let mut one = open(&b, &dir, None);
    let two = open(&b, &dir, None);
    let r = call(&one, "run.start", json!({"name": "slow"})).unwrap();
    let id = r["run"].as_str().unwrap().to_owned();
    assert_eq!(
        call(&two, "run.list", json!({})).unwrap()["runs"],
        json!([])
    );
    assert_eq!(
        refused(&two, "run.attach", json!({"run": id})),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(&two, "run.stop", json!({"run": id})),
        ErrorCode::NotFound
    );
    call(&one, "run.stop", json!({"run": id})).unwrap();
    let _ = one.bye();
    let _ = std::fs::remove_dir_all(&dir);
}
