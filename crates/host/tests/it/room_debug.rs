//! SPEC-0323 v17 AK-58 and AK-59: a debug session in a project room, end to end over real sessions
//! in the process with a real adapter process speaking DAP. Members watch read-only, only `runner`
//! and above act and only while the owner allows it, a guest sees nothing, and the owner alone
//! shares, sets breakpoints and ends.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, Connection, ErrorCode, Peer, Right, RpcError, in_process,
};
use serde_json::{Value, json};

const SLOW: Duration = Duration::from_secs(15);

/// An adapter that answers every request with its command and sends `continued` after a
/// `continue`.
const FAKE_ADAPTER: &str = r#"#!/usr/bin/env python3
import json, sys
inp, out = sys.stdin.buffer, sys.stdout.buffer
seq = 0
def send(m):
    global seq
    seq += 1
    m["seq"] = seq
    b = json.dumps(m).encode()
    out.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
    out.flush()
while True:
    line = inp.readline()
    if not line:
        break
    if not line.lower().startswith(b"content-length:"):
        continue
    n = int(line.split(b":")[1])
    inp.readline()
    req = json.loads(inp.read(n))
    send({"type": "response", "request_seq": req["seq"], "command": req["command"],
          "success": True, "body": {"asked": req["command"]}})
    if req["command"] == "continue":
        send({"type": "event", "event": "continued", "body": {"threadId": 1}})
"#;

fn has_python() -> bool {
    let found = Command::new("python3").arg("-V").output().is_ok();
    if !found {
        eprintln!("skipped: the fake debug adapter needs python3");
    }
    found
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-room-debug-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    let script = dir.join("fake-dap");
    std::fs::write(&script, FAKE_ADAPTER).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let dir = std::fs::canonicalize(dir).unwrap();
    ferris_idea_core::trust::trust_for_process(&dir.join("p"));
    dir
}

fn backend(dir: &Path) -> Backend {
    let b = Backend::new(BackendConfig {
        folder: Some(dir.join("p")),
        state_dir: Some(dir.join("state")),
        peer: "ssh:owner@10.0.0.9".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    room::bind(
        &b,
        RoomConfig {
            tick: Duration::from_millis(20),
            ..RoomConfig::default()
        },
    );
    ferris_idea_host::bind(
        &b,
        HostOptions {
            language_servers: false,
            extra_adapters: vec![(
                "fake-dap".into(),
                vec![dir.join("fake-dap").display().to_string()],
            )],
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

fn call(s: &ClientSession, method: &str, params: Value) -> Result<Value, RpcError> {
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

fn dap(seq: u64, command: &str) -> Vec<u8> {
    let body = json!({"seq": seq, "type": "request", "command": command}).to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// The member `name`, made a runner by the owner and back in the room.
fn made_runner(b: &Backend, dir: &Path, own: &ClientSession, name: &str) -> ClientSession {
    let here = open(b, dir, Some(name));
    call(&here, "room.join", json!({})).unwrap();
    let role = json!({"person": format!("device:{name}"), "role": "runner"});
    call(own, "room.set_role", role).unwrap();
    let s = open(b, dir, Some(name));
    assert_eq!(call(&s, "room.join", json!({})).unwrap()["role"], "runner");
    s
}

/// A room with an owner, a viewer, a runner and a guest, and the owner's debug session.
struct Room {
    dir: PathBuf,
    own: ClientSession,
    viewer: ClientSession,
    runner: ClientSession,
    guest: ClientSession,
    id: String,
    stream: u32,
}

fn room(tag: &str) -> Room {
    let dir = scratch(tag);
    let b = backend(&dir);
    let own = open(&b, &dir, None);
    call(&own, "room.create", json!({"name": "demo"})).unwrap();
    let link = |params: Value| call(&own, "room.share", params).unwrap()["link"].clone();
    let join = |name: &str, link: Value| {
        let s = open(&b, &dir, Some(name));
        call(&s, "room.join", json!({"link": link})).unwrap();
        s
    };
    let viewer = join("vera", link(json!({"role": "viewer"})));
    drop(join("rita", link(json!({"role": "editor"}))));
    let runner = made_runner(&b, &dir, &own, "rita");
    let guest = join(
        "visitor",
        link(json!({"audience": "anonymous", "ttl_seconds": 3600})),
    );
    let started = call(&own, "dap.start", json!({"adapter": "fake-dap"})).unwrap();
    let id = started["session"].as_str().unwrap().to_owned();
    let stream = started["stream"].as_u64().unwrap() as u32;
    own.connection().unwrap().open_sending(stream);
    Room {
        dir,
        own,
        viewer,
        runner,
        guest,
        id,
        stream,
    }
}

#[test]
fn members_watch_a_shared_debug_session_and_only_runners_act() {
    if !has_python() {
        return;
    }
    let Room {
        dir,
        own,
        viewer,
        runner,
        guest,
        id,
        stream,
    } = room("act");
    let session = json!({"session": id});
    let listed = |s: &ClientSession| call(s, "dap.list", json!({})).unwrap()["sessions"].clone();

    // Off: nobody else sees it; only the owner shares.
    let mine = listed(&own);
    assert_eq!(
        (&mine[0]["own"], &mine[0]["stop"], &mine[0]["child"]),
        (&json!(true), &json!(true), &json!(false))
    );
    assert_eq!(listed(&viewer), json!([]));
    assert_eq!(
        refused(&runner, "dap.watch", session.clone()),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(
            &runner,
            "dap.share",
            json!({"session": id, "mode": "control"})
        ),
        ErrorCode::NotFound
    );
    assert_eq!(
        refused(&viewer, "dap.share", json!({"session": id, "mode": "read"})),
        ErrorCode::NotGranted
    );

    // Read: the viewer and the runner watch what the adapter sends to the owner.
    call(&own, "dap.share", json!({"session": id, "mode": "read"})).unwrap();
    let seen = listed(&viewer);
    assert_eq!(
        (seen[0]["mode"].as_str(), seen[0]["own"].as_bool()),
        (Some("read"), Some(false))
    );
    // SPEC-0382 AK-8: ending it stays the owner's, also for one who may debug.
    assert_eq!(listed(&runner)[0]["stop"], false);
    assert_eq!(
        refused(&runner, "dap.stop", session.clone()),
        ErrorCode::NotFound
    );
    assert!(
        seen[0]["by"].as_str().is_some_and(|n| !n.is_empty()),
        "{seen}"
    );
    let (oc, vc, rc) = (
        own.connection().unwrap(),
        viewer.connection().unwrap(),
        runner.connection().unwrap(),
    );
    let watch = |s: &ClientSession| {
        call(s, "dap.watch", session.clone()).unwrap()["stream"]
            .as_u64()
            .unwrap() as u32
    };
    let (vs, rs) = (watch(&viewer), watch(&runner));
    oc.send_data(stream, &dap(1, "threads"), SLOW).unwrap();
    for (c, s) in [(&oc, stream), (&vc, vs), (&rc, rs)] {
        assert!(
            read_until(c, s, "\"request_seq\": 1")
                .0
                .contains("\"asked\": \"threads\"")
        );
    }
    // Watching is reading: what a watcher writes reaches nothing.
    vc.open_sending(vs);
    vc.send_data(vs, &dap(2, "continue"), SLOW).unwrap();
    assert_eq!(
        refused(
            &runner,
            "dap.request",
            json!({"session": id, "command": "threads"})
        ),
        ErrorCode::NotGranted
    );

    // Control: the runner steps; the answer is the runner's alone, the event everyone's.
    call(&own, "dap.share", json!({"session": id, "mode": "control"})).unwrap();
    let r = call(
        &runner,
        "dap.request",
        json!({"session": id, "command": "continue", "arguments": {"threadId": 1}}),
    )
    .unwrap();
    assert_eq!(r["response"]["body"]["asked"], "continue", "{r}");
    oc.send_data(stream, &dap(3, "threads"), SLOW).unwrap();
    let (mine, _) = read_until(&oc, stream, "\"request_seq\": 3");
    assert!(mine.contains("\"continued\""), "{mine}");
    assert!(!mine.contains("\"asked\": \"continue\""), "{mine}");
    // Everybody is told who made the program run (v20 behaviour 94).
    let by = r#""by":""#;
    assert!(mine.contains(by), "{mine}");
    let (watched, _) = read_until(&vc, vs, "\"request_seq\": 3");
    assert!(watched.contains("\"continued\"") && !watched.contains("\"asked\": \"continue\""));
    assert!(watched.contains(by), "{watched}");
    assert_eq!(
        refused(
            &viewer,
            "dap.request",
            json!({"session": id, "command": "threads"})
        ),
        ErrorCode::NotGranted
    );
    for command in ["setBreakpoints", "disconnect", "terminate", "setVariable"] {
        assert_eq!(
            refused(
                &runner,
                "dap.request",
                json!({"session": id, "command": command})
            ),
            ErrorCode::Invalid,
            "{command}"
        );
    }
    assert_eq!(
        refused(&runner, "dap.stop", session.clone()),
        ErrorCode::NotFound
    );
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    assert!(
        audit.lines().any(|l| l.contains("\"dap.request\"")
            && l.contains("rita")
            && l.contains("dap continue")
            && l.contains("\"ok\"")),
        "{audit}"
    );

    // A guest sees no one's debug sessions.
    assert_eq!(listed(&guest), json!([]));
    assert_eq!(
        refused(&guest, "dap.watch", session.clone()),
        ErrorCode::NotGranted
    );

    // Off: the watchers' streams end at once.
    call(&own, "dap.share", json!({"session": id, "mode": "off"})).unwrap();
    assert_eq!(read_until(&vc, vs, "").1.as_deref(), Some("unshared"));
    assert_eq!(read_until(&rc, rs, "").1.as_deref(), Some("unshared"));
    let _ = call(&own, "dap.stop", session);
}

#[test]
fn members_hear_when_a_debug_session_is_shared() {
    if !has_python() {
        return;
    }
    let Room {
        own,
        mut viewer,
        mut guest,
        id,
        ..
    } = room("hear");
    let (viewer_rx, guest_rx) = (viewer.listen_host("room."), guest.listen_host("room."));
    call(&own, "dap.share", json!({"session": id, "mode": "read"})).unwrap();
    let t0 = Instant::now();
    let mut heard = None;
    while heard.is_none() && t0.elapsed() < SLOW {
        viewer.pump(Duration::from_millis(20));
        heard = viewer_rx.try_iter().find(|(m, _)| m == "room.debug");
    }
    let (_, p) = heard.expect("room.debug");
    assert_eq!(
        (
            p["session"].as_str(),
            p["adapter"].as_str(),
            p["mode"].as_str()
        ),
        (Some(id.as_str()), Some("fake-dap"), Some("read")),
        "{p}"
    );
    assert_eq!(p["client"], own.info.client.as_str(), "{p}");
    guest.pump(Duration::from_millis(500));
    assert!(guest_rx.try_iter().all(|(m, _)| m != "room.debug"));
    let _ = call(&own, "dap.stop", json!({"session": id}));
}
