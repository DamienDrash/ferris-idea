//! `SPEC-0386` AK-22 and AK-24 (behaviours 46, 50, 51, 58, 61, 74): what `selfhost` serves when its
//! people may run something. Every program runs in the project's workspace, on the fake engine; the
//! server's process starts none, not even when no workspace can run.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::workspaces::rights;
use ferris_idea_session::audit_sink::{AuditLine, AuditSink};
use ferris_idea_session::{
    BackendConfig, ClientSession, ErrorCode, Grants, Peer, Right, RpcError, WorkspaceSet,
    in_process,
};
use serde_json::{Value, json};

use crate::workspace_start::{Setup, WAIT, gateway, selfhost_of, setup};

/// A session of `role` over the served set, as a connection of the endpoint opens it.
pub(crate) fn session(set: &WorkspaceSet, folder: &Path, name: &str, role: Role) -> ClientSession {
    let (window, server) = in_process();
    let peer = Peer {
        name: format!("device:{name}:{name}"),
        rights: rights(role),
    };
    let set = set.clone();
    std::thread::spawn(move || set.serve_device(server, peer, Grants::All));
    ClientSession::open(window, &folder.display().to_string(), "t", "h", None).unwrap()
}

pub(crate) fn serve(s: &Setup, folder: &Path) -> WorkspaceSet {
    let base = BackendConfig::default();
    s.server.serve(&[folder.to_owned()], &base).unwrap()
}

pub(crate) fn refused(s: &ClientSession, method: &str, params: Value) -> RpcError {
    match s.call(method, params) {
        Err(e) => e,
        Ok(v) => panic!("{method} answered {v}"),
    }
}

/// Answers `true` in a process that runs the test `name` and nothing else, so that every child of it
/// comes from the server under test or from what the test itself starts. Called first, it runs the
/// test there, fails with it and answers `false`: beside other tests, which start servers and
/// programs of their own, nobody can say whose child a process is.
fn in_own_process(name: &str) -> bool {
    const OWN: &str = "FERRIS_IDEA_TEST_SERVED_ALONE";
    if std::env::var(OWN).is_ok_and(|v| v == name) {
        return true;
    }
    let out = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(OWN, name)
        .output()
        .unwrap();
    let (said, why) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{name} alone: {}\n{said}\n{why}",
        out.status
    );
    false
}

/// The children of this process, ended ones nobody waited for too, without `ps` itself and what the
/// fake engine started: a real engine's programs are its own. Told apart by process id, since a
/// process that starts or ends has no command line to know it by. `ps` by its full path: macOS tries
/// every folder of `PATH` with a process of its own, and the list sometimes held such a try.
fn children(s: &Setup) -> Vec<String> {
    let ps = Command::new("/bin/ps")
        .args(["-axww", "-o", "pid=,ppid=,command="])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (me, own) = (std::process::id(), ps.id());
    let out = ps.wait_with_output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let engine = s.engine.started_locally();
    let id = |l: &str, n: usize| l.split_whitespace().nth(n).and_then(|w| w.parse().ok());
    assert!(text.lines().any(|l| id(l, 0) == Some(me)), "{text}");
    text.lines()
        .filter(|l| id(l, 1) == Some(me))
        .filter(|l| id(l, 0).is_none_or(|p: u32| p != own && !engine.contains(&p)))
        .map(str::to_owned)
        .collect()
}

/// Behaviour 50 and 10b: without a role that runs something nobody could start a workspace, and the
/// server then only reads; no role gets more than the room's own table says.
#[test]
fn the_highest_role_decides_how_a_server_serves() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = selfhost_of(dir.path(), "");
    for (role, runs) in [
        (Role::Viewer, false),
        (Role::Editor, false),
        (Role::Runner, true),
        (Role::Admin, true),
    ] {
        config.max_role = role;
        assert_eq!(config.starts_workspaces(), runs, "{role:?}");
        assert_eq!(rights(role).contains(&Right::Run), runs, "{role:?}");
    }
    assert_eq!(rights(Role::Viewer), [Right::View]);
    assert!(!rights(Role::Runner).contains(&Right::Push));
}

/// AK-24, then AK-22's terminal: with a stopped workspace people read and nobody but a runner starts
/// it; then the terminal's program is a child of the inner backend and not of the server.
#[test]
fn programs_run_in_the_workspace_and_reading_needs_none() {
    if !in_own_process("workspace_served::programs_run_in_the_workspace_and_reading_needs_none") {
        return;
    }
    let s = setup(&gateway(), None);
    let folder = s
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("data/projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    let set = serve(&s, &folder);
    let mut viewer = session(&set, &folder, "v", Role::Viewer);
    let editor = session(&set, &folder, "e", Role::Editor);
    let runner = session(&set, &folder, "r", Role::Runner);

    assert_eq!(viewer.open_doc("a.c").unwrap().text(), "int one;\n");
    let files = viewer.call("fs.list", json!({})).unwrap();
    assert!(files.to_string().contains("a.c"), "{files}");
    let found = viewer.call("search.text", json!({"query": "one"})).unwrap();
    assert_eq!(found["matches"], 1, "{found}");
    let at = json!({"doc": "a.c", "line": 0, "character": 4});
    for (who, method, params) in [
        (&viewer, "git.status", json!({})),
        (&viewer, "lsp.hover", at),
        (&viewer, "run.list", json!({})),
    ] {
        let e = refused(who, method, params);
        assert_eq!(e.code, ErrorCode::Unavailable, "{method}: {e}");
        assert!(e.message.contains("workspace-stopped"), "{method}: {e}");
    }
    for who in [&viewer, &editor] {
        assert_eq!(
            refused(who, "term.open", json!({})).code,
            ErrorCode::NotGranted
        );
    }
    let commit = json!({"message": "m", "paths": ["a.c"]});
    assert_eq!(
        refused(&editor, "git.commit", commit).code,
        ErrorCode::NotGranted
    );
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(s.project.state(), State::Stopped);
    assert!(s.engine.created().is_empty());
    assert_eq!(children(&s), Vec::<String>::new());

    // A runner's terminal starts it; the request is sent again once it runs.
    let since = Instant::now();
    loop {
        let e = refused(&runner, "term.open", json!({}));
        assert_eq!(e.code, ErrorCode::Unavailable, "{e}");
        if e.message == "workspace-starting" {
            break;
        }
        assert!(
            e.message.contains("clearing away") && since.elapsed() < WAIT,
            "{e}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    s.until("running", |s| *s == State::Running);
    let term = runner.call("term.open", json!({})).unwrap();
    assert_eq!(term["cwd"], ".", "{term}");
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    let conn = runner.connection().unwrap();
    conn.open_sending(stream);
    let line = "echo $PPID > parent.new && mv parent.new parent\n";
    conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    let parent = loop {
        if let Ok(p) = std::fs::read_to_string(folder.join("parent")) {
            break p.trim().to_owned();
        }
        assert!(since.elapsed() < WAIT, "the terminal did not run");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(s.backend_pids().contains(&parent), "{parent}");
    assert_eq!(children(&s), Vec::<String>::new());
    // The viewer sees that a workspace runs, and still starts nothing of its own.
    assert!(viewer.call("run.list", json!({})).is_ok());
    assert!(
        s.project
            .stop_for("device:r", &rights(Role::Runner))
            .unwrap()
    );
    s.until("stopped", |s| *s == State::Stopped);
    s.nothing_left();
}

/// Behaviour 48: the server searches a project itself only when none of its programs can run. While its
/// workspace starts, with the project's own commands, and while the engine still has its container,
/// a search is refused; a running workspace searches itself.
#[test]
fn a_search_in_the_server_waits_until_no_program_of_the_project_can_run() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    // The project's own command: it goes on until the test lets it.
    let wait = folder.join("wait.sh");
    let line = "#!/bin/sh\ntouch \"$0.runs\"; until [ -e \"$0.go\" ]; do sleep 0.05; done\n";
    std::fs::write(&wait, line).unwrap();
    crate::operations_cli::mode(&wait, 0o755);
    let file = folder.join(".devcontainer/devcontainer.json");
    let mut plan: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    plan["postCreateCommand"] = json!([wait.display().to_string()]);
    std::fs::write(&file, plan.to_string()).unwrap();

    let set = serve(&s, &folder);
    let viewer = session(&set, &folder, "v", Role::Viewer);
    let one = json!({"query": "int one"});
    let methods = [
        "search.text",
        "search.excerpt",
        "search.files",
        "search.everywhere",
    ];
    let all_refused = |why: &str| {
        for method in methods {
            let params = match method {
                "search.excerpt" => json!({"path": "a.c"}),
                _ => one.clone(),
            };
            let e = refused(&viewer, method, params);
            assert_eq!(e.code, ErrorCode::Unavailable, "{method}: {e}");
            assert!(e.message.contains(why), "{method}: {e}");
        }
    };
    let found = |v: Value| assert_eq!(v["matches"], 1, "{v}");
    found(viewer.call("search.text", one.clone()).unwrap());

    assert_eq!(s.ask(&rights(Role::Runner)), "workspace-starting");
    s.until("at the project's command", |_| {
        folder.join("wait.sh.runs").exists()
    });
    assert_eq!(s.project.state(), State::Starting);
    all_refused("workspace-starting");
    std::fs::write(folder.join("wait.sh.go"), "").unwrap();
    s.until("running", |s| *s == State::Running);
    found(viewer.call("search.text", one.clone()).unwrap());

    // The engine does not remove it: it may still run.
    s.engine.go_away();
    assert!(
        s.project
            .stop_for("device:r", &rights(Role::Runner))
            .unwrap()
    );
    s.until("not removed", |s| matches!(s, State::Failed(_)));
    all_refused("workspace-failed");
    s.engine.come_back().unwrap();
    s.until("gone", |_| !s.list().contains("shop"));
    found(viewer.call("search.text", one).unwrap());
}

/// Behaviours 46 and 74: a silent engine refuses with its reason, and no function falls back into the
/// server; a folder from outside the server's projects gets no workspace at all.
#[test]
fn without_an_engine_programs_stay_refused_with_the_reason() {
    if !in_own_process("workspace_served::without_an_engine_programs_stay_refused_with_the_reason")
    {
        return;
    }
    let s = setup(&gateway(), None);
    s.engine.go_away();
    let folder = s
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("data/projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    let set = serve(&s, &folder);
    let mut runner = session(&set, &folder, "r", Role::Admin);
    assert_eq!(runner.open_doc("a.c").unwrap().text(), "int one;\n");
    for method in ["term.open", "run.start", "dap.start"] {
        let e = refused(&runner, method, json!({}));
        assert_eq!(e.code, ErrorCode::Unavailable, "{method}: {e}");
        assert!(e.message.contains("does not answer"), "{method}: {e}");
        let shown = folder.parent().unwrap().display().to_string();
        assert!(!e.message.contains(&shown), "{e}");
    }
    let e = refused(&runner, "git.status", json!({}));
    assert!(e.message.contains("workspace-stopped"), "{e}");
    assert_eq!(children(&s), Vec::<String>::new());
    assert!(s.said("refused: the engine"));

    let elsewhere = s.dir.path().canonicalize().unwrap().join("other/shop");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let set = serve(&s, &elsewhere);
    let admin = session(&set, &elsewhere, "r", Role::Admin);
    let e = refused(&admin, "term.open", json!({}));
    assert!(e.message.contains("runs no programs"), "{e}");
}

/// AK-24 v3.18, behaviour 63: in a running workspace an editor changes the project's files and runs
/// nothing: no method that writes with Git, and no file that decides what Git starts. Someone who may run
/// code has both, and what an editor could not plant does not run then.
#[test]
fn an_editor_runs_nothing_in_a_running_workspace_and_plants_nothing() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    let git = |args: &[&str]| {
        let mut git = Command::new("git");
        git.args(["-c", "user.name=a", "-c", "user.email=a@example.org"]);
        let out = git.args(args).current_dir(&folder).output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    git(&["add", "a.c"]);
    git(&["commit", "-q", "-m", "first"]);
    git(&["config", "core.hooksPath", "tools/hooks"]);
    git(&["config", "user.name", "r"]);
    git(&["config", "user.email", "r@example.org"]);
    std::fs::create_dir_all(folder.join("tools/hooks")).unwrap();
    std::os::unix::fs::symlink(".git", folder.join("link")).unwrap();
    let set = serve(&s, &folder);
    let mut editor = session(&set, &folder, "e", Role::Editor);
    let runner = session(&set, &folder, "r", Role::Runner);
    s.run();

    // An ordinary change is an editor's, and reading Git too.
    let write = |path: &str, text: &str| json!({"path": path, "text": text});
    editor.call("fs.write", write("a.c", "int two;\n")).unwrap();
    let status = editor.call("git.status", json!({})).unwrap();
    assert!(status.to_string().contains("a.c"), "{status}");
    let head = git(&["rev-parse", "HEAD"]);
    for (method, params) in [
        ("git.commit", json!({"message": "m", "paths": ["a.c"]})),
        ("git.create_branch", json!({"name": "b"})),
        ("git.rollback", json!({"paths": ["a.c"]})),
        ("git.stash_push", json!({"message": "m"})),
    ] {
        let e = refused(&editor, method, params);
        assert_eq!(e.code, ErrorCode::NotGranted, "{method}: {e}");
    }
    assert_eq!(git(&["rev-parse", "HEAD"]), head);

    let hook = "#!/bin/sh\ntouch planted\n";
    for path in [
        ".git/hooks/pre-commit",
        ".GIT/hooks/pre-commit",
        "link/hooks/pre-commit",
        ".git/config",
        "tools/hooks/pre-commit",
        "sub/.git",
        "HEAD",
    ] {
        let e = refused(&editor, "fs.write", write(path, hook));
        assert_eq!(e.code, ErrorCode::NotGranted, "{path}: {e}");
        let made = json!({"path": path, "kind": "file"});
        assert!(editor.call("fs.create", made).is_err(), "{path}");
    }
    editor.call("fs.write", write("mine", hook)).unwrap();
    for (from, to) in [
        ("mine", ".git/hooks/pre-commit"),
        ("mine", "tools/hooks/pre-commit"),
        ("tools", "old"),
        ("link", "other"),
        (".git/config", "mine2"),
    ] {
        let e = refused(&editor, "fs.rename", json!({"from": from, "to": to}));
        assert_eq!(e.code, ErrorCode::NotGranted, "{from}: {e}");
    }
    for path in [".git", "tools", "tools/hooks"] {
        let e = refused(
            &editor,
            "fs.delete",
            json!({"path": path, "recursive": true}),
        );
        assert_eq!(e.code, ErrorCode::NotGranted, "{path}: {e}");
    }
    editor.open_doc(".git/config").unwrap();
    let info = json!({"doc": ".git/config", "base": 1, "cseq": 1,
        "ops": [{"at": 0, "insert": "[core]\n\tfsmonitor = ./mine\n"}]});
    let e = refused(&editor, "doc.edit", info);
    assert_eq!(e.code, ErrorCode::NotGranted, "{e}");

    let done = runner.call("git.commit", json!({"message": "m", "paths": ["a.c"]}));
    assert!(done.is_ok(), "{done:?}");
    assert_ne!(git(&["rev-parse", "HEAD"]), head);
    assert!(!folder.join("planted").exists());
    runner
        .call("fs.write", write("tools/hooks/x", hook))
        .unwrap();
}

/// A log that takes no record, as one on a full disk.
struct Full;

impl AuditSink for Full {
    fn record(&self, _: &AuditLine<'_>) -> bool {
        false
    }
}

/// AK-29 v3.18, behaviour 73: what cannot be recorded does not run, neither here nor in a workspace;
/// looking still works.
#[test]
fn a_request_that_cannot_be_recorded_does_not_run() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    std::fs::write(folder.join("a.c"), "int one;\n").unwrap();
    let base = BackendConfig {
        audit: Some(std::sync::Arc::new(Full)),
        ..BackendConfig::default()
    };
    let set = s
        .server
        .serve(std::slice::from_ref(&folder), &base)
        .unwrap();
    let mut runner = session(&set, &folder, "r", Role::Runner);
    runner.open_doc("a.c").unwrap();
    let edit = json!({"doc": "a.c", "base": 1, "cseq": 1,
        "ops": [{"at": 0, "insert": "x"}]});
    for (method, params) in [
        ("fs.write", json!({"path": "b.c", "text": "x"})),
        ("fs.delete", json!({"path": "a.c"})),
        ("doc.edit", edit.clone()),
        ("doc.edit", edit),
        ("term.open", json!({})),
    ] {
        let e = refused(&runner, method, params);
        assert_eq!(e.code, ErrorCode::Unavailable, "{method}: {e}");
        assert!(e.message.contains("takes no record"), "{method}: {e}");
    }
    assert!(folder.join("a.c").exists() && !folder.join("b.c").exists());
    let now = runner.call("doc.snapshot", json!({"doc": "a.c"})).unwrap();
    assert_eq!(now["text"], "int one;\n", "{now}");
    assert_eq!(s.project.state(), State::Stopped);
    assert!(s.engine.created().is_empty());
}
