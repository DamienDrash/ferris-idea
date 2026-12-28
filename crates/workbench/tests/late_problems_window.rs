//! `SPEC-0042` AK-60 (v32, behaviours 50 and 51): problems a language server publishes long after
//! an empty list, or only hands out on request, stand in the editor and in the Problems window; and
//! they come back when the text they stood on is put back at once (`SPEC-0090` v5, AK-10).
//! Runs itself again with a script in the place of `clangd`, because the servers are looked up on
//! the `PATH` and the pool is on for the whole process.

#![cfg(target_os = "macos")]

use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use gpui::{Entity, TestAppContext, VisualTestContext};

/// Publishes an empty list for every text; on request it hands out "asked" for a text with `wrong`
/// in it, and two seconds after a save it publishes "saved" for such a text.
const SERVER: &str = r#"#!/usr/bin/env python3
import json, sys, threading
gate, text = threading.Lock(), {}
def send(m):
    b = json.dumps({"jsonrpc": "2.0", **m}).encode()
    with gate:
        sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); sys.stdout.buffer.flush()
def problems(uri, message):
    at = {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 5}}
    return [{"range": at, "severity": 1, "message": message}] if "wrong" in text[uri][1] else []
def publish(uri, found):
    send({"method": "textDocument/publishDiagnostics", "params": {"uri": uri, "version": text[uri][0], "diagnostics": found}})
while True:
    n = 0
    while True:
        line = sys.stdin.buffer.readline()
        if not line: sys.exit(0)
        if line.strip() == b"": break
        if line.lower().startswith(b"content-length:"): n = int(line.split(b":")[1])
    m = json.loads(sys.stdin.buffer.read(n))
    method, p = m.get("method"), m.get("params") or {}
    uri = (p.get("textDocument") or {}).get("uri")
    if method == "exit": sys.exit(0)
    if method in ("textDocument/didOpen", "textDocument/didChange"):
        d = p["textDocument"]
        text[uri] = (d["version"], d["text"] if "text" in d else p["contentChanges"][0]["text"])
        publish(uri, [])
    elif method == "textDocument/didSave":
        threading.Timer(2, lambda u=uri: publish(u, problems(u, "saved"))).start()
    elif method == "textDocument/diagnostic":
        send({"id": m["id"], "result": {"kind": "full", "items": problems(uri, "asked")}})
    elif method == "initialize":
        send({"id": m["id"], "result": {"capabilities": {"textDocumentSync": {"openClose": True, "change": 1, "save": {}},
            "diagnosticProvider": {"interFileDependencies": False, "workspaceDiagnostics": False}}}})
    elif "id" in m and method: send({"id": m["id"], "result": None})
"#;

/// Waits up to 60 s until the editor and the Problems window show exactly `want`.
fn shows(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, step: &str, want: &[&str]) {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        let (editor, window) = bench.read_with(cx, |b, cx| {
            let editor = b.active_editor_entity().expect("the file is open");
            let found = editor.read(cx).server_problems().iter();
            (
                found.map(|p| p.message.clone()).collect::<Vec<_>>(),
                b.problems_list(cx)
                    .into_iter()
                    .map(|p| p.message)
                    .collect::<Vec<_>>(),
            )
        });
        let all = |found: &[String]| {
            found.len() == want.len() && want.iter().all(|w| found.iter().any(|f| f.contains(w)))
        };
        if all(&editor) && all(&window) {
            return;
        }
        assert!(
            Instant::now() < end,
            "{step}: editor {editor:?}, Problems window {window:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
}

#[gpui::test]
fn late_problems_reach_the_editor_and_the_problems_window(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("ferris-idea-late-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    if std::env::var_os("FERRIS_TEST_OWN_PROCESS").is_none() {
        let script = dir.join("clangd");
        std::fs::write(&script, SERVER).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let paths = std::iter::once(dir.clone()).chain(std::env::split_paths(&path));
        let ran = Command::new(std::env::current_exe().unwrap())
            .args(["--nocapture", "late_problems_reach"])
            .env("PATH", std::env::join_paths(paths).unwrap())
            .env("FERRIS_TEST_OWN_PROCESS", "1")
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ran.success(), "in a process of its own");
        return;
    }
    let root = dir.join("project");
    let file = root.join("main.c");
    std::fs::write(&file, "int main(void) { return 0; }\n").unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    ferris_idea_languages::pool::enable();
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let window = cx.add_window({
        let root = root.clone();
        move |_, cx| WorkbenchView::new(&root, cx)
    });
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    shows(&bench, cx, "opened", &[]);
    // The disk watch looks every two seconds and reports what differs from its first look.
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
    }

    cx.simulate_input("wrong ");
    shows(&bench, cx, "typed", &["asked"]);

    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.run_action("SaveDocument", cx));
    shows(&bench, cx, "saved", &["asked", "saved"]);

    // The marked word replaced and typed again before the server hears of it (every 300 ms): the
    // editor drops its marks at once, and the server has nothing new to say about its text.
    for word in ["other", "wrong"] {
        editor.update(cx, |e, cx| e.select_range(0..5, cx));
        cx.simulate_input(word);
        let left = editor.read_with(cx, |e, _| e.server_problems().len());
        assert_eq!(left, 0, "the marks go with the text they stand on");
    }
    shows(&bench, cx, "put back", &["asked", "saved"]);

    // The repaired text: neither problem stays.
    editor.update(cx, |e, cx| e.select_range(0..6, cx));
    assert!(editor.update(cx, |e, cx| e.run_action("$Delete", cx)));
    shows(&bench, cx, "repaired", &[]);

    ferris_idea_languages::pool::shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
