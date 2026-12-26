//! SPEC-0090 v4 AK-5 to AK-7: the servers of a project end when its last user goes, together with
//! what they started, and not before. The server is a script named `clangd`, installed as the
//! user's command. A test binary of its own, because the pool is switched on for the whole process.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_languages::pool;

/// Speaks just enough LSP. It starts a child of its own and notes both process ids in the
/// project's folder. In a folder with the file `stubborn` it answers nothing after `initialize`
/// and ignores SIGTERM; in one with `slow` it does not answer `initialize` either.
const SERVER: &str = r#"#!/usr/bin/env python3
import json, os, signal, subprocess, sys, time
if "--version" in sys.argv:
    print("clangd version 18.0.0"); sys.exit(0)
child = subprocess.Popen(["sleep", "600"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
with open("pids", "a") as f:
    f.write(f"{os.getpid()} {child.pid}\n")
stubborn = os.path.exists("stubborn")
slow = os.path.exists("slow")
if stubborn or slow:
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
def send(m):
    b = json.dumps({"jsonrpc": "2.0", **m}).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); sys.stdout.buffer.flush()
while True:
    n = 0
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            if stubborn or slow: time.sleep(600)
            sys.exit(0)
        if line.strip() == b"": break
        if line.lower().startswith(b"content-length:"): n = int(line.split(b":")[1])
    m = json.loads(sys.stdin.buffer.read(n))
    if m.get("method") == "exit" and not stubborn: sys.exit(0)
    if m.get("method") in ("textDocument/didOpen", "textDocument/didChange") and not slow:
        send({"method": "textDocument/publishDiagnostics", "params": {"uri": m["params"]["textDocument"]["uri"], "diagnostics": []}})
    if "id" not in m or "method" not in m or slow: continue
    if m["method"] == "initialize": send({"id": m["id"], "result": {"capabilities": {"textDocumentSync": 1}}})
    elif stubborn: continue
    else:
        if m["method"] == "shutdown": open("asked-to-shut-down", "w").close()
        send({"id": m["id"], "result": None})
"#;

fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The processes the project's servers noted: each server and its child.
fn pids(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("pids"))
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn all_gone_within(pids: &[String], wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while pids.iter().any(|p| alive(p)) {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

struct Fixture(PathBuf);

impl Fixture {
    fn project(&self, name: &str, marks: &[&str]) -> (PathBuf, PathBuf) {
        let root = self.0.join(name);
        std::fs::create_dir_all(&root).unwrap();
        for m in marks {
            std::fs::write(root.join(m), "").unwrap();
        }
        let file = root.join("main.c");
        std::fs::write(&file, "int main(void) { return 0; }\n").unwrap();
        (root, file)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn ask(root: &Path, file: &Path) -> Result<(), String> {
    pool::sync_text(root, file, "int main(void) { return 1; }\n")
        .await
        .map_err(|e| e.to_string())
}

/// Runs itself again with the script first on the `PATH`: a test may not change its own
/// environment while other threads run. Returns whether this is that second run.
fn with_the_script(name: &str) -> bool {
    if std::env::var_os("FERRIS_TEST_FAKE_SERVER").is_some() {
        return true;
    }
    let bin = std::env::temp_dir().join(format!("ferris-idea-fake-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap();
    let script = bin.join("clangd");
    std::fs::write(&script, SERVER).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();
    let ran = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("PATH", path)
        .env("FERRIS_TEST_FAKE_SERVER", "1")
        .status()
        .unwrap();
    let _ = std::fs::remove_dir_all(&bin);
    assert!(ran.success(), "{name} with the script as its server");
    false
}

fn fixture(name: &str) -> Fixture {
    let dir = std::env::temp_dir().join(format!("ferris-idea-use-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    pool::enable();
    Fixture(dir.canonicalize().unwrap())
}

/// AK-5: the last user gone, the server is asked to shut down and ends with its child; one that
/// answers nothing is killed; another project's server and one of a project nobody ever opened
/// (the MCP server without a window) stay.
#[tokio::test(flavor = "multi_thread")]
async fn servers_end_with_the_last_user_of_their_project() {
    if !with_the_script("servers_end_with_the_last_user_of_their_project") {
        return;
    }
    let f = fixture("last");
    let (a, a_file) = f.project("a", &[]);
    let (stubborn, stubborn_file) = f.project("stubborn", &["stubborn"]);
    let (other, other_file) = f.project("other", &[]);
    let (never, never_file) = f.project("never", &[]);
    let first = pool::use_project(&a);
    let second = pool::use_project(&a);
    let of_stubborn = pool::use_project(&stubborn);
    let of_other = pool::use_project(&other);
    for (root, file) in [
        (&a, &a_file),
        (&stubborn, &stubborn_file),
        (&other, &other_file),
        (&never, &never_file),
    ] {
        ask(root, file).await.unwrap();
        assert_eq!(pids(root).len(), 2, "{}", root.display());
    }

    // One of two users goes: nothing ends.
    drop(first);
    assert!(!all_gone_within(&pids(&a), Duration::from_secs(2)));
    assert!(pids(&a).iter().all(|p| alive(p)));
    assert!(!a.join("asked-to-shut-down").exists());

    let started = Instant::now();
    drop(second);
    drop(of_stubborn);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "dropping does not wait"
    );
    assert!(all_gone_within(&pids(&a), Duration::from_secs(5)));
    assert!(a.join("asked-to-shut-down").exists(), "asked first");
    assert!(all_gone_within(&pids(&stubborn), Duration::from_secs(20)));
    for root in [&other, &never] {
        assert!(pids(root).iter().all(|p| alive(p)), "{}", root.display());
    }

    // Opened again, the project gets a new server.
    let again = pool::use_project(&a);
    ask(&a, &a_file).await.unwrap();
    assert_eq!(pids(&a).len(), 4);
    assert!(alive(&pids(&a)[2]));
    drop((again, of_other));
    assert!(all_gone_within(&pids(&a), Duration::from_secs(5)));
    pool::shutdown();
    assert!(
        all_gone_within(&pids(&never), Duration::from_secs(1)),
        "shutdown waits"
    );
}

/// AK-6: a server that is still starting when its project closes is ended too, and the question
/// that started it fails at once.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_still_starting_ends_with_its_project() {
    if !with_the_script("a_server_still_starting_ends_with_its_project") {
        return;
    }
    let f = fixture("starting");
    let (root, file) = f.project("slow", &["slow"]);
    let open = pool::use_project(&root);
    let question = tokio::spawn({
        let root = root.clone();
        async move { ask(&root, &file).await }
    });
    let until = Instant::now() + Duration::from_secs(20);
    while pids(&root).len() < 2 {
        assert!(Instant::now() < until, "the server was not started");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    drop(open);
    let answer = tokio::time::timeout(Duration::from_secs(5), question)
        .await
        .expect("the question ends with the project")
        .unwrap();
    assert!(answer.is_err_and(|e| e.contains("closed")));
    assert!(all_gone_within(&pids(&root), Duration::from_secs(5)));
}

/// AK-7: a question that comes after the project closed is answered, and its server ends when
/// nothing has asked it for 30 s.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_started_after_the_close_ends_when_idle() {
    if !with_the_script("a_server_started_after_the_close_ends_when_idle") {
        return;
    }
    let f = fixture("late");
    let (root, file) = f.project("late", &[]);
    drop(pool::use_project(&root));
    ask(&root, &file).await.unwrap();
    assert!(
        !all_gone_within(&pids(&root), Duration::from_secs(10)),
        "it stays for a while"
    );
    assert!(all_gone_within(&pids(&root), Duration::from_secs(40)));
}
