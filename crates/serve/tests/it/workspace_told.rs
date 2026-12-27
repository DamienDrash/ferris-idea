//! `SPEC-0386` AK-24 (v3.8, behaviour 52): what people learn about their project's workspace, over the
//! server's own forwarder and on the fake engine. The state, the step of a start and the time of the
//! end go to everybody but a guest, the rest to those who may run something.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_session::{BackendConfig, ClientSession, ErrorCode, Right};
use serde_json::{Value, json};

use crate::workspace_served::{refused, serve, session};
use crate::workspace_start::{PEER, RUNNER, Setup, WAIT, gateway, setup};

fn folder(s: &Setup) -> PathBuf {
    let root = s.dir.path().canonicalize().unwrap();
    let folder = root.join("data/projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    folder
}

/// What `who` is told until a message with `state`, that one included.
fn until(
    who: &mut ClientSession,
    from: &Receiver<(String, Value)>,
    state: &str,
    all: &mut Vec<Value>,
) {
    let since = Instant::now();
    loop {
        who.pump(Duration::from_millis(100));
        for (method, mut v) in from.try_iter() {
            assert_eq!(method, "container.changed");
            // The number every event of a session has.
            v.as_object_mut().unwrap().remove("seq").unwrap();
            all.push(v);
        }
        if all.last().is_some_and(|v| v["state"] == state) {
            return;
        }
        assert!(since.elapsed() < WAIT, "not {state}: {all:?}");
    }
}

/// `container.start` once the server has cleared the engine.
fn start(who: &ClientSession) -> Value {
    let since = Instant::now();
    loop {
        match who.call("container.start", json!({})) {
            Ok(v) => return v,
            Err(e) if e.message.contains("clearing away") => {
                assert!(since.elapsed() < WAIT, "{e}");
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => panic!("{e}"),
        }
    }
}

fn steps(all: &[Value]) -> Vec<&str> {
    all.iter().filter_map(|v| v["step"].as_str()).collect()
}

/// AK-24: who may only read or edit starts and stops nothing, sees each change and no detail; who
/// may run something sees all of it, and is told when a start is through instead of asking again.
#[test]
fn people_learn_the_state_by_what_they_may_do() {
    let s = setup(
        &format!(
            "{}\negress_allow = [\"crates.io:443\"]\nvcpus = 3",
            gateway()
        ),
        None,
    );
    let folder = folder(&s);
    let set = serve(&s, &folder);
    let mut viewer = session(&set, &folder, "v", Role::Viewer);
    let editor = session(&set, &folder, "e", Role::Editor);
    let mut runner = session(&set, &folder, "Rita", Role::Runner);
    let seen = viewer.listen_host("container.");
    let told = runner.listen_host("container.");

    let stopped = json!({"state": "stopped"});
    assert_eq!(viewer.call("container.status", json!({})).unwrap(), stopped);
    let all = runner.call("container.status", json!({})).unwrap();
    assert_eq!(all["egress"], json!([{"host": "crates.io", "port": 443}]));
    assert_eq!(
        (&all["vcpus"], &all["use"]["vcpu_seconds"]),
        (&json!(3), &json!(0))
    );
    for who in [&viewer, &editor] {
        for method in ["container.start", "container.stop"] {
            assert_eq!(refused(who, method, json!({})).code, ErrorCode::NotGranted);
        }
    }
    let e = refused(&runner, "container.start", json!({"image": "other"}));
    assert_eq!(e.code, ErrorCode::Invalid);
    // Another window opens the project, and the text is followed: neither starts anything.
    let again = session(&set, &folder, "v", Role::Viewer);
    assert!(again.call("container.status", json!({})).is_ok());
    assert_eq!(viewer.open_doc("a.c").unwrap().text(), "int one;\n");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(s.project.state(), State::Stopped);
    assert!(s.engine.created().is_empty());

    let answer = start(&runner);
    assert_eq!(answer["state"], "starting", "{answer}");
    assert_eq!(answer["starter"], "Rita", "{answer}");
    let (mut few, mut many) = (Vec::new(), Vec::new());
    until(&mut runner, &told, "running", &mut many);
    until(&mut viewer, &seen, "running", &mut few);
    let order = ["network", "image", "container", "backend"];
    for all in [&few, &many] {
        let mut said = steps(all);
        said.dedup();
        assert_eq!(said, order, "{all:?}");
    }
    // The first answer after the message is the program's, without another try.
    assert!(runner.call("term.open", json!({})).is_ok());
    for v in &few {
        let known = ["state", "step", "ends"];
        let keys = v.as_object().unwrap().keys();
        assert_eq!(
            keys.filter(|k| !known.contains(&k.as_str())).count(),
            0,
            "{v}"
        );
    }
    let last = few.last().unwrap();
    assert_eq!(last["ends"]["why"], "idle", "{last}");
    assert!(
        last["ends"]["at"].as_str().unwrap().starts_with("20"),
        "{last}"
    );
    let last = many.last().unwrap();
    assert_eq!(last["runtime"], "runsc", "{last}");
    assert!(
        last["image"].as_str().unwrap().contains("@sha256:"),
        "{last}"
    );
    assert!(!last.to_string().contains("device:"), "{last}");

    s.ahead.fetch_add(60, Ordering::SeqCst);
    let answer = runner.call("container.stop", json!({})).unwrap();
    assert!(answer["state"] == "stopping" || answer["state"] == "stopped");
    few.clear();
    until(&mut viewer, &seen, "stopped", &mut few);
    assert_eq!(few, [json!({"state": "stopping"}), stopped.clone()]);
    s.nothing_left();
    // Nothing runs: asking for the stop again is no error.
    let answer = runner.call("container.stop", json!({})).unwrap();
    assert_eq!(answer["state"], "stopped");
    let used = answer["use"]["vcpu_seconds"].as_u64().unwrap();
    assert!((180..180 + 3 * WAIT.as_secs()).contains(&used), "{answer}");
}

/// AK-24: a start that fails says so to everybody and why only to those who may run something; a guest
/// of the room learns nothing at all.
#[test]
fn a_failed_start_gives_its_reason_to_those_who_may_run_and_a_guest_learns_nothing() {
    let s = setup(&gateway(), None);
    let folder = folder(&s);
    let base = BackendConfig {
        // The room is kept there.
        state_dir: Some(s.dir.path().canonicalize().unwrap().join("state")),
        ..BackendConfig::default()
    };
    let set = s
        .server
        .serve(std::slice::from_ref(&folder), &base)
        .unwrap();
    let mut admin = session(&set, &folder, "a", Role::Admin);
    admin.call("room.create", json!({})).unwrap();
    let link = |params| {
        let made = admin.call("room.share", params).unwrap();
        made["link"].as_str().unwrap().to_owned()
    };
    let anonymous = link(json!({"audience": "anonymous", "ttl_seconds": 3600}));
    let members = link(json!({"role": "viewer"}));
    let mut guest = session(&set, &folder, "g", Role::Admin);
    guest.call("room.join", json!({"link": anonymous})).unwrap();
    let mut viewer = session(&set, &folder, "v", Role::Viewer);
    viewer.call("room.join", json!({"link": members})).unwrap();
    let nothing = guest.listen_host("container.");
    let seen = viewer.listen_host("container.");
    let told = admin.listen_host("container.");
    assert_eq!(
        refused(&guest, "container.status", json!({})).code,
        ErrorCode::NotGranted
    );

    s.engine.misbehave("the workspace does not start");
    start(&admin);
    let (mut few, mut many) = (Vec::new(), Vec::new());
    until(&mut admin, &told, "failed", &mut many);
    until(&mut viewer, &seen, "failed", &mut few);
    assert_eq!(few.last().unwrap(), &json!({"state": "failed"}));
    let why = many.last().unwrap()["reason"].as_str().unwrap();
    assert!(why.contains("runtime create failed"), "{why}");
    guest.pump(Duration::from_millis(300));
    assert_eq!(nothing.try_iter().count(), 0);
    s.nothing_left();
}

/// AK-20 (behaviour 53): a start names each part of the workspace that is not as at the project's last
/// start, to those who may run something and in the record, and never a command's text. A start that
/// failed was not the last one.
#[test]
fn a_start_names_what_somebody_changed_since_the_last_one() {
    let s = setup(&gateway(), None);
    let folder = folder(&s);
    let stop = || {
        assert!(s.project.stop_for(PEER, &RUNNER).unwrap());
        s.until("stopped", |s| *s == State::Stopped);
    };
    let changes = |rights: &[Right]| s.project.status(rights)["changes"].clone();
    s.run();
    let first = json!([{"what": "last-start", "change": "none"}]);
    assert_eq!(changes(&RUNNER), first);
    stop();
    s.run();
    assert_eq!(changes(&RUNNER), json!([]));
    assert!(s.said("asked, the same as the last start"));
    stop();

    // An editor writes the file; a runner starts it.
    let place = folder.join(".devcontainer/devcontainer.json");
    let text = std::fs::read_to_string(&place).unwrap();
    let mut file: Value = serde_json::from_str(&text).unwrap();
    let other = format!("ghcr.io/acme/ide@sha256:{}", "e".repeat(64));
    s.engine.has_image(&other);
    file["image"] = other.into();
    file["postCreateCommand"] = "echo token123".into();
    std::fs::write(&place, file.to_string()).unwrap();
    let named = json!([
        {"what": "image", "change": "changed"},
        {"what": "postCreateCommand", "change": "new"},
    ]);
    s.engine.misbehave("the workspace does not start");
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    s.until("failed", |s| matches!(s, State::Failed(_)));
    s.until("gone", |_| !s.list().contains("shop"));
    assert_eq!(changes(&RUNNER), named);
    s.engine.misbehave("");
    s.run();
    assert_eq!(changes(&RUNNER), named, "the failed one was not the last");
    assert_eq!(changes(&[Right::View, Right::Edit]), Value::Null);
    assert!(s.said("against the last start: image changed, postCreateCommand new"));
    assert!(!s.said("token123"));
    let kept = s.dir.path().join("data/usage/last-starts.json");
    let kept = std::fs::read_to_string(kept).unwrap();
    assert!(!kept.contains("token123"), "{kept}");
    stop();

    // The command goes again.
    file.as_object_mut().unwrap().remove("postCreateCommand");
    std::fs::write(&place, file.to_string()).unwrap();
    s.run();
    let gone = json!([{"what": "postCreateCommand", "change": "gone"}]);
    assert_eq!(changes(&RUNNER), gone);
}

/// AK-34 (behaviours 52, 52a): a person who may run something learns before the start what differs from the
/// last one and why it would be refused; asking makes and writes nothing. The project's folder in the
/// workspace is named while it runs, to those who may run something.
#[test]
fn a_plan_says_before_what_a_start_would_do_and_makes_nothing() {
    let s = setup(&gateway(), None);
    let folder = folder(&s);
    let set = serve(&s, &folder);
    let editor = session(&set, &folder, "e", Role::Editor);
    let runner = session(&set, &folder, "Rita", Role::Runner);
    let plan = || runner.call("container.plan", json!({}));
    let since = Instant::now();
    while let Some(why) = plan().unwrap()["refused"].as_str() {
        assert!(
            why.contains("clearing away") && since.elapsed() < WAIT,
            "{why}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let usage = || {
        let all = std::fs::read_dir(s.dir.path().join("data/usage")).unwrap();
        let mut all: Vec<_> = all
            .map(|e| e.unwrap().path())
            .map(|p| (std::fs::read(&p).ok(), p))
            .collect();
        all.sort();
        all
    };
    let before = (usage(), s.records.lock().unwrap().len());
    let first = plan().unwrap();
    assert_eq!(
        first["changes"],
        json!([{"what": "last-start", "change": "none"}])
    );
    assert!(first["image"].as_str().unwrap().contains("@sha256:"));
    assert_eq!(first.get("refused"), None);
    assert_eq!((usage(), s.records.lock().unwrap().len()), before);
    assert_eq!(s.project.state(), State::Stopped);
    assert!(s.engine.created().is_empty());
    let e = refused(&editor, "container.plan", json!({}));
    assert_eq!(e.code, ErrorCode::NotGranted);
    let e = refused(&runner, "container.plan", json!({"image": "other"}));
    assert_eq!(e.code, ErrorCode::Invalid);

    s.run();
    let status = |who: &ClientSession| who.call("container.status", json!({})).unwrap();
    let inside = status(&runner)["folder"].as_str().unwrap().to_owned();
    assert!(inside.starts_with('/'), "{inside}");
    assert_eq!(status(&editor).get("folder"), None);
    let e = refused(&runner, "container.plan", json!({}));
    assert_eq!(e.code, ErrorCode::Conflict);
    let ends = runner.call("container.stop", json!({})).unwrap();
    if ends["state"] == "stopping" {
        assert_eq!(ends["reason"], "asked for by Rita", "by name, not by id");
    }
    s.until("stopped", |s| *s == State::Stopped);
    assert_eq!(status(&runner).get("folder"), None);
    assert_eq!(plan().unwrap()["changes"], json!([]));

    let place = folder.join(".devcontainer/devcontainer.json");
    let text = std::fs::read_to_string(&place).unwrap();
    let mut file: Value = serde_json::from_str(&text).unwrap();
    file["postCreateCommand"] = "echo token123".into();
    std::fs::write(&place, file.to_string()).unwrap();
    let new = plan().unwrap();
    let named = json!([{"what": "postCreateCommand", "change": "new"}]);
    assert_eq!(new["changes"], named);
    assert!(!new.to_string().contains("token123"), "{new}");
    s.run();
    assert_eq!(status(&runner)["changes"], named);
}
