//! SPEC-0318 behaviour 7: the language server's copy of a document never goes back to an older text.
//! A question brings its own text along while the texts typed before it may still wait for the
//! server's diagnostics. Against a fake server that keeps a record and publishes when it is told to; a
//! test binary of its own, because the pool is per process and the server is found on the `PATH`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Op, Right, in_process};
use serde_json::json;

/// Names the folder of [`the_backend`].
const DIR: &str = "FERRIS_IDEA_TEST_LSP_FOLLOW";
const WAIT: Duration = Duration::from_secs(30);

/// Writes each text it gets as a line of `texts`, publishes no diagnostics until `go` exists and
/// answers a hover with the text it has.
const SERVER: &str = r#"#!/usr/bin/env python3
import json, os, sys, threading, time
dir = os.path.join(os.path.dirname(sys.argv[0]), "..")
i, o, lock, uris = sys.stdin.buffer, sys.stdout.buffer, threading.Lock(), set()
def send(m):
    b = json.dumps(m).encode()
    with lock:
        o.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
        o.flush()
def publish(uri):
    send({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
          "params": {"uri": uri, "diagnostics": []}})
def told():
    while not os.path.exists(os.path.join(dir, "go")):
        time.sleep(0.02)
    for uri in list(uris):
        publish(uri)
threading.Thread(target=told, daemon=True).start()
text = ""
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
    p, method = m.get("params") or {}, m.get("method")
    if method in ("textDocument/didOpen", "textDocument/didChange"):
        uri = p["textDocument"]["uri"]
        text = p["textDocument"]["text"] if method.endswith("Open") else p["contentChanges"][-1]["text"]
        with open(os.path.join(dir, "texts"), "a") as f:
            f.write(json.dumps(text) + "\n")
        uris.add(uri)
        if os.path.exists(os.path.join(dir, "go")):
            publish(uri)
    if "id" in m and method:
        send({"jsonrpc": "2.0", "id": m["id"], "result": {
            "initialize": {"capabilities": {"hoverProvider": True, "textDocumentSync": 1}},
            "textDocument/hover": {"contents": "the server has: " + text},
        }.get(method)})
"#;

/// The texts the server got, oldest first.
fn texts(dir: &Path) -> Vec<String> {
    let all = std::fs::read_to_string(dir.join("texts")).unwrap_or_default();
    // The last line may still be on its way.
    all.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn until(dir: &Path, what: &str) {
    let since = Instant::now();
    while !texts(dir).iter().any(|t| t.contains(what)) {
        let had = texts(dir);
        assert!(since.elapsed() < WAIT, "{what} did not come: {had:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn append(s: &mut ClientSession, text: &str) {
    let at = s.doc("a.c").unwrap().text().chars().count();
    let op = Op {
        at,
        delete: 0,
        insert: text.into(),
    };
    s.edit("a.c", &[op]).unwrap();
    assert!(s.settle(WAIT));
}

/// Not a test of its own: the process of the test below, which has the server on its `PATH`.
#[test]
fn the_backend() {
    let Some(dir) = std::env::var_os(DIR).map(PathBuf::from) else {
        return;
    };
    let backend = Backend::new(BackendConfig {
        state_dir: Some(dir.join("state")),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    let options = HostOptions {
        language_servers: true,
        ..HostOptions::default()
    };
    ferris_idea_host::bind(&backend, options);
    let (window, server) = in_process();
    let b = backend.clone();
    std::thread::spawn(move || b.serve(server));
    let project = dir.join("p").display().to_string();
    let mut s = ClientSession::open(window, &project, "test", "testhost", None).unwrap();
    s.open_doc("a.c").unwrap();
    until(&dir, "one");
    // It has no diagnostics yet, so what is typed now waits behind the first text.
    append(&mut s, "int two;\n");
    std::thread::sleep(Duration::from_millis(600));
    append(&mut s, "int three;\n");
    let conn = s.connection().unwrap();
    let ask = json!({"doc": "a.c", "line": 0, "character": 5});
    let asked = std::thread::spawn(move || conn.call("lsp.hover", ask, WAIT));
    until(&dir, "three");
    std::fs::write(dir.join("go"), "").unwrap();
    let hover = asked.join().unwrap().unwrap().to_string();
    // The texts go one after the other: once the last is there, nothing older is still to come.
    append(&mut s, "int four;\n");
    until(&dir, "four");
    let got = texts(&dir);
    assert!(got.is_sorted_by_key(String::len), "an older text: {got:?}");
    assert!(hover.contains("three"), "{hover}");
}

#[test]
fn the_server_never_goes_back_to_an_older_text() {
    if Command::new("python3").arg("-V").output().is_err() {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "the fake language server needs python3"
        );
        eprintln!("skipped: the fake language server needs python3");
        return;
    }
    let root = std::env::temp_dir().join(format!("idc-lsp-follow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["bin", "p"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("p/a.c"), "int one;\n").unwrap();
    let server = root.join("bin/clangd");
    std::fs::write(&server, SERVER).unwrap();
    std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path =
        std::env::join_paths(std::iter::once(root.join("bin")).chain(std::env::split_paths(&path)));
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["the_backend", "--exact", "--nocapture"])
        .env(DIR, &root)
        .env("PATH", path.unwrap())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}
