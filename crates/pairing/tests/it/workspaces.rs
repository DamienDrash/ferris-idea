//! `SPEC-0364` AK-8 (listener part), AK-4, AK-6 end to end: one pairing listener serves two
//! folders as separate workspaces; a device opens only those it was granted, over one port, and a
//! grant change reaches its live session within a second.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{
    Console, Limits, ListenOptions, Side, Store, Timing, connect_known, fingerprint, listen,
    start_pairing,
};
use ferris_idea_session::{BackendConfig, Connection, ErrorCode, Right, WorkspaceSet};
use serde_json::{Value, json};

struct Answers {
    workspaces: Vec<String>,
    lines: Mutex<Vec<String>>,
}

impl Console for Answers {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        vec![Right::View, Right::Edit]
    }
    fn workspaces(&self, _: &str, offered: &[String]) -> Vec<String> {
        assert_eq!(offered, ["alpha", "beta"]);
        self.workspaces.clone()
    }
}

fn hello(c: &Connection, extra: Value) -> Result<Value, ferris_idea_session::RpcError> {
    let mut p =
        json!({"protocol": "idecraft-session", "majors": [1], "build": "t", "client": "phone"});
    p.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    c.call("session.hello", p, Duration::from_secs(5))
}

fn wait(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

#[test]
fn one_listener_serves_two_workspaces_each_only_as_granted() {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = t.path().canonicalize().unwrap();
    for ws in ["alpha", "beta"] {
        std::fs::create_dir(root.join(ws)).unwrap();
        std::fs::write(root.join(ws).join("f.txt"), ws).unwrap();
    }
    let state = root.join("state");
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let serve_store = || Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let set = WorkspaceSet::build(
        &[root.join("alpha"), root.join("beta")],
        &BackendConfig {
            state_dir: Some(state.clone()),
            peer: "listener".into(),
            ..BackendConfig::default()
        },
        |_| {},
    )
    .unwrap();
    let console = Arc::new(Answers {
        workspaces: vec!["beta".into()],
        lines: Mutex::default(),
    });
    let running = listen(
        ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            qr: false,
            new_device: false,
            timing: Timing::default(),
            limits: Limits::default(),
        },
        serve_store(),
        set.clone(),
        console.clone(),
    )
    .unwrap();
    let addr = running.addr.to_string();
    let code = {
        let lines = console.lines.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(" code ")).unwrap().clone();
        line.rsplit(" code ")
            .next()
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_owned()
    };
    let wt = tempfile::tempdir().unwrap();
    std::fs::set_permissions(wt.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let window = Store::open_file(Side::Window, &wt.path().join("remote")).unwrap();
    let id = window.identity().unwrap();
    start_pairing(&addr, &code, &id, "phone")
        .unwrap()
        .confirm(&window)
        .unwrap();
    let fp = fingerprint(&id.public);
    // The pairing granted beta only, without narrowing the device's rights.
    let device = serve_store().devices().unwrap().pop().unwrap();
    let grants = device.workspaces.unwrap();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].folder, root.join("beta").display().to_string());
    assert!(
        console
            .lines
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("may open the workspaces beta"))
    );

    let connect = || Connection::start(connect_known(&addr, &window, &id, "phone").unwrap()).0;
    // Beta opens without naming it (the only granted one); alpha is refused, by id and by path.
    let beta = connect();
    let h = hello(&beta, json!({})).unwrap();
    assert_eq!(h["workspace"], "beta");
    assert_eq!(h["rights"], json!(["view", "edit"]));
    for extra in [
        json!({"workspace": "alpha"}),
        json!({"project": root.join("alpha").display().to_string()}),
    ] {
        let e = hello(&connect(), extra).unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert!(e.message.contains("workspace-not-served"), "{e}");
    }
    // Granted alpha with `view`: both open over the same port, alpha read-only.
    assert!(
        serve_store()
            .grant_workspace(
                &fp,
                &root.join("alpha").display().to_string(),
                &["view".into()]
            )
            .unwrap()
    );
    let alpha = connect();
    let h = hello(&alpha, json!({"workspace": "alpha"})).unwrap();
    assert_eq!(h["rights"], json!(["view"]));
    assert_eq!(
        alpha
            .call("fs.read", json!({"path": "f.txt"}), Duration::from_secs(5))
            .unwrap()["text"],
        "alpha"
    );
    let listed = beta
        .call("workspace.list", json!({}), Duration::from_secs(5))
        .unwrap();
    assert_eq!(listed["workspaces"].as_array().unwrap().len(), 2);
    // Beta's grant removed: its session ends within a second, alpha's keeps running.
    assert!(
        serve_store()
            .revoke_workspace(&fp, &root.join("beta").display().to_string())
            .unwrap()
    );
    let beta_backend = set.backend("beta").unwrap();
    assert!(wait(Duration::from_secs(1), || beta_backend.sessions() == 0));
    let audit = std::fs::read_to_string(state.join("remote/audit.jsonl")).unwrap();
    assert!(
        audit
            .lines()
            .any(|l| l.contains("workspace-grant-removed") && l.contains("\"workspace\":\"beta\"")),
        "{audit}"
    );
    assert_eq!(set.backend("alpha").unwrap().sessions(), 1);
    assert!(
        alpha
            .call("fs.read", json!({"path": "f.txt"}), Duration::from_secs(5))
            .is_ok()
    );
    running.stop();
}
