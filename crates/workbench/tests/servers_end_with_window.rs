//! SPEC-0090 v4 AK-8 and AK-9: closing a project window ends the language servers of its project,
//! with no process of them left, unless another window still has the project open. Each case runs
//! as a process of its own (the language server pool is on for the whole process, and one case puts
//! a script in the place of `clangd`), so every child process of it belongs to the case.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::project_windows::{open_local_window, open_project};
use ferris_idea_workbench::{RemoteStateDir, WorkbenchView};
use gpui::{AnyWindowHandle, TestAppContext};

/// Answers `initialize` and every request, and has a child of its own.
const SERVER: &str = r#"#!/usr/bin/env python3
import json, subprocess, sys
subprocess.Popen(["sleep", "600"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
while True:
    n = 0
    while True:
        line = sys.stdin.buffer.readline()
        if not line: sys.exit(0)
        if line.strip() == b"": break
        if line.lower().startswith(b"content-length:"): n = int(line.split(b":")[1])
    m = json.loads(sys.stdin.buffer.read(n))
    if m.get("method") == "exit": sys.exit(0)
    if m.get("method") in ("textDocument/didOpen", "textDocument/didChange"):
        out = {"method": "textDocument/publishDiagnostics", "params": {"uri": m["params"]["textDocument"]["uri"], "diagnostics": []}}
    elif "id" not in m or "method" not in m: continue
    else: out = {"id": m["id"], "result": {"capabilities": {"textDocumentSync": 1}} if m["method"] == "initialize" else None}
    b = json.dumps({"jsonrpc": "2.0", **out}).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); sys.stdout.buffer.flush()
"#;

/// The server processes below this process, and `sleep`s whose server has ended: every process
/// whose command line holds the case's own folder or that a server of ours started.
fn servers() -> Vec<String> {
    let out = Command::new("ps")
        .args(["-axo", "pid=,ppid=,command="])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let rows: Vec<(u32, u32, String)> = text
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            Some((
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
                words.collect::<Vec<_>>().join(" "),
            ))
        })
        .collect();
    let mut below = vec![std::process::id()];
    let mut at = 0;
    while at < below.len() {
        let parent = below[at];
        below.extend(rows.iter().filter(|r| r.1 == parent).map(|r| r.0));
        at += 1;
    }
    rows.iter()
        .filter(|r| below[1..].contains(&r.0) && !r.2.starts_with("ps "))
        .filter(|r| r.2.contains("clangd") || r.2.starts_with("sleep 600"))
        .map(|r| format!("{} {}", r.0, r.2))
        .collect()
}

fn alive(process: &str) -> bool {
    let pid = process.split(' ').next().unwrap();
    Command::new("kill")
        .args(["-0", pid])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Runs the case `name` again as a process of its own, with the script as `clangd` when `script`.
/// Returns whether this is that process.
fn own_process(name: &str, script: bool) -> bool {
    if std::env::var_os("FERRIS_TEST_OWN_PROCESS").is_some() {
        return true;
    }
    let bin = std::env::temp_dir().join(format!("ferris-idea-ends-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    let mut paths = Vec::new();
    if script {
        let file = bin.join("clangd");
        std::fs::write(&file, SERVER).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        paths.push(bin.clone());
    }
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("PATH", std::env::join_paths(paths).unwrap())
        .env("FERRIS_TEST_OWN_PROCESS", "1")
        .status()
        .unwrap();
    let _ = std::fs::remove_dir_all(&bin);
    assert!(ran.success(), "{name} in a process of its own");
    false
}

fn project(name: &str, cx: &mut TestAppContext) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("ferris-idea-close-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::create_dir_all(dir.join("state")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    let file = root.join("main.c");
    std::fs::write(&file, "int main(void) { return 0; }\n").unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    ferris_idea_languages::pool::enable();
    cx.executor().allow_parking();
    ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
        ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
    }));
    let own = dir.join("state");
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(own.join("settings.toml")));
        cx.set_global(ThemeFile(own.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(own.join("remote")));
    });
    (root, file)
}

/// Opens `file` in the window and waits until a server runs.
fn with_server(window: AnyWindowHandle, file: &Path, cx: &mut TestAppContext) -> Vec<String> {
    let bench = window.downcast::<WorkbenchView>().unwrap();
    bench
        .update(cx, |b, window, cx| b.open(file, window, cx))
        .unwrap();
    let until = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let running = servers();
        // Answered: the pool counts it.
        if !running.is_empty() && ferris_idea_languages::pool::running() > 0 {
            return running;
        }
        assert!(Instant::now() < until, "no server started");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(100));
    }
}

/// Waits up to 8 s of real time for every one of `processes` and any other server to be gone.
fn all_end(processes: &[String], cx: &mut TestAppContext) {
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        cx.run_until_parked();
        let left: Vec<_> = processes
            .iter()
            .filter(|p| alive(p))
            .cloned()
            .chain(servers())
            .collect();
        if left.is_empty() {
            return;
        }
        assert!(Instant::now() < until, "left after the window: {left:?}");
        std::thread::sleep(Duration::from_millis(50));
        cx.executor().advance_clock(Duration::from_millis(100));
    }
}

/// Closes the project as Close Project does, without a word about pending work: there is none.
fn close(root: &Path, cx: &mut TestAppContext) {
    let started = Instant::now();
    let root = root.to_path_buf();
    cx.update(|cx| {
        WorkbenchView::close_now(&[root], ferris_idea_core::agent_keeper::AtClose::Stop, cx)
    });
    assert!(started.elapsed() < Duration::from_secs(2), "closing waits");
    cx.run_until_parked();
}

/// AK-8: the window every project opens in.
#[gpui::test]
fn closing_a_window_ends_its_servers(cx: &mut TestAppContext) {
    if !own_process("closing_a_window_ends_its_servers", true) {
        return;
    }
    let (root, file) = project("script", cx);
    cx.update(|cx| open_project(&root, cx)).unwrap();
    let window = cx.windows()[0];
    let running = with_server(window, &file, cx);
    assert!(running.len() >= 2, "the server and its child: {running:?}");
    close(&root, cx);
    assert!(cx.windows().is_empty());
    all_end(&running, cx);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// AK-8 with a real server.
#[gpui::test]
fn closing_a_window_ends_a_real_clangd(cx: &mut TestAppContext) {
    let installed = Command::new("clangd").arg("--version").output();
    if !installed.is_ok_and(|o| o.status.success()) {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "required tool missing: clangd"
        );
        eprintln!("skipped: clangd not installed");
        return;
    }
    if !own_process("closing_a_window_ends_a_real_clangd", false) {
        return;
    }
    let (root, file) = project("clangd", cx);
    cx.update(|cx| open_project(&root, cx)).unwrap();
    let window = cx.windows()[0];
    let running = with_server(window, &file, cx);
    close(&root, cx);
    all_end(&running, cx);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

/// AK-9: of two windows on one project, closing one keeps the server for the other.
#[gpui::test]
fn the_other_window_of_a_project_keeps_its_servers(cx: &mut TestAppContext) {
    if !own_process("the_other_window_of_a_project_keeps_its_servers", true) {
        return;
    }
    let (root, file) = project("two", cx);
    let at = root.clone();
    let second: AnyWindowHandle = cx
        .add_window(move |_, cx| WorkbenchView::new(&at, cx))
        .into();
    cx.update(|cx| open_local_window(&root, None, cx)).unwrap();
    let first = *cx.windows().iter().find(|w| **w != second).unwrap();
    let running = with_server(first, &file, cx);

    close(&root, cx);
    assert!(cx.windows() == [second], "only the other window is left");
    let watched = Instant::now();
    while watched.elapsed() < Duration::from_secs(4) {
        assert!(running.iter().all(|p| alive(p)), "ended too early");
        std::thread::sleep(Duration::from_millis(100));
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    // The same server answers the other window.
    assert_eq!(with_server(second, &file, cx), running);

    second
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    all_end(&running, cx);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
