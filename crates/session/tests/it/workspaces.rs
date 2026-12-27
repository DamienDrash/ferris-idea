//! SPEC-0364 AK-1 to AK-7: several workspaces behind one listener, each sealed from the others,
//! with rights per workspace.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_session::workspaces::{GRANT_REMOVED, MAX_WORKSPACES, REMOVED, workspace_ids};
use ferris_idea_session::{
    BackendConfig, Connection, ErrorCode, Grants, Peer, Right, RpcError, WorkspaceSet, in_process,
};
use serde_json::{Value, json};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-ws-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for ws in ["alpha", "beta"] {
        std::fs::create_dir_all(dir.join(ws)).unwrap();
    }
    std::fs::write(dir.join("alpha/secret.txt"), "only in alpha").unwrap();
    std::fs::write(dir.join("beta/b.txt"), "beta").unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn set(dir: &Path) -> WorkspaceSet {
    WorkspaceSet::build(
        &[dir.join("alpha"), dir.join("beta")],
        &BackendConfig {
            state_dir: Some(dir.join("state")),
            peer: "test:host".into(),
            ..BackendConfig::default()
        },
        |_| {},
    )
    .unwrap()
}

fn device(name: &str, rights: &[Right]) -> Peer {
    Peer {
        name: format!("device:{name}:phone"),
        rights: rights.to_vec(),
    }
}

fn connect(set: &WorkspaceSet, peer: Peer, grants: Grants) -> Connection {
    let (window, server) = in_process();
    let set = set.clone();
    std::thread::spawn(move || set.serve_device(server, peer, grants));
    Connection::start(window).0
}

fn hello(c: &Connection, extra: Value) -> Result<Value, RpcError> {
    let mut params =
        json!({"protocol": "idecraft-session", "majors": [1], "build": "t", "client": "phone"});
    if let (Some(p), Some(e)) = (params.as_object_mut(), extra.as_object()) {
        p.extend(e.clone());
    }
    c.call("session.hello", params, Duration::from_secs(5))
}

fn call(c: &Connection, method: &str, params: Value) -> Result<Value, RpcError> {
    c.call(method, params, Duration::from_secs(5))
}

fn all(dir: &Path, rights: &[Right]) -> Grants {
    Grants::Only(vec![
        (dir.join("alpha"), rights.to_vec()),
        (dir.join("beta"), rights.to_vec()),
    ])
}

fn wait_until(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

/// AK-1: a session of `beta` reaches nothing of `alpha` and no answer names `alpha`. This replaces
/// the old check that a backend refuses a second workspace: a backend is still one workspace, a
/// set holds several.
#[test]
fn a_session_of_one_workspace_reaches_nothing_of_another() {
    let dir = scratch("cross");
    let s = set(&dir);
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("alpha"), dir.join("beta/link")).unwrap();
    let a = connect(&s, device("aa", &Right::ALL), all(&dir, &Right::ALL));
    assert_eq!(
        hello(&a, json!({"workspace": "alpha"})).unwrap()["workspace"],
        "alpha"
    );
    let opened = call(&a, "doc.open", json!({"path": "secret.txt"})).unwrap();
    let doc = opened["doc"].as_str().unwrap().to_owned();

    let b = connect(&s, device("aa", &Right::ALL), all(&dir, &Right::ALL));
    assert_eq!(
        hello(&b, json!({"workspace": "beta"})).unwrap()["workspace"],
        "beta"
    );
    let secret = dir.join("alpha/secret.txt").display().to_string();
    let mut attempts = vec![
        ("fs.read", json!({"path": secret})),
        ("fs.read", json!({"path": "../alpha/secret.txt"})),
        ("fs.list", json!({"path": "../alpha"})),
        ("fs.write", json!({"path": "../alpha/x.txt", "text": "x"})),
        ("doc.open", json!({"path": "../alpha/secret.txt"})),
        ("doc.snapshot", json!({"doc": doc})),
    ];
    if cfg!(unix) {
        attempts.push(("fs.read", json!({"path": "link/secret.txt"})));
        attempts.push(("doc.open", json!({"path": "link/secret.txt"})));
    }
    for (method, params) in attempts {
        let e = call(&b, method, params.clone()).unwrap_err();
        assert!(
            matches!(
                e.code,
                ErrorCode::Invalid | ErrorCode::NotFound | ErrorCode::Denied
            ),
            "{method} {params}: {e}"
        );
        // The answer may repeat the path the caller wrote, nothing more about it.
        let asked = params["path"].as_str().unwrap_or_default();
        // It quotes the path, on Windows with each `\\` written twice.
        let text = format!("{e} {}", e.hint.clone().unwrap_or_default())
            .replace(&format!("{asked:?}"), "")
            .replace(asked, "");
        assert!(
            !text.contains("alpha"),
            "{method} {params} names alpha: {text}"
        );
    }
    assert!(!dir.join("alpha/x.txt").exists());
    // Its own files work.
    assert!(call(&b, "fs.read", json!({"path": "b.txt"})).is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-2: hellos by id, by path, by neither, unknown, outside the set, without a grant, and
/// disagreeing.
#[test]
fn hello_chooses_one_workspace_and_refuses_alike_what_it_may_not_open() {
    let dir = scratch("hello");
    std::fs::create_dir_all(dir.join("elsewhere")).unwrap();
    let s = set(&dir);
    let only_beta = Grants::Only(vec![(dir.join("beta"), Right::ALL.to_vec())]);
    let open = |grants: Grants, extra: Value| {
        let c = connect(&s, device("bb", &[Right::View, Right::Edit]), grants);
        hello(&c, extra)
    };
    let by_id = open(all(&dir, &Right::ALL), json!({"workspace": "beta"})).unwrap();
    assert_eq!(by_id["workspace"], "beta");
    assert_eq!(by_id["root"], dir.join("beta").display().to_string());
    assert_eq!(by_id["rights"], json!(["view", "edit"]));
    let alpha = dir.join("alpha").display().to_string();
    let by_path = open(all(&dir, &Right::ALL), json!({"project": alpha})).unwrap();
    assert_eq!(by_path["workspace"], "alpha");
    // A path that only resolves to the folder, as a person writes it (on Windows without `\\?\`,
    // after which `..` is a name).
    let beta = ferris_idea_core::verbatim::shown(&dir.join("beta"));
    let dotted = format!("{beta}/../alpha");
    assert_eq!(
        open(all(&dir, &Right::ALL), json!({"project": dotted})).unwrap()["workspace"],
        "alpha"
    );
    // Neither: the only workspace the device may open opens; with two it must name one.
    assert_eq!(
        open(only_beta.clone(), json!({})).unwrap()["workspace"],
        "beta"
    );
    let e = open(all(&dir, &Right::ALL), json!({})).unwrap_err();
    assert_eq!(e.code, ErrorCode::Invalid);
    assert!(e.message.contains("workspace-ambiguous"), "{e}");
    let hint = e.hint.unwrap();
    assert!(hint.contains("alpha, beta"), "{hint}");
    // Unknown, outside the set, and not granted: the same words.
    let refusals = [
        open(all(&dir, &Right::ALL), json!({"workspace": "gamma"})).unwrap_err(),
        open(
            all(&dir, &Right::ALL),
            json!({"project": dir.join("elsewhere").display().to_string()}),
        )
        .unwrap_err(),
        open(only_beta.clone(), json!({"workspace": "alpha"})).unwrap_err(),
        open(only_beta.clone(), json!({"project": alpha})).unwrap_err(),
        // Disagreeing with a workspace it may not open is the same refusal, not a mismatch.
        open(
            only_beta.clone(),
            json!({"workspace": "beta", "project": alpha}),
        )
        .unwrap_err(),
    ];
    for e in &refusals {
        assert_eq!(e.code, ErrorCode::Denied, "{e}");
        assert!(e.message.contains("workspace-not-served"), "{e}");
        assert_eq!(e.message, refusals[0].message);
        assert_eq!(e.hint, refusals[0].hint);
        assert!(e.hint.as_deref().unwrap().contains("--grant-workspace"));
    }
    // Both granted but different: a mismatch.
    let e = open(
        all(&dir, &Right::ALL),
        json!({"workspace": "beta", "project": alpha}),
    )
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::Invalid);
    // A set of one opens without naming it.
    let one = WorkspaceSet::build(&[dir.join("beta")], &BackendConfig::default(), |_| {}).unwrap();
    let c = connect(&one, device("cc", &[Right::View]), Grants::Legacy);
    assert_eq!(hello(&c, json!({})).unwrap()["workspace"], "beta");
    // The refusals are in the audit with their reason, never a token.
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    assert!(
        audit.contains("\"reason\":\"workspace-not-served\""),
        "{audit}"
    );
    assert!(audit.contains("\"workspace\":\"beta\""), "{audit}");
    assert!(!audit.contains(by_id["token"].as_str().unwrap()));
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-3: a session is resumed in its own workspace and unknown in the other.
#[test]
fn a_session_is_resumed_only_in_its_workspace() {
    let dir = scratch("resume");
    let s = set(&dir);
    let peer = || device("dd", &Right::ALL);
    let c = connect(&s, peer(), all(&dir, &Right::ALL));
    let h = hello(&c, json!({"workspace": "beta"})).unwrap();
    let sid = h["session"].as_str().unwrap().to_owned();
    c.close();
    assert!(s.backend("beta").unwrap().has_session(&sid));
    assert!(!s.backend("alpha").unwrap().has_session(&sid));
    let c = connect(&s, peer(), all(&dir, &Right::ALL));
    let r = call(
        &c,
        "session.resume",
        json!({"session": sid, "token": h["token"], "last_seq": 0}),
    )
    .unwrap();
    assert_eq!(r["resumed"], true);
    assert_eq!(
        call(&c, "fs.read", json!({"path": "b.txt"})).unwrap()["text"],
        "beta"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-4: `workspace.list` lists only granted workspaces; the rights are those in both.
#[test]
fn a_device_sees_only_its_workspaces_with_the_rights_of_both() {
    let dir = scratch("list");
    let s = set(&dir);
    let grants = Grants::Only(vec![(dir.join("beta"), vec![Right::View, Right::Run])]);
    let c = connect(
        &s,
        device("ee", &[Right::View, Right::Edit, Right::Run]),
        grants,
    );
    let h = hello(&c, json!({})).unwrap();
    assert_eq!(h["workspace"], "beta");
    assert_eq!(h["rights"], json!(["view", "run"]));
    let listed = call(&c, "workspace.list", json!({})).unwrap();
    assert_eq!(
        listed["workspaces"],
        json!([{"id": "beta", "name": "beta", "current": true}])
    );
    let e = call(&c, "fs.write", json!({"path": "n.txt", "text": "x"})).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted);
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-5: a device paired before grants opens a set of one, not a set of several.
#[test]
fn devices_paired_before_grants_open_a_set_of_one_only() {
    let dir = scratch("legacy");
    let one = WorkspaceSet::build(&[dir.join("alpha")], &BackendConfig::default(), |_| {}).unwrap();
    let c = connect(
        &one,
        device("ff", &[Right::View, Right::Edit]),
        Grants::Legacy,
    );
    assert_eq!(
        hello(&c, json!({})).unwrap()["rights"],
        json!(["view", "edit"])
    );
    let s = set(&dir);
    for extra in [json!({}), json!({"workspace": "alpha"})] {
        let c = connect(&s, device("ff", &[Right::View]), Grants::Legacy);
        let e = hello(&c, extra).unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied, "{e}");
        assert!(e.hint.unwrap().contains("--grant-workspace"));
    }
    let empty = connect(&s, device("ff", &[Right::View]), Grants::Only(Vec::new()));
    assert_eq!(
        hello(&empty, json!({"workspace": "beta"}))
            .unwrap_err()
            .code,
        ErrorCode::Denied
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-6: grant removed, narrowed, widened.
#[test]
fn grant_changes_reach_live_sessions() {
    let dir = scratch("grants");
    let s = set(&dir);
    let prefix = "device:gg:";
    let rights = [Right::View, Right::Edit];
    let (window, server) = in_process();
    {
        let s = s.clone();
        let grants = all(&dir, &rights);
        std::thread::spawn(move || s.serve_device(server, device("gg", &rights), grants));
    }
    let (c, rx) = Connection::start(window);
    hello(&c, json!({"workspace": "beta"})).unwrap();
    // Widened: told, the session keeps running.
    let wider = Grants::Only(vec![(
        dir.join("beta"),
        vec![Right::View, Right::Edit, Right::Run],
    )]);
    assert!(!s.apply_device(prefix, &[Right::View, Right::Edit, Right::Run], &wider));
    let told = wait_until(Duration::from_secs(2), || {
        rx.try_iter()
            .any(|m| format!("{m:?}").contains("device.rights"))
    });
    assert!(told);
    // Narrowed: ended.
    let narrow = Grants::Only(vec![(dir.join("beta"), vec![Right::View])]);
    assert!(s.apply_device(prefix, &[Right::View, Right::Edit, Right::Run], &narrow));
    assert!(wait_until(Duration::from_secs(1), || s
        .backend("beta")
        .unwrap()
        .sessions()
        == 0));
    // Removed: a new session ends with the grant.
    let c = connect(&s, device("gg", &rights), all(&dir, &rights));
    hello(&c, json!({"workspace": "beta"})).unwrap();
    assert_eq!(s.backend("beta").unwrap().sessions(), 1);
    let gone = Grants::Only(vec![(dir.join("alpha"), vec![Right::View])]);
    assert!(s.apply_device(prefix, &rights, &gone));
    assert!(wait_until(Duration::from_secs(1), || s
        .backend("beta")
        .unwrap()
        .sessions()
        == 0));
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    let ended: Vec<&str> = audit
        .lines()
        .filter(|l| l.contains("\"session.end\""))
        .collect();
    assert!(
        ended
            .iter()
            .any(|l| l.contains("rights-reduced") && l.contains("\"workspace\":\"beta\"")),
        "{audit}"
    );
    assert!(
        ended
            .iter()
            .any(|l| l.contains(GRANT_REMOVED) && l.contains("\"workspace\":\"beta\"")),
        "{audit}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// AK-7: refusals at the start and ids.
#[test]
fn a_set_refuses_bad_folder_lists_and_names_ids() {
    let dir = scratch("build");
    std::fs::create_dir_all(dir.join("alpha/inner")).unwrap();
    std::fs::create_dir_all(dir.join("other/Alpha")).unwrap();
    let base = BackendConfig::default();
    let refused = |folders: &[PathBuf]| WorkspaceSet::build(folders, &base, |_| {}).err().unwrap();
    let missing = refused(&[dir.join("alpha"), dir.join("nope")]);
    assert!(missing.contains("nope"), "{missing}");
    let file = refused(&[dir.join("alpha/secret.txt")]);
    assert!(file.contains("not a folder"), "{file}");
    let twice = refused(&[dir.join("alpha"), dir.join("beta/../alpha")]);
    assert!(twice.contains("twice"), "{twice}");
    let nested = refused(&[dir.join("alpha"), dir.join("alpha/inner")]);
    assert!(
        nested.contains("nested") && nested.contains("inner"),
        "{nested}"
    );
    let many: Vec<PathBuf> = (0..=MAX_WORKSPACES)
        .map(|i| {
            let p = dir.join(format!("many/{i}"));
            std::fs::create_dir_all(&p).unwrap();
            p
        })
        .collect();
    assert!(refused(&many).contains("at most 16"));
    let s =
        WorkspaceSet::build(&[dir.join("alpha"), dir.join("other/Alpha")], &base, |_| {}).unwrap();
    let ids: Vec<String> = s.workspaces().into_iter().map(|w| w.id).collect();
    assert_eq!(ids, ["alpha", "alpha-2"]);
    assert_eq!(
        workspace_ids(&[Path::new("/x/My Project!"), Path::new("/")]),
        ["my-project-", "workspace"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-0364 v2 AK-9: the owner's connection (`serve --stdio` with several folders) chooses any
/// workspace of the set by id or path and has every right there; a folder outside the set is not
/// served, and a hello naming none is ambiguous.
#[test]
fn the_owner_opens_any_workspace_of_the_set_and_nothing_else() {
    let dir = scratch("owner");
    let s = set(&dir);
    let owner = |s: &WorkspaceSet| {
        let (window, server) = in_process();
        let s = s.clone();
        std::thread::spawn(move || s.serve_owner(server));
        Connection::start(window).0
    };
    let a = owner(&s);
    assert_eq!(
        hello(&a, json!({"workspace": "alpha"})).unwrap()["workspace"],
        "alpha"
    );
    call(&a, "fs.write", json!({"path": "w.txt", "text": "x"})).unwrap();
    let b = owner(&s);
    let path = dir.join("beta").display().to_string();
    assert_eq!(
        hello(&b, json!({"project": path})).unwrap()["workspace"],
        "beta"
    );
    let listed = call(&b, "workspace.list", json!({})).unwrap();
    assert_eq!(
        listed["workspaces"].as_array().unwrap().len(),
        2,
        "{listed}"
    );
    std::fs::create_dir_all(dir.join("outside")).unwrap();
    let outside = dir.join("outside").display().to_string();
    let e = hello(&owner(&s), json!({"project": outside})).unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied, "{e}");
    assert!(e.message.contains("workspace-not-served"), "{e}");
    let e = hello(&owner(&s), json!({})).unwrap_err();
    assert_eq!(e.code, ErrorCode::Invalid, "{e}");
    assert!(e.message.contains("workspace-ambiguous"), "{e}");
    assert_eq!(s.sessions(), 2);
}

/// A connection that keeps its notifications.
fn connect_inbox(
    set: &WorkspaceSet,
    peer: Peer,
    grants: Grants,
) -> (
    Connection,
    std::sync::mpsc::Receiver<ferris_idea_session::Inbound>,
) {
    let (window, server) = in_process();
    let set = set.clone();
    std::thread::spawn(move || set.serve_device(server, peer, grants));
    Connection::start(window)
}

fn told_changed(inbox: &std::sync::mpsc::Receiver<ferris_idea_session::Inbound>) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(2) {
        match inbox.recv_timeout(Duration::from_millis(50)) {
            Ok(ferris_idea_session::Inbound::Notification { method, .. })
                if method == "workspace.changed" =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// SPEC-0364 v2 AK-11, AK-12: workspaces added and removed while the set is served; grants apply
/// at once, devices without a grant list fail closed, `workspace.changed` reaches only the
/// sessions whose list changes, and no session method changes the set.
#[test]
fn workspaces_are_added_and_removed_while_served() {
    let dir = scratch("runtime");
    let base = BackendConfig {
        state_dir: Some(dir.join("state")),
        peer: "test:host".into(),
        ..BackendConfig::default()
    };
    let s = WorkspaceSet::build(&[dir.join("alpha")], &base, |_| {}).unwrap();
    // A device granted both, one granted alpha only, one paired before grants existed.
    let (both, both_inbox) = connect_inbox(&s, device("aa", &Right::ALL), all(&dir, &Right::ALL));
    hello(&both, json!({})).unwrap();
    let alpha_only = Grants::Only(vec![(dir.join("alpha"), vec![Right::View])]);
    let (only, only_inbox) = connect_inbox(&s, device("bb", &[Right::View]), alpha_only);
    hello(&only, json!({})).unwrap();
    let legacy = connect(&s, device("cc", &Right::ALL), Grants::Legacy);
    hello(&legacy, json!({})).unwrap();
    call(&legacy, "fs.read", json!({"path": "secret.txt"})).unwrap();
    // No session changes the set.
    for method in ["workspace.add", "workspace.remove"] {
        let e = call(&both, method, json!({"path": dir.join("beta")})).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound, "{method}: {e}");
    }

    assert_eq!(s.add(&dir.join("beta")).unwrap(), "beta");
    assert!(told_changed(&both_inbox), "the device granted beta is told");
    assert!(
        !told_changed(&only_inbox),
        "a device without beta hears nothing"
    );
    assert!(
        wait_until(Duration::from_secs(1), || call(
            &legacy,
            "fs.list",
            json!({"path": ""})
        )
        .is_err()),
        "a device without a grant list loses its workspace when a set of one grows"
    );
    call(&both, "fs.read", json!({"path": "secret.txt"})).unwrap();
    let in_beta = connect(&s, device("aa", &Right::ALL), all(&dir, &Right::ALL));
    assert_eq!(
        hello(&in_beta, json!({"workspace": "beta"})).unwrap()["workspace"],
        "beta"
    );

    // Refused, naming the folder: missing, a file, served already, nested either way, a 17th.
    std::fs::create_dir_all(dir.join("alpha/inner")).unwrap();
    for (folder, words) in [
        (dir.join("missing"), "missing"),
        (dir.join("alpha/secret.txt"), "not a folder"),
        (dir.join("alpha"), "served already"),
        (dir.join("alpha/inner"), "nested"),
        (dir.clone(), "nested"),
    ] {
        let e = s.add(&folder).unwrap_err();
        assert!(
            e.contains(&folder.display().to_string()) && (words == "missing" || e.contains(words)),
            "{e}"
        );
    }
    for i in 2..MAX_WORKSPACES {
        std::fs::create_dir_all(dir.join(format!("more/w{i}"))).unwrap();
        s.add(&dir.join(format!("more/w{i}"))).unwrap();
    }
    std::fs::create_dir_all(dir.join("more/last")).unwrap();
    assert!(
        s.add(&dir.join("more/last"))
            .unwrap_err()
            .contains("at most")
    );
    for i in 2..MAX_WORKSPACES {
        s.remove(&format!("w{i}")).unwrap();
    }
    let _ = (both_inbox.try_iter().count(), only_inbox.try_iter().count());

    call(&in_beta, "fs.read", json!({"path": "b.txt"})).unwrap();
    // Removing beta ends its sessions; alpha's go on and the granted device is told.
    assert_eq!(
        s.remove(&dir.join("beta").display().to_string()).unwrap(),
        "beta"
    );
    assert!(wait_until(Duration::from_secs(1), || call(
        &in_beta,
        "fs.list",
        json!({"path": ""})
    )
    .is_err()));
    assert!(told_changed(&both_inbox));
    call(&both, "fs.read", json!({"path": "secret.txt"})).unwrap();
    assert!(s.remove("alpha").unwrap_err().contains("last workspace"));
    let audit = std::fs::read_to_string(dir.join("state/remote/audit.jsonl")).unwrap();
    assert!(
        audit.contains("workspace.remove") && audit.contains(REMOVED),
        "{audit}"
    );
    assert!(audit.contains(GRANT_REMOVED), "{audit}");
    // Adding beta again opens it to the device whose grant stayed.
    s.add(&dir.join("beta")).unwrap();
    let again = connect(&s, device("aa", &Right::ALL), all(&dir, &Right::ALL));
    hello(&again, json!({"workspace": "beta"})).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
