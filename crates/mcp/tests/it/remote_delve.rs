//! SPEC-0322 AK-18 and AK-13 through the agent tools: `remote_debug_attach` with `runtime: go` and
//! a `port` attaches to a real headless Delve server on the (in-process) host's loopback, and the
//! session answers to `debug_evaluate`, `debug_resume` and `debug_stop`. Stop leaves the program
//! running and the server up, and says so (v13 behaviour 10). A session whose link to the host
//! ended answers that once and is gone (v13 behaviour 19). Skipped without `go` and `dlv`
//! (`FERRIS_IDEA_REQUIRE_TOOLS` makes that fail).

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use serde_json::{Value, json};

use super::protocol::{connect_custom, connect_full, error_message, is_error, json_text};

const SERVER: &str = "package main

import (
\t\"fmt\"
\t\"os\"
\t\"time\"
)

func main() {
\t_ = os.WriteFile(\"pid\", []byte(fmt.Sprint(os.Getpid())), 0o600)
\tfor i := 0; i < 6000; i++ {
\t\tn := i * 2
\t\t_ = os.WriteFile(\"count.tmp\", []byte(fmt.Sprint(i)), 0o600)
\t\t_ = os.Rename(\"count.tmp\", \"count\")
\t\ttime.Sleep(20 * time.Millisecond)
\t\t_ = n
\t}
}
";

/// Line of `time.Sleep(…)` in [`SERVER`].
const SLEEP: u64 = 15;

/// The Delve server and the program below it, ended when the test is over.
struct Server(Child, PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(pid) = std::fs::read_to_string(&self.1)
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
        {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .status();
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn ready() -> bool {
    let dlv = ferris_idea_debugger::delve_binary().is_some();
    let go = Command::new("go").arg("version").output().is_ok();
    if dlv && go && ferris_idea_debugger::can_debug_unattended() {
        return true;
    }
    assert!(
        ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
        "dlv, go or unattended debugging missing"
    );
    eprintln!("skipped: dlv, go or unattended debugging missing");
    false
}

/// Builds [`SERVER`] in `project` and starts it under a headless Delve server on 127.0.0.1.
fn delve_server(project: &Path) -> (Server, u16) {
    std::fs::write(project.join("go.mod"), "module srv\n\ngo 1.21\n").unwrap();
    std::fs::write(project.join("main.go"), SERVER).unwrap();
    let binary = project.join("srv");
    let built = Command::new("go")
        .args(["build", "-gcflags=all=-N -l", "-o"])
        .arg(&binary)
        .arg(".")
        .current_dir(project)
        .status()
        .is_ok_and(|s| s.success());
    assert!(built, "go build failed");
    let mut child = Command::new(ferris_idea_debugger::delve_binary().unwrap())
        .arg("exec")
        .arg(&binary)
        .args([
            "--headless",
            "--accept-multiclient",
            "--continue",
            "--api-version=2",
            "--listen=127.0.0.1:0",
        ])
        .current_dir(project)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let server = Server(child, project.join("pid"));
    // "API server listening at: 127.0.0.1:<port>"
    let port = BufReader::new(stdout)
        .lines()
        .map_while(Result::ok)
        .find_map(|l| {
            l.split("127.0.0.1:")
                .nth(1)
                .and_then(|p| p.trim().parse().ok())
        })
        .expect("the Delve server named no port");
    (server, port)
}

/// The loop's round, as the program last wrote it. The program renames a whole file over
/// `count`: `os.WriteFile` alone truncates before it writes, and a read between the two found an
/// empty file, round 0, while the program ran on.
fn round(project: &Path) -> u64 {
    std::fs::read_to_string(project.join("count"))
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or_default()
}

/// The value of local `name` in a stop's answer.
fn local(state: &Value, name: &str) -> i64 {
    state["locals"]
        .as_array()
        .and_then(|l| l.iter().find(|v| v["name"] == name))
        .and_then(|v| v["value"].as_str())
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("no local {name}: {state}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_attaches_to_a_headless_delve_server_on_the_host() {
    use ferris_idea_remote::{LiveProject, Timing, inprocess::InProcessProject};
    if !ready() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("ferris-idea-mcp-rdlv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let project = dir.join("project");
    let (server, port) = delve_server(&project);
    let setup: ferris_idea_remote::inprocess::Setup = std::sync::Arc::new(|b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let opened = InProcessProject::open_with(
        "delve-host",
        &project,
        &dir.join("state"),
        std::time::Duration::from_secs(600),
        None,
        std::time::Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let switch = opened.switch();
    let timing = Timing {
        delays: [40, 80, 160].map(std::time::Duration::from_millis).to_vec(),
        then: std::time::Duration::from_millis(200),
        ..Timing::default()
    };
    let live = LiveProject::start(Box::new(opened), timing);
    live.publish();
    let (mut client, _root) = connect_full(&[ferris_idea_core::Grant::Debug], None, None).await;
    let folder = project.display().to_string();

    // Go is attached to by port only; a process id is refused with what to do instead.
    let refused = client
        .call(
            "remote_debug_attach",
            json!({ "host": "delve-host", "folder": folder, "runtime": "go", "pid": 1 }),
        )
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(
        error_message(&refused).contains("headless Delve"),
        "{refused}"
    );

    let attached = json_text(
        &client
            .call(
                "remote_debug_attach",
                json!({
                    "host": "delve-host", "folder": folder, "runtime": "go", "port": port,
                    "breakpoints": [{ "path": "main.go", "line": SLEEP }],
                    "wait_seconds": 60, "dry_run": false,
                }),
            )
            .await,
    );
    let session = attached["session"]
        .as_u64()
        .unwrap_or_else(|| panic!("{attached}"));
    let state = &attached["state"];
    assert_eq!(state["state"], "stopped", "{attached}");
    assert_eq!(state["frames"][0]["line"], SLEEP, "{attached}");
    let first = local(state, "n");
    let frame = state["frames"][0]["id"].clone();

    let evaluated = json_text(
        &client
            .call(
                "debug_evaluate",
                json!({ "session": session, "expression": "i", "frame": frame }),
            )
            .await,
    );
    let i: i64 = evaluated["value"]
        .as_str()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("{evaluated}"));
    assert_eq!(i * 2, first);

    // Resume: the next stop is the loop's next round.
    let resumed = json_text(
        &client
            .call(
                "debug_resume",
                json!({ "session": session, "action": "continue", "wait_seconds": 60 }),
            )
            .await,
    );
    assert_eq!(resumed["state"]["state"], "stopped", "{resumed}");
    assert_eq!(local(&resumed["state"], "n"), first + 2);

    // Stop detaches: the session's breakpoint goes, the paused program goes on, the multi-client
    // server stays up, and the console says so (SPEC-0322 v13 behaviour 10).
    let stopped = json_text(
        &client
            .call("debug_stop", json!({ "session": session }))
            .await,
    );
    assert_eq!(stopped["detached"], true, "{stopped}");
    let console = stopped["console"].as_str().unwrap_or_default();
    assert!(
        console.contains("the program keeps running")
            && console.contains(&format!(
                "the Delve server at 127.0.0.1:{port} on the host stays up"
            )),
        "{stopped}"
    );
    let before = round(&project);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let after = round(&project);
    assert!(
        after > before + 5,
        "the program stood still after Stop: {before} -> {after}"
    );

    // The same server again; then the host's backend is replaced during the stop. The session
    // cannot come back, says why once, and is gone (SPEC-0322 v13 behaviour 19).
    let again = json_text(
        &client
            .call(
                "remote_debug_attach",
                json!({
                    "host": "delve-host", "folder": folder, "runtime": "go", "port": port,
                    "breakpoints": [{ "path": "main.go", "line": SLEEP }],
                    "wait_seconds": 60, "dry_run": false,
                }),
            )
            .await,
    );
    assert_eq!(again["state"]["state"], "stopped", "{again}");
    let session = again["session"].as_u64().unwrap();
    switch.restart();
    live.break_connection();
    let t0 = std::time::Instant::now();
    let ended = loop {
        let list = json_text(&client.call("debug_sessions", json!({})).await);
        if let Some(why) = list["sessions"]
            .as_array()
            .and_then(|l| l.iter().find(|s| s["session"] == session))
            .and_then(|s| s["ended"].as_str())
        {
            break why.to_owned();
        }
        assert!(
            t0.elapsed() < std::time::Duration::from_secs(60),
            "the session did not end: {list}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    };
    assert!(ended.contains("ended on the host"), "{ended}");
    let answer = client
        .call(
            "debug_evaluate",
            json!({ "session": session, "expression": "i" }),
        )
        .await;
    let message = error_message(&answer);
    assert!(
        message.contains(&format!("debug session {session} ended"))
            && message.contains("start a new one")
            && !message.contains("broken pipe"),
        "{answer}"
    );
    let gone = client
        .call(
            "debug_evaluate",
            json!({ "session": session, "expression": "i" }),
        )
        .await;
    assert!(
        error_message(&gone).contains(&format!("no debug session {session}")),
        "{gone}"
    );
    drop(server);
    live.disconnect();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The `ssh` processes this test process started whose command line names `dir`.
fn ssh_children(dir: &Path) -> Vec<u32> {
    let out = Command::new("ps")
        .args(["-A", "-o", "pid=", "-o", "ppid=", "-o", "command="])
        .output()
        .unwrap();
    let own = std::process::id().to_string();
    let dir = dir.display().to_string();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let ours = words.get(1) == Some(&own.as_str())
                && words.get(2).is_some_and(|c| c.ends_with("ssh"))
                && line.contains(&dir);
            ours.then(|| words[0].parse().ok()).flatten()
        })
        .collect()
}

/// SPEC-0322 v13 behaviour 19, AK-25 over a real SSH server, as the night window check of
/// 2026-12-04 did: a project this server holds, an agent's session paused at a breakpoint of a
/// headless Delve server, the SSH client killed, `remote_project_reconnect`, and the session goes
/// on. Needs a backend build (`FERRIS_IDEA_BACKENDS_DIR` with `<target>/ferris-idea-serve`, as
/// `scripts/build-backends.sh` makes it) and is skipped without one; run it with a
/// `FERRIS_IDEA_CONFIG_DIR` of its own.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_session_goes_on_after_the_ssh_link_of_its_project_broke() {
    if !ready() {
        return;
    }
    if ferris_idea_core::product_var_os("FERRIS_IDEA_BACKENDS_DIR").is_none() {
        eprintln!("skipped: no backend build (FERRIS_IDEA_BACKENDS_DIR)");
        return;
    }
    let dir = std::env::temp_dir().join(format!("ferris-idea-mcp-rdlvssh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let project = dir.join("project");
    // The host's home holds the backend's reattach socket, whose path must stay short.
    let home = PathBuf::from(format!("/tmp/idc-rdlv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let home_dir = home.clone();
    let home = home.display().to_string();
    let Some(host) =
        ferris_idea_remote::testing::TestHost::start_with_env(&dir.join("ssh"), &[("HOME", &home)])
    else {
        eprintln!("skipped: no sshd");
        return;
    };
    host.wait_ready(std::time::Duration::from_secs(60)).unwrap();
    let (server, port) = delve_server(&project);
    let extra = host.target.extra.clone();
    let (mut client, _root) = connect_custom(
        &[
            ferris_idea_core::Grant::Ssh,
            ferris_idea_core::Grant::Run,
            ferris_idea_core::Grant::Debug,
        ],
        |s, _| s.with_ssh(extra),
    )
    .await;
    let folder = project.display().to_string();
    let args = json!({ "host": "ferris-idea-test", "folder": folder });
    let mut open = args.clone();
    open["dry_run"] = json!(false);
    let opened = client.call("remote_project_open", open).await;
    assert!(!is_error(&opened), "{opened}");

    let attached = json_text(
        &client
            .call(
                "remote_debug_attach",
                json!({
                    "host": "ferris-idea-test", "folder": folder, "runtime": "go", "port": port,
                    "breakpoints": [{ "path": "main.go", "line": SLEEP }],
                    "wait_seconds": 60, "dry_run": false,
                }),
            )
            .await,
    );
    let session = attached["session"]
        .as_u64()
        .unwrap_or_else(|| panic!("{attached}"));
    assert_eq!(attached["state"]["state"], "stopped", "{attached}");
    let n = local(&attached["state"], "n");

    // The SSH client ends while the program is paused; the agent reconnects the project.
    let killed = ssh_children(&dir);
    assert!(!killed.is_empty(), "no ssh client of the project");
    for pid in killed {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let back = json_text(&client.call("remote_project_reconnect", args.clone()).await);
    assert!(back["outcome"].get("Resumed").is_some(), "{back}");

    let evaluated = json_text(
        &client
            .call(
                "debug_evaluate",
                json!({ "session": session, "expression": "n" }),
            )
            .await,
    );
    assert_eq!(evaluated["value"], json!(n.to_string()), "{evaluated}");
    let stopped = json_text(
        &client
            .call("debug_stop", json!({ "session": session }))
            .await,
    );
    assert!(
        stopped["console"]
            .as_str()
            .is_some_and(|c| c.contains("Reconnected.") && c.contains("keeps running")),
        "{stopped}"
    );
    let mut close = args.clone();
    close["dry_run"] = json!(false);
    let _ = client.call("remote_project_close", close).await;
    drop(server);
    drop(host);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&home_dir);
}
