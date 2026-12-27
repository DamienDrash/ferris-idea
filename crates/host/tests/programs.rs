//! SPEC-0318 AK-27 and AK-28, SPEC-0386 AK-32: which functions of the host can start a program,
//! shown with a project whose Git configuration names programs and with language servers that leave
//! a mark when they start. A test binary of its own, because the language server pool and the
//! search path are per process: each test runs itself again with its own `PATH`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, ErrorCode, Right, Transport, in_process, room,
};
use serde_json::{Value, json};

/// Set in the child: the scratch folder with `bin`, `p` and `ran`.
const CHILD: &str = "FERRIS_IDEA_TEST_PROGRAMS_DIR";

fn program(path: &Path, script: &str) {
    std::fs::write(path, script).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.org"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository with one commit whose own configuration names a program wherever Git takes one.
fn hostile_repository(dir: &Path, marks: &Path, name: &str) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.c"), "int one;\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "first"]);
    let mark = |what: &str| {
        let file = marks.parent().unwrap().join(format!("{name}-{what}.sh"));
        let to = marks.join(format!("{name}-{what}"));
        program(&file, &format!("#!/bin/sh\n: > '{}'\ncat\n", to.display()));
        file.display().to_string()
    };
    for (key, what) in [
        ("filter.trap.clean", "clean"),
        ("filter.trap.smudge", "smudge"),
        ("diff.trap.textconv", "textconv"),
        ("diff.trap.command", "diff-command"),
        ("diff.external", "diff-external"),
        ("core.fsmonitor", "fsmonitor"),
        ("core.pager", "pager"),
        ("core.sshCommand", "ssh"),
        ("gpg.program", "gpg"),
    ] {
        git(dir, &["config", key, &mark(what)]);
    }
    git(dir, &["config", "log.showSignature", "true"]);
    let hooks = dir.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    for hook in ["post-index-change", "reference-transaction", "pre-commit"] {
        std::fs::copy(mark(&format!("hook-{hook}")), hooks.join(hook)).unwrap();
    }
    std::fs::create_dir_all(dir.join(".git/info")).unwrap();
    std::fs::write(
        dir.join(".git/info/attributes"),
        "* filter=trap diff=trap\n",
    )
    .unwrap();
    // The same size at another time: only the content tells whether the file changed.
    std::fs::write(dir.join("a.c"), "int two;\n").unwrap();
}

/// Runs the test `name` again in a process of its own whose `PATH` starts with a folder of test
/// programs; `None` in the parent once the child has passed.
fn child(name: &str) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(CHILD) {
        return Some(dir.into());
    }
    let dir = std::env::temp_dir().join(format!("idc-programs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("ran")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let (p, ran) = (dir.join("p"), dir.join("ran"));
    hostile_repository(&p, &ran, "project");
    // A submodule has a configuration of its own.
    hostile_repository(&p.join("sub"), &ran, "submodule");
    std::fs::write(
        p.join(".gitmodules"),
        "[submodule \"sub\"]\n\tpath = sub\n\turl = ../sub\n",
    )
    .unwrap();
    let head = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(p.join("sub"))
        .output()
        .unwrap();
    let head = String::from_utf8(head.stdout).unwrap();
    let entry = format!("160000,{},sub", head.trim());
    git(&p, &["update-index", "--add", "--cacheinfo", &entry]);
    program(
        &dir.join("bin/clangd"),
        &format!(
            "#!/bin/sh\necho start >> '{0}/ran/clangd'\n[ -f '{0}/server.py' ] || exit 1\n\
             exec python3 '{0}/server.py'\n",
            dir.display()
        ),
    );
    clear(&dir);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs = vec![dir.join("bin")];
    dirs.extend(std::env::split_paths(&path));
    let out = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env(CHILD, &dir)
        .env("PATH", std::env::join_paths(dirs).unwrap())
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    None
}

/// The programs that ran since [`clear`].
fn ran(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.join("ran"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn clear(dir: &Path) {
    for name in ran(dir) {
        std::fs::remove_file(dir.join("ran").join(name)).unwrap();
    }
}

fn backend(dir: &Path, rights: &[Right]) -> Backend {
    Backend::new(BackendConfig {
        state_dir: Some(dir.join("state")),
        rights: rights.to_vec(),
        ..BackendConfig::default()
    })
}

fn open(backend: &Backend, dir: &Path) -> ClientSession {
    let (window, server): (Transport, Transport) = in_process();
    let b = backend.clone();
    std::thread::spawn(move || b.serve(server));
    let root = dir.join("p").display().to_string();
    ClientSession::open(window, &root, "test", "testhost", None).unwrap()
}

fn call(s: &ClientSession, method: &str) -> Result<Value, ferris_idea_session::RpcError> {
    s.call_within(method, parameters(), Duration::from_secs(60))
}

/// Parameters every reading function understands.
fn parameters() -> Value {
    json!({
        "path": "a.c", "doc": "a.c", "line": 0, "character": 4, "id": "HEAD", "onto": "HEAD",
        "index": 0, "query": "one", "new_name": "three", "title": "x", "ids": [], "paths": ["a.c"],
        "session": "none", "run": "none", "term": "none",
        "range": {"start_line": 0, "start_character": 0, "end_line": 0, "end_character": 3},
    })
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !done() {
        assert!(t0.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// SPEC-0318 AK-27: a session that may view, or view and edit, starts nothing on a trusted
/// project: not by opening a document and not with any method it may call.
#[test]
fn a_session_without_a_right_that_runs_something_starts_no_program() {
    let Some(dir) = child("a_session_without_a_right_that_runs_something_starts_no_program") else {
        return;
    };
    for rights in [&[Right::View][..], &[Right::View, Right::Edit]] {
        let b = backend(&dir, rights);
        ferris_idea_host::bind(&b, HostOptions::default());
        let mut s = open(&b, &dir);
        s.open_doc("a.c").unwrap();
        // Longer than the documents take to reach their servers.
        std::thread::sleep(Duration::from_secs(1));
        let mut by = Vec::new();
        if !ran(&dir).is_empty() {
            by.push(("doc.open".to_owned(), ran(&dir)));
            clear(&dir);
        }
        for method in b.method_names() {
            let answer = call(&s, &method);
            if let Err(e) = answer {
                assert_ne!(e.code, ErrorCode::Invalid, "{method} was not tried: {e}");
            }
            if !ran(&dir).is_empty() {
                by.push((method, ran(&dir)));
                clear(&dir);
            }
        }
        assert!(by.is_empty(), "{rights:?} started programs: {by:#?}");
        let status = call(&s, "git.status").unwrap();
        assert_eq!(status["files"][1]["path"], "a.c", "{status}");
        assert_eq!(status["files"][1]["unstaged"], "modified", "{status}");
    }
    // The traps work: the same calls with every right run them.
    let b = backend(&dir, &Right::ALL);
    ferris_idea_host::bind(&b, HostOptions::default());
    let mut s = open(&b, &dir);
    s.open_doc("a.c").unwrap();
    until("the language server's mark", || {
        ran(&dir).contains(&"clangd".to_owned())
    });
    call(&s, "git.status").unwrap();
    assert!(ran(&dir).contains(&"project-clean".to_owned()));
}

/// A language server that answers a hover and nothing else.
const SERVER: &str = r#"import json, sys
i, o = sys.stdin.buffer, sys.stdout.buffer
while True:
    n = 0
    while True:
        line = i.readline()
        if not line:
            sys.exit()
        if line == b"\r\n":
            break
        if line.lower().startswith(b"content-length:"):
            n = int(line.split(b":")[1])
    m = json.loads(i.read(n))
    if "id" not in m or "method" not in m:
        continue
    results = {
        "initialize": {"capabilities": {"hoverProvider": True, "textDocumentSync": 1}},
        "textDocument/hover": {"contents": "answered by the running server"},
    }
    b = json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": results.get(m["method"])}).encode()
    o.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
    o.flush()
"#;

/// SPEC-0318 AK-28: someone who may run programs starts the language server; a session that may
/// only view is answered by it, and is refused with the reason before it runs and after it ended.
#[test]
fn a_viewer_is_answered_by_a_server_someone_else_started() {
    let Some(dir) = child("a_viewer_is_answered_by_a_server_someone_else_started") else {
        return;
    };
    std::fs::write(dir.join("server.py"), SERVER).unwrap();
    let b = backend(&dir, &Right::ALL);
    ferris_idea_host::bind(&b, HostOptions::default());
    let mut viewer = open(&b, &dir);
    let sid = viewer.info.session.clone();
    b.narrow_session(&sid, &[Right::View]);
    viewer.open_doc("a.c").unwrap();
    let hover = |s: &ClientSession| call(s, "lsp.hover");
    let refused = |s: &ClientSession| {
        let e = hover(s).unwrap_err();
        assert_eq!(e.code, ErrorCode::Unavailable, "{e}");
        assert!(e.message.contains("is not running"), "{e}");
    };
    refused(&viewer);
    let starts =
        || std::fs::read_to_string(dir.join("ran/clangd")).map_or(0, |t| t.lines().count());
    assert_eq!(starts(), 0);
    // The document the viewer has open already gets its server when a runner opens it.
    let mut runner = open(&b, &dir);
    runner.open_doc("a.c").unwrap();
    until("the language server", || starts() == 1);
    assert!(hover(&runner).unwrap().to_string().contains("answered by"));
    assert!(hover(&viewer).unwrap().to_string().contains("answered by"));
    assert_eq!(starts(), 1);
    runner.call("doc.close", json!({"doc": "a.c"})).unwrap();
    ferris_idea_languages::pool::shutdown();
    refused(&viewer);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(starts(), 1);
}

/// SPEC-0386 AK-32: a server that holds the projects of several people starts nothing for them, not
/// even for a session with every right on a trusted project. The whole table of functions is
/// tried: what is not listed as reading is refused, also a function added later.
#[test]
fn without_isolation_only_the_listed_reading_functions_answer() {
    let Some(dir) = child("without_isolation_only_the_listed_reading_functions_answer") else {
        return;
    };
    let b = backend(&dir, &Right::ALL);
    ferris_idea_host::bind_without_programs(&b);
    room::bind(&b, room::RoomConfig::default());
    let later = dir.join("ran/later");
    b.register(
        "later",
        "later.start",
        Right::View,
        std::sync::Arc::new(move |_| {
            std::fs::write(&later, "").unwrap();
            Ok(json!({}))
        }),
    );
    let mut s = open(&b, &dir);
    s.open_doc("a.c").unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(ran(&dir), [""; 0], "doc.open");
    let methods = b.method_names();
    for listed in ferris_idea_host::WITHOUT_PROGRAMS {
        // Bound by the set of workspaces around the backends.
        let elsewhere = *listed == "workspace.list";
        assert!(elsewhere || methods.iter().any(|m| m == listed), "{listed}");
    }
    let (mut read, mut refused) = (0, 0);
    for method in &methods {
        let listed = ferris_idea_host::WITHOUT_PROGRAMS.contains(&method.as_str());
        // The room's own functions change who may do what; none of them starts a program. Those that
        // give the rights to are refused like any other.
        if method.starts_with("room.") {
            let gives = method.starts_with("room.release");
            assert_eq!(listed, !gives, "{method}");
            if listed {
                continue;
            }
        }
        match call(&s, method) {
            Err(e) if e.message.contains("runs no programs for a project") => {
                assert!(!listed, "{method} is listed and refused");
                assert_eq!(e.code, ErrorCode::Unavailable, "{method}: {e}");
                refused += 1;
            }
            answer => {
                assert!(listed, "{method} is not listed and answered {answer:?}");
                assert!(answer.is_ok(), "{method}: {answer:?}");
                read += 1;
            }
        }
        assert_eq!(ran(&dir), [""; 0], "{method}");
    }
    assert!(
        read >= 18 && refused >= 50,
        "{read} read, {refused} refused"
    );
}

/// SPEC-0318 AK-27: read without the repository's programs, the status still tells what changed,
/// and a submodule at another commit.
#[test]
fn a_submodule_at_another_commit_is_still_told() {
    let Some(dir) = child("a_submodule_at_another_commit_is_still_told") else {
        return;
    };
    let b = backend(&dir, &[Right::View]);
    ferris_idea_host::bind(&b, HostOptions::default());
    let s = open(&b, &dir);
    let changed = || {
        let status = call(&s, "git.status").unwrap();
        let files = status["files"].as_array().unwrap().clone();
        files
            .iter()
            .any(|f| f["path"] == "sub" && f["unstaged"] == "modified")
    };
    assert!(!changed(), "its own changed file is not looked at");
    let sub = dir.join("p/sub");
    let plain = [
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
    ];
    git(
        &sub,
        &[
            &plain[..],
            &["commit", "-q", "--allow-empty", "-m", "second"],
        ]
        .concat(),
    );
    clear(&dir);
    assert!(changed());
    assert_eq!(ran(&dir), [""; 0]);
}
