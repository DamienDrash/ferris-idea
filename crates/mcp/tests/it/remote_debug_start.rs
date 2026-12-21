//! SPEC-0322 AK-13 for `remote_debug_start`: an agent debugs the run marker of an open remote
//! project on its (in-process) host. Without `dry_run: false` the tool answers the host's plan and
//! starts nothing; without the `debug` right it is refused; with it, a real Delve (`dlv dap`, on a
//! Unix socket on the host) builds and starts the program, stops at the breakpoint given relative
//! to the project, and the session answers to `debug_evaluate`, `debug_resume` and `debug_stop`.
//! Skipped without `go` and `dlv` (`FERRIS_IDEA_REQUIRE_TOOLS` makes that fail).

use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use super::protocol::{connect_full, error_message, is_error, json_text};

const MAIN: &str = "package main

import \"fmt\"

func square(n int) int {
\ts := n * n
\treturn s
}

func main() {
\ttotal := 0
\tfor i := 1; i <= 3; i++ {
\t\ttotal += square(i)
\t}
\tfmt.Println(\"total\", total)
}
";

/// `return s` in [`MAIN`], 1-based as breakpoints are given.
const RETURN: u64 = 7;
/// `func main()`, 0-based as a run marker's line.
const MAIN_LINE: u32 = 9;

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

fn local(state: &Value, name: &str) -> i64 {
    state["locals"]
        .as_array()
        .and_then(|l| l.iter().find(|v| v["name"] == name))
        .and_then(|v| v["value"].as_str())
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("no local {name}: {state}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_debugs_a_run_marker_on_the_host() {
    use ferris_idea_remote::{LiveProject, Timing, inprocess::InProcessProject};
    if !ready() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("ferris-idea-mcp-rstart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let project = dir.join("project");
    std::fs::write(project.join("go.mod"), "module sq\n\ngo 1.21\n").unwrap();
    std::fs::write(project.join("main.go"), MAIN).unwrap();
    // A launch runs the project's code on the host (`SPEC-0322` behaviour 5, AK-5).
    ferris_idea_core::trust::trust_for_process(&project);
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
        "start-host",
        &project,
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let live = LiveProject::start(Box::new(opened), Timing::default());
    live.publish();
    let folder = project.display().to_string();
    let args = json!({
        "host": "start-host", "folder": folder, "doc": "main.go", "line": MAIN_LINE,
        "breakpoints": [{ "path": "main.go", "line": RETURN }], "wait_seconds": 120,
    });

    // The plan by default: Delve for the Go program, the host's folder, nothing started.
    let (mut without, _root) = connect_full(&[], None, None).await;
    let plan = json_text(&without.call("remote_debug_start", args.clone()).await);
    assert_eq!(plan["dry_run"], true, "{plan}");
    assert_eq!(plan["plan"]["kind"], "go", "{plan}");
    assert_eq!(plan["plan"]["adapter"], "dlv", "{plan}");
    assert_eq!(plan["plan"]["root"], folder.as_str(), "{plan}");
    let sessions = json_text(&without.call("debug_sessions", json!({})).await);
    assert_eq!(sessions["sessions"], json!([]), "{sessions}");

    // Started, without the `debug` right: refused before anything runs on the host.
    let mut start = args.clone();
    start["dry_run"] = json!(false);
    let refused = without.call("remote_debug_start", start.clone()).await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("not granted"), "{refused}");

    // With the right: the stop at the breakpoint, in the host's folder.
    let (mut client, _root) = connect_full(&[ferris_idea_core::Grant::Debug], None, None).await;
    let started = json_text(&client.call("remote_debug_start", start).await);
    let session = started["session"]
        .as_u64()
        .unwrap_or_else(|| panic!("{started}"));
    let state = &started["state"];
    assert_eq!(state["state"], "stopped", "{started}");
    assert_eq!(state["frames"][0]["line"], RETURN, "{started}");
    assert!(
        state["frames"][0]["path"]
            .as_str()
            .is_some_and(|p| p == project.join("main.go").to_str().unwrap()),
        "{started}"
    );
    assert_eq!(local(state, "s"), 1, "{started}");
    let frame = state["frames"][0]["id"].clone();

    // The session answers to the debug tools.
    let evaluated = json_text(
        &client
            .call(
                "debug_evaluate",
                json!({ "session": session, "expression": "n*10", "frame": frame }),
            )
            .await,
    );
    assert_eq!(evaluated["value"], "10", "{evaluated}");
    let resumed = json_text(
        &client
            .call(
                "debug_resume",
                json!({ "session": session, "action": "continue", "wait_seconds": 60 }),
            )
            .await,
    );
    assert_eq!(resumed["state"]["state"], "stopped", "{resumed}");
    assert_eq!(local(&resumed["state"], "s"), 4, "{resumed}");
    let stopped = client
        .call("debug_stop", json!({ "session": session }))
        .await;
    assert!(!is_error(&stopped), "{stopped}");
    let gone = client
        .call(
            "debug_evaluate",
            json!({ "session": session, "expression": "n" }),
        )
        .await;
    assert!(is_error(&gone), "{gone}");

    live.disconnect();
    let _ = std::fs::remove_dir_all(&dir);
}
