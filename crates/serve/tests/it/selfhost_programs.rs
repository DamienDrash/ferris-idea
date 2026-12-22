//! SPEC-0386 AK-32: `ferris-idea-serve selfhost` as a real process starts no program for a project,
//! whoever is signed in, whatever the project's Git configuration names and whichever language
//! servers the machine has.
#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ferris_idea_session::{ClientSession, ErrorCode};
use ferris_idea_web::client::connect;
use serde_json::json;

use crate::operations_cli::{Kill, mode, setup};
use crate::wss_serve::{certs, free_port};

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

/// A program that leaves `<ran>/<name>` when it starts.
fn trap(dir: &Path, ran: &Path, name: &str) -> String {
    let file = dir.join(name);
    let script = format!("#!/bin/sh\n: > '{}'\ncat\n", ran.join(name).display());
    std::fs::write(&file, script).unwrap();
    mode(&file, 0o755);
    file.display().to_string()
}

#[test]
fn ak32_selfhost_starts_no_program_for_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let port = free_port();
    let (data, file) = setup(&root, &c, port, "");
    let project = data.join("projects/demo");
    let (bin, ran) = (root.join("bin"), root.join("ran"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&ran).unwrap();
    std::fs::write(project.join("a.c"), "int one;\n").unwrap();
    git(&project, &["init", "-q", "-b", "main"]);
    git(&project, &["add", "."]);
    git(&project, &["commit", "-q", "-m", "first"]);
    let clean = trap(&bin, &ran, "clean");
    git(&project, &["config", "filter.trap.clean", &clean]);
    let monitor = trap(&bin, &ran, "fsmonitor");
    git(&project, &["config", "core.fsmonitor", &monitor]);
    std::fs::write(project.join(".git/info/attributes"), "* filter=trap\n").unwrap();
    std::fs::write(project.join("a.c"), "int two;\n").unwrap();
    trap(&bin, &ran, "clangd");
    let mut path = vec![bin];
    path.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let mut child = Kill(
        Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
            .args(["selfhost", "--config"])
            .arg(&file)
            .env("PATH", std::env::join_paths(path).unwrap())
            // Even an operator who trusts every project gets no program in the server.
            .env("FERRIS_IDEA_TRUST_PROJECTS", "all")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut err = BufReader::new(child.0.stderr.take().unwrap());
    let t0 = Instant::now();
    let mut line = String::new();
    while !line.starts_with("Web access secret written to ") {
        assert!(t0.elapsed() < Duration::from_secs(20), "no start");
        line.clear();
        assert_ne!(err.read_line(&mut line).unwrap(), 0, "the process ended");
    }
    std::thread::spawn(move || std::io::copy(&mut err, &mut std::io::sink()));
    let secret = std::fs::read_to_string(data.join("secrets/owner-secret")).unwrap();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let origin = format!("https://localhost:{port}");
    let (transport, _) = connect(addr, "localhost", &c.ca, &origin, secret.trim()).unwrap();
    let mut s =
        ClientSession::open(transport, &project.display().to_string(), "t", "h", None).unwrap();
    let started = || {
        std::fs::read_dir(&ran)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    // Opening a document reaches no language server.
    assert_eq!(s.open_doc("a.c").unwrap().text(), "int two;\n");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(started(), [""; 0], "doc.open");
    // Reading stays possible.
    let status = s.call("git.status", json!({})).unwrap();
    assert_eq!(status["files"][0]["path"], "a.c", "{status}");
    let log = s.call("git.log", json!({})).unwrap();
    assert_eq!(log["commits"][0]["summary"], "first", "{log}");
    let diff = s.call("git.diff", json!({"path": "a.c"})).unwrap();
    assert!(diff.to_string().contains("int two;"), "{diff}");
    let found = s.call("search.text", json!({"query": "two"})).unwrap();
    assert_eq!(found["matches"], 1, "{found}");
    assert_eq!(started(), [""; 0], "reading");
    // A question to a language server is refused with the reason.
    let at = json!({"doc": "a.c", "line": 0, "character": 4});
    let refused = s.call("lsp.hover", at);
    assert_eq!(started(), [""; 0], "lsp.hover");
    let e = refused.unwrap_err();
    assert_eq!(e.code, ErrorCode::Unavailable, "{e}");
    assert!(e.message.contains("runs no programs"), "{e}");
}
