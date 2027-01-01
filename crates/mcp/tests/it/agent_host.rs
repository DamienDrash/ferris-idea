//! SPEC-0348 AK-5: the agent host over MCP — `agent_host_list`, a dry run by default, the
//! `agents` right for everything that acts, and a whole turn with a permission request against a
//! fake ACP agent (a shell script: no model, no network, no credentials).

use ferris_idea_core::Grant;
use ferris_idea_core::agent_host::host_file;
use ferris_idea_core::agent_keeper::{self, AtClose};
use serde_json::json;

use super::protocol::{connect_exact, error_message, is_error, json_text};

/// A window whose person allows every question, and counts them (SPEC-0349 behaviour 7: an
/// approval is asked of the person every time).
#[derive(Default)]
struct ApprovingWindow {
    asked: std::sync::Mutex<Vec<ferris_idea_mcp::window::PermissionRequest>>,
}

impl ferris_idea_mcp::window::Window for ApprovingWindow {
    fn ask(
        &self,
        request: ferris_idea_mcp::window::PermissionRequest,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PermissionAnswer>,
    ) {
        self.asked.lock().unwrap().push(request);
        let _ = reply.send(ferris_idea_mcp::window::PermissionAnswer::AllowOnce);
    }
    fn pending_work(
        &self,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>,
    ) {
        let _ = reply.send(ferris_idea_mcp::window::PendingWork::default());
    }
    fn quit(
        &self,
        _mode: ferris_idea_mcp::window::QuitMode,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        let _ = reply.send(Err("not in this test".into()));
    }
}

/// Whether hosted agents can be started here: always on macOS; elsewhere only where the sandbox
/// can be applied (`SPEC-0348` v4 behaviour 40), else the test only says why it ends early.
pub(crate) fn hostable() -> bool {
    #[cfg(target_os = "linux")]
    launcher_beside_the_tests();
    match ferris_idea_core::agent_host::sandbox_ready() {
        Ok(()) => true,
        Err(why) => {
            if cfg!(target_os = "macos") {
                panic!("macOS always has a sandbox: {why}");
            }
            eprintln!("no agent is started here, its sandbox cannot be applied: {why}");
            false
        }
    }
}

/// A test fixture below `crates/` (the fake agents) by its real path: inside the sandbox's new
/// root only the fixtures folder exists, not `crates/mcp/..` on the way to it.
pub(crate) fn fixture(below_crates: &str) -> String {
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/../");
    std::fs::canonicalize(format!("{crates}{below_crates}"))
        .unwrap()
        .display()
        .to_string()
}

/// Cargo builds the launcher into `target/<profile>/` and this test program into a folder below
/// it (`deps/`, or `build/<package>/<hash>/out/` with Cargo's newer layout), while the product
/// uses only the launcher beside its own executable (SPEC-0347 behaviour 15). When the launcher
/// was built (`cargo build -p ferris-idea-sandbox`, or a workspace build), it is linked beside the
/// test program, so the tests take the product's path; the rule stays as is.
#[cfg(target_os = "linux")]
fn launcher_beside_the_tests() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(here) = exe.parent() else {
        return;
    };
    let beside = here.join(ferris_idea_sandbox::LAUNCHER);
    let built = here
        .ancestors()
        .skip(1)
        .map(|d| d.join(ferris_idea_sandbox::LAUNCHER))
        .find(|l| l.is_file());
    if let (false, Some(built)) = (beside.exists(), built) {
        // Another test may have linked it at the same time.
        let _ = std::os::unix::fs::symlink(built, &beside);
    }
}

/// Writes `agent-host.toml` beside the test's grant file, outside the workspace.
fn configure(root: &std::path::Path) {
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    std::fs::write(
        file,
        format!(
            "max_agents = 1\n\n[[agent]]\nid = \"fake\"\nname = \"Fake agent\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();
}

#[tokio::test]
async fn agent_host_list_shows_the_configuration_and_no_agents() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["agents"], json!([]), "{list}");
    assert_eq!(list["hosted"], json!([]));
    assert_eq!(list["max_agents"], 2);
    assert!(
        list["config_file"]
            .as_str()
            .unwrap()
            .ends_with(".agent-host.toml"),
        "{list}"
    );
    assert!(
        list["states"]
            .as_array()
            .unwrap()
            .contains(&json!("unknown"))
    );
    configure(&root);
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["agents"][0]["id"], "fake", "{list}");
    assert_eq!(list["max_agents"], 1);
    // An unknown agent is refused with the configured ones.
    let refused = client
        .call("agent_host_start", json!({"agent": "other"}))
        .await;
    assert!(error_message(&refused).contains("`fake`"), "{refused}");
}

#[tokio::test]
async fn agent_host_start_is_a_dry_run_by_default_and_needs_the_agents_right() {
    let (mut client, root) = connect_exact(&[Grant::Run, Grant::Settings], |s, _| s).await;
    configure(&root);
    let dry = json_text(
        &client
            .call("agent_host_start", json!({"agent": "fake"}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["plan"]["program"], "/bin/sh");
    assert_eq!(dry["offered"]["fs"], false);
    assert_eq!(dry["offered"]["mcp_servers"], json!([]));
    // SPEC-0348 v4 behaviour 40: the dry run shows the sandbox the agent would run in.
    let canon_root = std::fs::canonicalize(&root).unwrap();
    assert_eq!(
        dry["sandbox"]["policy"]["write"],
        json!([canon_root]),
        "{dry}"
    );
    assert_eq!(dry["sandbox"]["policy"]["hosts"], json!([]));
    assert_eq!(dry["sandbox"]["problems"], json!([]));
    assert_eq!(
        dry["sandbox"]["ready"],
        ferris_idea_core::agent_host::sandbox_ready().is_ok()
    );
    let names = dry["plan"]["env_names"].as_array().unwrap();
    assert!(names.iter().all(|n| n != "CARGO_MANIFEST_DIR"), "{dry}");
    let refused = client
        .call(
            "agent_host_start",
            json!({"agent": "fake", "dry_run": false}),
        )
        .await;
    assert!(is_error(&refused));
    assert!(
        error_message(&refused).starts_with("not granted:"),
        "{refused}"
    );
    for (tool, args) in [
        (
            "agent_host_prompt",
            json!({"id": "fake-1", "text": "hello"}),
        ),
        ("agent_host_read", json!({"id": "fake-1"})),
        (
            "agent_host_respond",
            json!({"id": "fake-1", "request": 1, "cancel": true}),
        ),
        ("agent_host_stop", json!({"id": "fake-1"})),
    ] {
        let r = client.call(tool, args).await;
        assert!(error_message(&r).starts_with("not granted:"), "{tool}: {r}");
    }
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"], json!([]));
}

#[tokio::test]
async fn a_hosted_agent_is_prompted_asks_for_approval_and_is_stopped() {
    if !hostable() {
        return;
    }
    let window = std::sync::Arc::new(ApprovingWindow::default());
    let w = window.clone();
    let (mut client, root) = connect_exact(&[Grant::Agents], move |s, _| s.with_window(w)).await;
    configure(&root);
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let hosted = &started["hosted"];
    assert_eq!(hosted["state"], "waiting_for_input", "{started}");
    assert_eq!(hosted["session_ready"], true);
    // SPEC-0348 v4 behaviour 41: the agent runs in the sandbox, its workspace a write root.
    assert!(
        hosted["sandbox"]["mechanism"] == "macos-seatbelt"
            || hosted["sandbox"]["mechanism"] == "linux-landlock",
        "{started}"
    );
    let id = hosted["id"].as_str().unwrap().to_owned();
    // max_agents = 1: a second start is refused.
    let second = client
        .call(
            "agent_host_start",
            json!({"agent": "fake", "dry_run": false}),
        )
        .await;
    assert!(error_message(&second).contains("stop one"), "{second}");

    let after = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "hello", "wait_seconds": 10}),
            )
            .await,
    );
    assert_eq!(after["hosted"]["state"], "idle", "{after}");
    let read = json_text(&client.call("agent_host_read", json!({"id": id})).await);
    let texts: Vec<&str> = read["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["text"].as_str().unwrap())
        .collect();
    assert!(texts.contains(&"echo: hello"), "{read}");
    let since = read["next_since"].as_u64().unwrap();

    // A permission request waits; allow_always is refused, allow_once goes through.
    let asked = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "needs-approval", "wait_seconds": 10}),
            )
            .await,
    );
    let hosted = &asked["hosted"];
    assert_eq!(hosted["state"], "waiting_for_approval", "{asked}");
    let request = &hosted["pending_approvals"][0];
    assert_eq!(request["title"], "Write notes.txt");
    let always = request["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "allow_always")
        .unwrap();
    assert_eq!(always["allowed"], false);
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"][0]["state"], "waiting_for_approval", "{list}");
    // SPEC-0393 behaviour 32: whether the agent's project has a window.
    assert_eq!(list["hosted"][0]["window"], true, "{list}");
    agent_keeper::window_closed(&root, AtClose::Keep);
    let kept = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(kept["hosted"][0]["window"], false, "{kept}");
    assert_eq!(kept["hosted"][0]["state"], "waiting_for_approval", "{kept}");
    agent_keeper::window_opened(&root);
    assert!(
        list["notices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["state"] == "waiting_for_approval"),
        "{list}"
    );
    // A reason goes only with a rejection (SPEC-0363 behaviour 79); nobody was asked.
    let with_reason = client
        .call(
            "agent_host_respond",
            json!({"id": id, "request": request["request"], "option_id": "allow", "reason": "because"}),
        )
        .await;
    assert!(
        error_message(&with_reason).contains("goes only with an option of kind `reject"),
        "{with_reason}"
    );
    assert!(window.asked.lock().unwrap().is_empty());
    let refused = client
        .call(
            "agent_host_respond",
            json!({"id": id, "request": request["request"], "option_id": "always"}),
        )
        .await;
    assert!(
        error_message(&refused).contains("standing approval"),
        "{refused}"
    );
    let answered = json_text(
        &client
            .call(
                "agent_host_respond",
                json!({"id": id, "request": request["request"], "option_id": "allow"}),
            )
            .await,
    );
    assert!(
        answered["answered"]
            .as_str()
            .unwrap()
            .contains("allow_once")
    );
    // The person was asked for exactly this approval (SPEC-0349 behaviour 7).
    let asked = window.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].right, "approve");
    assert!(asked[0].meaning.contains("Write notes.txt"), "{asked:?}");
    let read = json_text(
        &client
            .call(
                "agent_host_read",
                json!({"id": id, "since": since, "wait_seconds": 10, "until": ["idle"]}),
            )
            .await,
    );
    assert_eq!(read["hosted"]["state"], "idle", "{read}");
    assert!(
        read["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "message" && e["text"] == "approved"),
        "{read}"
    );
    assert!(
        read["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["seq"].as_u64().unwrap() > since)
    );

    let stopped = json_text(&client.call("agent_host_stop", json!({"id": id})).await);
    assert_eq!(stopped["hosted"]["state"], "done", "{stopped}");
    assert_eq!(stopped["hosted"]["exited"], true);
    // The changing calls went to the agent log.
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(log.contains("agent_host_start"), "{log}");
    assert!(log.contains("agent_host_respond"), "{log}");
}

/// SPEC-0348 v2 AK-7: `agent_host_changes` lists what a turn changed (also a file a command
/// created), shows the diff and undoes only with `write`; an edit request carries its diff, and
/// a refused edit is no change.
#[tokio::test]
async fn agent_host_changes_lists_diffs_and_undoes_a_turn() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    configure(&root);
    std::fs::write(root.join("notes.txt"), "hello\n").unwrap();
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let none = client.call("agent_host_changes", json!({"id": id})).await;
    assert!(error_message(&none).contains("no turn yet"), "{none}");

    let asked = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "edit-twice", "wait_seconds": 10}),
            )
            .await,
    );
    let request = &asked["hosted"]["pending_approvals"][0];
    assert_eq!(request["diffs"][0]["path"], "notes.txt", "{asked}");
    assert_eq!(request["diffs"][0]["new_text"], "hello world\n");
    let mut marked = false;
    for _ in 0..2 {
        let read = json_text(
            &client
                .call("agent_host_read", json!({"id": id, "wait_seconds": 10}))
                .await,
        );
        let Some(p) = read["hosted"]["pending_approvals"]
            .as_array()
            .unwrap()
            .first()
            .cloned()
        else {
            break;
        };
        marked |= p["similar_refused"] == 1;
        client
            .call(
                "agent_host_respond",
                json!({"id": id, "request": p["request"], "option_id": "reject"}),
            )
            .await;
    }
    assert!(marked, "the repeated edit carries the mark of the refusal");
    let read = json_text(
        &client
            .call("agent_host_read", json!({"id": id, "wait_seconds": 10}))
            .await,
    );
    assert_eq!(read["hosted"]["state"], "idle", "{read}");
    let refused = json_text(&client.call("agent_host_changes", json!({"id": id})).await);
    assert_eq!(refused["files"], json!([]), "{refused}");

    client
        .call(
            "agent_host_prompt",
            json!({"id": id, "text": "write-files", "wait_seconds": 10}),
        )
        .await;
    let changes = json_text(
        &client
            .call("agent_host_changes", json!({"id": id, "diff": true}))
            .await,
    );
    assert_eq!(changes["turn"], 2, "{changes}");
    let paths: Vec<&str> = changes["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, vec!["Built.class"], "{changes}");
    assert!(
        changes["diff"]
            .as_str()
            .unwrap()
            .contains("Binary or unrecorded file Built.class"),
        "{changes}"
    );
    let dry = json_text(
        &client
            .call("agent_host_changes", json!({"id": id, "undo": true}))
            .await,
    );
    assert_eq!(dry["undo"]["dry_run"], true, "{dry}");
    assert_eq!(dry["undo"]["blockers"], json!([]));
    assert_eq!(dry["undo"]["would_put_back"], json!(["Built.class"]));
    let no_write = client
        .call(
            "agent_host_changes",
            json!({"id": id, "undo": true, "dry_run": false}),
        )
        .await;
    assert!(is_error(&no_write), "{no_write}");
    assert!(root.join("Built.class").exists());
    client.call("agent_host_stop", json!({"id": id})).await;
}

/// SPEC-0348 v2 AK-7: with `write`, the newest turn is undone through MCP.
#[tokio::test]
async fn agent_host_changes_undoes_with_the_write_right() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents, Grant::Write], |s, _| s).await;
    configure(&root);
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    client
        .call(
            "agent_host_prompt",
            json!({"id": id, "text": "write-files", "wait_seconds": 10}),
        )
        .await;
    assert!(root.join("notes.txt").exists());
    let undone = json_text(
        &client
            .call(
                "agent_host_changes",
                json!({"id": id, "undo": true, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(undone["undone"], true, "{undone}");
    assert!(!root.join("notes.txt").exists());
    assert!(!root.join("Built.class").exists());
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(log.contains("agent_host_changes"), "{log}");
    client.call("agent_host_stop", json!({"id": id})).await;
}

/// SPEC-0357 AK-4: `agent_host_detect` lists installed ACP programs, needs no right and never
/// adds one.
#[tokio::test]
async fn agent_host_detect_lists_programs_and_adds_nothing() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let detected = json_text(&client.call("agent_host_detect", json!({})).await);
    assert!(detected["found"].is_array(), "{detected}");
    assert!(
        detected["adding"]
            .as_str()
            .unwrap()
            .contains("only the person"),
        "{detected}"
    );
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    assert!(!file.exists(), "detecting writes no configuration");
}

/// `SPEC-0348` v3 AK-10: `agent_host_list` answers the sign-in methods, then the modes, models
/// and title; `agent_host_configure` switches the mode and answers what the agent reports.
#[tokio::test]
async fn modes_models_and_sign_in_over_mcp() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    std::fs::write(
        file,
        format!(
            "[[agent]]\nid = \"v3\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            fixture("core/tests/fixtures/fake-acp-agent-v3.sh")
        ),
    )
    .unwrap();
    let started = json_text(
        &client
            .call("agent_host_start", json!({"agent": "v3", "dry_run": false}))
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    let h = &list["hosted"][0];
    assert_eq!(h["needs_sign_in"], true, "{list}");
    assert_eq!(h["auth_methods"][0]["id"], "browser");
    assert_eq!(h["ide_tools"], false);
    // Signing in is the person's, in the window; here the shared host stands in for it.
    let host = ferris_idea_core::agent_host::shared(&root);
    host.sign_in(&id, "browser").unwrap();
    host.wait(&id, std::time::Duration::from_secs(10), |s| s.session_ready)
        .unwrap();
    let changed = json_text(
        &client
            .call("agent_host_configure", json!({"id": id, "mode": "code"}))
            .await,
    );
    assert_eq!(changed["current_mode"], "code", "{changed}");
    let refused = client
        .call("agent_host_configure", json!({"id": id, "model": "huge"}))
        .await;
    assert!(is_error(&refused), "{refused}");
    client
        .call(
            "agent_host_prompt",
            json!({"id": id, "text": "Tidy the imports", "wait_seconds": 10}),
        )
        .await;
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    let h = &list["hosted"][0];
    assert_eq!(h["title"], "Tidy the imports", "{list}");
    assert_eq!(h["models"].as_array().unwrap().len(), 2);
    client.call("agent_host_stop", json!({"id": id})).await;
    drop(host);
}

/// `SPEC-0349` v2 behaviour 6: an agent the person started in the window (no conductor among the
/// callers) is read and stopped by a caller holding the `agents` right.
#[tokio::test]
async fn an_agent_started_in_the_window_is_steered_with_the_agents_right() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    let host = ferris_idea_core::agent_host::shared(&root);
    let def = ferris_idea_core::agent_host::AgentDef {
        id: "fake".into(),
        name: None,
        command: "/bin/sh".into(),
        args: vec![fixture("core/tests/fixtures/fake-acp-agent.sh")],
        env: Vec::new(),
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: true,
        adapter: Default::default(),
    };
    let plan = ferris_idea_core::agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 2).unwrap();
    let read = client
        .call(
            "agent_host_read",
            json!({"id": id, "wait_seconds": 5, "until": ["waiting_for_input"]}),
        )
        .await;
    assert!(!is_error(&read), "the window's agent is read: {read}");
    let stopped = client.call("agent_host_stop", json!({"id": id})).await;
    assert!(!is_error(&stopped), "and stopped: {stopped}");
    drop(host);
}

/// `SPEC-0357` v2 AK-9: `agent_host_list` answers the Claude Code sessions of the window, with the
/// title masked and the mode Claude Code reports.
#[tokio::test]
async fn agent_host_list_answers_the_claude_code_sessions_of_the_window() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let registry = ferris_idea_core::terminal_agents::shared(&root);
    let settings = root.with_extension("terminal-agent-settings");
    std::fs::create_dir_all(&settings).unwrap();
    let started = registry
        .start(
            &settings,
            ferris_idea_core::terminal_agents::Mode::Plan,
            None,
        )
        .unwrap();
    let events = started.args[1].replace(".settings.json", ".events");
    std::fs::write(
        &events,
        "{\"hook_event_name\":\"UserPromptSubmit\",\"permission_mode\":\"plan\",\"prompt\":\"use API_TOKEN=abcdef0123456789abcdef now\"}\n",
    )
    .unwrap();
    registry.poll(0);
    // v3 behaviour 25: a session of an earlier run, offered to continue, title masked.
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/claude-code-sessions.json"),
        r#"[{"session":"earlier-1","title":"set API_TOKEN=abcdef0123456789abcdef","mode":"manual"},
            {"session":"bad id","title":"x","mode":"manual"}]"#,
    )
    .unwrap();
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    let earlier = list["resumable_sessions"].as_array().unwrap();
    assert_eq!(earlier.len(), 1, "{list}");
    assert_eq!(earlier[0]["session"], "earlier-1");
    assert!(
        !earlier[0]["title"]
            .as_str()
            .unwrap()
            .contains("abcdef0123456789")
    );
    let t = &list["terminal_sessions"][0];
    assert_eq!(t["id"], started.id, "{list}");
    assert_eq!(t["state"], "working");
    // Hand test 221 finding f: the window's status and sentence, as for `hosted`.
    assert_eq!(t["status"], "Working", "{t}");
    assert_eq!(t["status_sentence"], "Claude Code is working", "{t}");
    assert!(t["since"].as_u64().is_some(), "{t}");
    assert_eq!(t["reported_mode"], "plan");
    assert_eq!(t["chosen_mode"], "Plan");
    assert!(
        !t["title"].as_str().unwrap().contains("abcdef0123456789"),
        "the title is masked: {t}"
    );
    drop(started);
    drop(registry);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0363 AK-22 (MCP part), behaviour 37: `agent_host_configure` refuses a mode without
/// questions and switches to a mode that asks.
#[tokio::test]
async fn agent_host_configure_refuses_no_questions_modes() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    std::fs::write(
        host_file(&root.with_extension("agent-permissions.toml")),
        format!(
            "[[agent]]\nid = \"codex\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            fixture("workbench/tests/fixtures/fake-acp-full-access.sh")
        ),
    )
    .unwrap();
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "codex", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let host = ferris_idea_core::agent_host::shared(&root);
    host.wait(&id, std::time::Duration::from_secs(10), |s| {
        !s.auth_methods.is_empty()
    })
    .unwrap();
    host.sign_in(&id, "browser").unwrap();
    host.wait(&id, std::time::Duration::from_secs(10), |s| s.session_ready)
        .unwrap();
    let asks = json_text(
        &client
            .call("agent_host_configure", json!({"id": id, "mode": "auto"}))
            .await,
    );
    assert_eq!(asks["current_mode"], "auto", "{asks}");
    let refused = client
        .call(
            "agent_host_configure",
            json!({"id": id, "mode": "full-access"}),
        )
        .await;
    let why = error_message(&refused);
    assert!(
        why.contains("refused") && why.contains("person"),
        "{refused}"
    );
    assert_eq!(
        host.snapshot(&id).unwrap().current_mode.as_deref(),
        Some("auto")
    );
    client.call("agent_host_stop", json!({"id": id})).await;
}

/// `SPEC-0368` AK-18 (agents' part): a session on the person's Claude plan, hosted as
/// `claude-plan`, is listed by `ai_sessions` as kind `claude_plan`; agents cannot prompt it,
/// answer its approvals or queue into it, even with the `agents` right (behaviour 36, D3); it
/// can still be read and stopped.
#[tokio::test]
async fn agents_cannot_prompt_answer_or_queue_into_a_plan_session() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    let host = ferris_idea_core::agent_host::shared(&root);
    let def = ferris_idea_core::agent_host::AgentDef {
        id: "claude-plan".into(),
        name: Some("Claude Agent".into()),
        command: "/bin/sh".into(),
        args: vec![fixture("core/tests/fixtures/fake-acp-agent.sh")],
        env: Vec::new(),
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: true,
        adapter: Default::default(),
    };
    let plan = ferris_idea_core::agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    let id = host.start(&def, plan, 2).unwrap();
    let read = client
        .call(
            "agent_host_read",
            json!({"id": id, "wait_seconds": 5, "until": ["waiting_for_input"]}),
        )
        .await;
    assert!(!is_error(&read), "{read}");
    let sessions = json_text(&client.call("ai_sessions", json!({})).await);
    let kinds: Vec<String> = sessions["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["id"] == id)
        .map(|s| s["kind"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(kinds, ["claude_plan"], "{sessions}");
    let prompt = client
        .call("agent_host_prompt", json!({"id": id, "text": "hi"}))
        .await;
    assert!(is_error(&prompt), "{prompt}");
    assert!(error_message(&prompt).contains("Claude plan"), "{prompt}");
    let respond = client
        .call(
            "agent_host_respond",
            json!({"id": id, "request": 1, "option_id": "allow"}),
        )
        .await;
    assert!(error_message(&respond).contains("Claude plan"), "{respond}");
    let queued = client
        .call(
            "ai_queue",
            json!({"action": "add", "session": id, "text": "hi"}),
        )
        .await;
    assert!(error_message(&queued).contains("Claude plan"), "{queued}");
    let stopped = client.call("agent_host_stop", json!({"id": id})).await;
    assert!(!is_error(&stopped), "{stopped}");
    drop(host);
}

/// SPEC-0368 AK-18, behaviours 34–36: `claude_plan` reads, `claude_plan_check` checks the
/// stand-in `claude` now and answers without the account's email address or organisation,
/// `claude_plan_stop` needs `agents` and refuses an unknown session and one that is no plan
/// session.
// The stand-in `claude` is a shell script, which Windows never starts as a program.
#[cfg(unix)]
#[tokio::test]
async fn claude_plan_tools_answer_and_refuse() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("ferris-idea-claude-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let claude = dir.join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\ncase \"$1\" in\n--version) echo '2.1.334 (Claude Code)';;\nauth) echo '{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"apiProvider\":\"firstParty\",\"subscriptionType\":\"max\",\"email\":\"someone@example.com\",\"orgName\":\"Example Org\"}';;\nesac\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o700)).unwrap();
    let settings = dir.join("settings.toml");
    std::fs::write(
        &settings,
        format!(
            "[ai]\nclaude_backend = \"plan\"\nclaude_program = \"{}\"\n",
            claude.display()
        ),
    )
    .unwrap();
    let file = settings.clone();
    let (mut client, root) = connect_exact(&[], move |s, _| s.with_ide_settings_file(file)).await;

    let read = json_text(&client.call("claude_plan", json!({})).await);
    assert_eq!(read["backend"], "plan", "{read}");
    assert_eq!(read["max_sessions"], 2, "{read}");

    let checked = client.call("claude_plan_check", json!({})).await;
    assert!(!is_error(&checked), "{checked}");
    let text = checked.to_string();
    assert!(!text.contains("someone@example.com"), "no email: {text}");
    assert!(!text.contains("Example Org"), "no organisation: {text}");
    let checked = json_text(&checked);
    assert_eq!(checked["program"]["version"], "2.1.334", "{checked}");
    assert_eq!(checked["program"]["supported"], true, "{checked}");
    assert_eq!(checked["sign_in"]["logged_in"], true, "{checked}");
    assert_eq!(checked["sign_in"]["method"], "claude.ai", "{checked}");
    assert!(checked["last_error"].is_null(), "{checked}");
    // After the check, `claude_plan` answers from it.
    let read = json_text(&client.call("claude_plan", json!({})).await);
    assert_eq!(read["program"]["version"], "2.1.334", "{read}");

    // Without `agents` nothing is stopped.
    let stop = client
        .call("claude_plan_stop", json!({"id": "nobody"}))
        .await;
    assert!(is_error(&stop), "{stop}");

    let (mut agents, root2) = connect_exact(&[Grant::Agents], |s, _| s).await;
    let unknown = agents
        .call("claude_plan_stop", json!({"id": "nobody"}))
        .await;
    assert!(is_error(&unknown), "{unknown}");
    // The rest starts hosted agents: only where their sandbox can be applied.
    if !hostable() {
        return;
    }
    let host = ferris_idea_core::agent_host::shared(&root2);
    let start = |id: &str| {
        let def = ferris_idea_core::agent_host::AgentDef {
            id: id.into(),
            name: None,
            command: "/bin/sh".into(),
            args: vec![fixture("core/tests/fixtures/fake-acp-agent.sh")],
            env: Vec::new(),
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: Default::default(),
        };
        let plan =
            ferris_idea_core::agent_host::plan(&def, &root2, |n| std::env::var_os(n)).unwrap();
        host.start(&def, plan, 4).unwrap()
    };
    let other = start("fake");
    let refused = agents.call("claude_plan_stop", json!({"id": other})).await;
    assert!(
        error_message(&refused).contains("no plan session"),
        "{refused}"
    );
    let plan = start("claude-plan");
    let listed = json_text(&agents.call("claude_plan", json!({})).await);
    let ids: Vec<&str> = listed["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [plan.as_str()], "only plan sessions: {listed}");
    let until = |state: &str| json!({"id": plan, "wait_seconds": 10, "until": [state]});
    let read = agents
        .call("agent_host_read", until("waiting_for_input"))
        .await;
    assert!(!is_error(&read), "{read}");
    // Nothing runs: refused, as Stop is not offered then.
    let idle = agents.call("claude_plan_stop", json!({"id": plan})).await;
    assert!(error_message(&idle).contains("runs no turn"), "{idle}");
    // A running turn is stopped and the session stays.
    host.prompt(&plan, "needs-approval").unwrap();
    let read = agents
        .call("agent_host_read", until("waiting_for_approval"))
        .await;
    assert!(!is_error(&read), "{read}");
    let stopped = agents.call("claude_plan_stop", json!({"id": plan})).await;
    assert!(!is_error(&stopped), "{stopped}");
    assert_eq!(json_text(&stopped)["stopped"], plan);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while host.snapshot(&plan).unwrap().last_stop_reason.as_deref() != Some("cancelled") {
        assert!(std::time::Instant::now() < end, "the turn ends cancelled");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(!host.snapshot(&plan).unwrap().exited, "the session stays");
    let _ = host.stop(&other);
    let _ = host.stop(&plan);
    drop(root);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0368 AK-33 (v2.5, behaviour 35): `claude_plan` answers `agent_sign_in`, `features` and
/// `next_step` from the function of behaviour 3, and never the assigned entry's handle or name.
// The stand-in `claude` is a shell script, which Windows never starts as a program.
#[cfg(unix)]
#[tokio::test]
async fn claude_plan_reports_agent_sign_in() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("ferris-idea-claude-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let claude = dir.join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\ncase \"$1\" in\n--version) echo '2.1.334 (Claude Code)';;\nauth) echo '{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"apiProvider\":\"firstParty\",\"subscriptionType\":\"max\"}';;\nesac\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o700)).unwrap();
    let settings = dir.join("settings.toml");
    std::fs::write(
        &settings,
        format!(
            "[ai]\nsubscription = \"claude\"\nclaude_backend = \"plan\"\nclaude_program = \"{}\"\n",
            claude.display()
        ),
    )
    .unwrap();
    let file = settings.clone();
    let (mut client, _root) = connect_exact(&[], move |s, _| s.with_ide_settings_file(file)).await;

    // Before the first check there is no line and no step.
    let read = json_text(&client.call("claude_plan", json!({})).await);
    assert!(read["features"]["chat"].is_null(), "{read}");
    assert!(read["next_step"].is_null(), "{read}");

    // Signed in with the plan and no token assigned: on a system that needs the token the agent
    // needs it and the step is Connect; elsewhere it needs none.
    let checked = json_text(&client.call("claude_plan_check", json!({})).await);
    assert_eq!(checked["features"]["chat"]["state"], "ready", "{checked}");
    assert_eq!(checked["features"]["chat"]["line"], "Ready.", "{checked}");
    if ferris_idea_ai::setup::TOKEN_REQUIRED {
        assert_eq!(checked["agent_sign_in"], "missing", "{checked}");
        assert_eq!(checked["features"]["agent"]["state"], "needs", "{checked}");
        assert_eq!(checked["next_step"], "connect", "{checked}");
    } else {
        assert_eq!(checked["agent_sign_in"], "not_needed", "{checked}");
        assert_eq!(checked["features"]["agent"]["state"], "ready", "{checked}");
        assert!(checked["next_step"].is_null(), "{checked}");
    }

    // With an entry assigned beside the settings file the agent is ready; the handle never shows.
    std::fs::write(
        dir.join(ferris_idea_ai::setup::ASSIGNMENT_FILE),
        "handle = \"vlt_k3y9assigned\"\n",
    )
    .unwrap();
    let assigned = client.call("claude_plan", json!({})).await;
    assert!(
        !assigned.to_string().contains("vlt_k3y9assigned"),
        "{assigned}"
    );
    let assigned = json_text(&assigned);
    assert_eq!(assigned["agent_sign_in"], "assigned", "{assigned}");
    assert_eq!(
        assigned["features"]["agent"]["state"], "ready",
        "{assigned}"
    );
    // The line names the token only where the system needs it (behaviour 3).
    let ready = if ferris_idea_ai::setup::TOKEN_REQUIRED {
        "Ready, with a sign-in token for this project."
    } else {
        "Ready."
    };
    assert_eq!(assigned["features"]["agent"]["line"], ready, "{assigned}");
    assert!(assigned["next_step"].is_null(), "{assigned}");
    let _ = std::fs::remove_dir_all(&dir);
}

async fn ask_shared_config(client: &mut super::protocol::Client, id: &str) {
    let after = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "shared-config", "wait_seconds": 10}),
            )
            .await,
    );
    assert_eq!(after["hosted"]["state"], "idle", "{after}");
}

/// SPEC-0348 AK-18 (v5.7 behaviour 45, SPEC-0346 v2 behaviour 19): the project's rules and
/// skills reach a hosted agent once, ahead of its first prompt; a section with a secret is
/// withheld, hooks are neither run nor passed, and `no_shared_config` switches it off.
#[tokio::test]
async fn a_hosted_agent_gets_the_shared_rules_and_skills_once() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    let token = format!("ghp_{}", "a".repeat(36));
    for (rel, text) in [
        (
            "AGENTS.md",
            format!(
                "# Checks\nAlways run the frobnicate check.\n\n# Deploy\nPush with {token}.\n"
            ),
        ),
        (
            ".claude/skills/release-notes/SKILL.md",
            "---\nname: release-notes\ndescription: Writes release notes.\n---\nSteps.\n".into(),
        ),
        (
            ".claude/settings.json",
            r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"touch hook-ran"}]}]}}"#.into(),
        ),
    ] {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    configure(&root);
    let said = |read: &serde_json::Value| -> Vec<String> {
        read["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["text"].as_str().unwrap().to_owned())
            .collect()
    };

    let dry = json_text(
        &client
            .call("agent_host_start", json!({"agent": "fake"}))
            .await,
    );
    let shared = &dry["shared_config"];
    assert_eq!(shared["passed"], true, "{dry}");
    assert_eq!(
        (shared["rules"].as_u64(), shared["skills"].as_u64()),
        (Some(1), Some(1))
    );
    assert_eq!(shared["withheld"], 1, "{dry}");
    assert_eq!(shared["hooks_not_run"], 1, "{dry}");
    assert!(shared.get("text").is_none(), "{dry}");
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        started["hosted"]["shared_config"]["passed"], true,
        "{started}"
    );
    ask_shared_config(&mut client, &id).await;
    ask_shared_config(&mut client, &id).await;
    let read = json_text(&client.call("agent_host_read", json!({"id": id})).await);
    let texts = said(&read);
    let replies: Vec<&String> = texts.iter().filter(|t| t.starts_with("rules=")).collect();
    assert_eq!(
        replies,
        [
            "rules=yes skills=yes ghp=no hook=no",
            "rules=no skills=no ghp=no hook=no"
        ],
        "{read}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("passes the shared agent configuration")
                && t.contains("`AGENTS.md`")
                && t.contains("1 section(s) withheld")),
        "{read}"
    );
    assert!(!root.join("hook-ran").exists(), "a hook ran");
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"][0]["shared_config"]["passed"], true, "{list}");
    client.call("agent_host_stop", json!({"id": id})).await;

    // Switched off for this agent: nothing is passed, and the log says why.
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("no_shared_config = [\"fake\"]\n{text}")).unwrap();
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        started["hosted"]["shared_config"]["passed"], false,
        "{started}"
    );
    ask_shared_config(&mut client, &id).await;
    let read = json_text(&client.call("agent_host_read", json!({"id": id})).await);
    let texts = said(&read);
    assert!(
        texts.contains(&"rules=no skills=no ghp=no hook=no".to_owned()),
        "{read}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("switched off for this agent")),
        "{read}"
    );
    assert!(!root.join("hook-ran").exists(), "a hook ran");
    client.call("agent_host_stop", json!({"id": id})).await;
}

/// A window that answers vault questions from a script; without a scripted answer the question
/// goes unanswered.
#[derive(Default)]
struct ScriptedWindow {
    answers: std::sync::Mutex<Vec<ferris_idea_mcp::window::PermissionAnswer>>,
    asked: std::sync::Mutex<Vec<ferris_idea_mcp::window::PermissionRequest>>,
}

impl ferris_idea_mcp::window::Window for ScriptedWindow {
    fn ask(
        &self,
        request: ferris_idea_mcp::window::PermissionRequest,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PermissionAnswer>,
    ) {
        self.asked.lock().unwrap().push(request);
        if let Some(a) = self.answers.lock().unwrap().pop() {
            let _ = reply.send(a);
        }
    }
    fn pending_work(
        &self,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>,
    ) {
        let _ = reply.send(ferris_idea_mcp::window::PendingWork::default());
    }
    fn quit(
        &self,
        _mode: ferris_idea_mcp::window::QuitMode,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        let _ = reply.send(Err("not in this test".into()));
    }
}

/// SPEC-0348 v5.9 AK-14, SPEC-0353 behaviour 12a: an agent's `env_from_vault` is a
/// `process-env` use per start, asked in the window; unanswered, nothing starts; allowed, the
/// agent's environment has the value and everything that comes back masks it. The vault lies in
/// a temporary folder with an in-memory key store; the value is a made-up dummy.
#[tokio::test]
async fn a_hosted_agent_gets_vault_values_only_after_the_window_allows_them() {
    use ferris_idea_mcp::window::PermissionAnswer;
    use ferris_idea_vault::{KeyStore, MemoryKeyStore};
    if !hostable() {
        return;
    }
    let window = std::sync::Arc::new(ScriptedWindow::default());
    let w = window.clone();
    let keys: std::sync::Arc<dyn KeyStore> = std::sync::Arc::new(MemoryKeyStore::default());
    let (mut client, root) = connect_exact(&[Grant::Vault, Grant::Agents], move |s, root| {
        s.with_vault(root.with_extension("vault"), keys)
            .with_window(w)
    })
    .await;
    let value = "dummy-hosted-env-value-0123456789";
    let stored = json_text(
        &client
            .call(
                "vault_store",
                json!({"name": "api-token", "value": value, "uses": ["process-env"]}),
            )
            .await,
    );
    let handle = stored["handle"].as_str().unwrap().to_owned();
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    std::fs::write(
        file,
        format!(
            "max_agents = 1\n\n[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n[agent.env_from_vault]\nAPI_TOKEN = \"{handle}\"\n",
            fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();

    // The dry run names the variable and the handle and asks nobody.
    let dry = json_text(
        &client
            .call("agent_host_start", json!({"agent": "fake"}))
            .await,
    );
    assert_eq!(dry["plan"]["env_from_vault"]["API_TOKEN"], handle, "{dry}");
    assert!(window.asked.lock().unwrap().is_empty());

    // Unanswered: refused, nothing starts.
    let start = json!({"agent": "fake", "dry_run": false, "wait_seconds": 10});
    let refused = client.call("agent_host_start", start.clone()).await;
    assert!(
        error_message(&refused).starts_with("not granted:"),
        "{refused}"
    );
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"], json!([]), "{list}");

    // Allowed: the agent's environment has the value, and what comes back masks it.
    window
        .answers
        .lock()
        .unwrap()
        .push(PermissionAnswer::AllowOnce);
    let started = client.call("agent_host_start", start).await;
    assert!(!started.to_string().contains(value), "{started}");
    let started = json_text(&started);
    assert_eq!(started["hosted"]["state"], "waiting_for_input", "{started}");
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let asked = window.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 2);
    let meaning = &asked[1].meaning;
    assert!(
        meaning.contains("process-env")
            && meaning.contains("hosted agent `fake`")
            && meaning.contains("reaches no host")
            && meaning.contains("every start asks again"),
        "{meaning}"
    );
    assert!(!format!("{:?}", asked[1]).contains(value));

    client
        .call(
            "agent_host_prompt",
            json!({"id": id, "text": "vault-env", "wait_seconds": 10}),
        )
        .await;
    let read = client.call("agent_host_read", json!({"id": id})).await;
    let shown = read.to_string();
    assert!(!shown.contains(value), "{shown}");
    let hex: String = value.bytes().map(|b| format!("{b:02x}")).collect();
    assert!(!shown.contains(&hex), "{shown}");
    assert!(
        shown.contains("got «vault:api-token» as hex «vault:api-token»"),
        "{shown}"
    );
    assert!(
        shown.contains("values from the vault, allowed by the person for this start: API_TOKEN"),
        "{shown}"
    );
    client.call("agent_host_stop", json!({"id": id})).await;

    let audit = json_text(&client.call("vault_audit", json!({})).await);
    let records = audit["records"].as_array().unwrap();
    let uses: Vec<(&str, &str)> = records
        .iter()
        .filter(|r| r["form"] == "process-env")
        .map(|r| {
            (
                r["result"].as_str().unwrap(),
                r["destination"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(
        uses.contains(&("unanswered", "agent `fake` in its sandbox"))
            && uses.contains(&("used", "agent `fake` in its sandbox")),
        "{uses:?}"
    );
}

/// SPEC-0357 v5.4 behaviour 2a: a server in a process of its own reads Use AI features before
/// each start; while it is off, `agent_host_start` is refused with the reason `ai_off`.
#[tokio::test]
async fn agent_host_start_is_refused_while_ai_features_are_off() {
    let dir = std::env::temp_dir().join(format!("ferris-idea-ai-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = dir.join("settings.toml");
    std::fs::write(&settings, "[ai]\nenabled = false\n").unwrap();
    let file = settings.clone();
    let (mut client, root) = connect_exact(&[Grant::Agents], move |s, _| {
        s.with_ide_settings_file(file).reading_ai_switch()
    })
    .await;
    configure(&root);
    let refused = client
        .call(
            "agent_host_start",
            json!({"agent": "fake", "dry_run": false}),
        )
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(
        error_message(&refused).contains(ferris_idea_core::agent_host::AI_OFF),
        "{refused}"
    );
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"], json!([]), "nothing started");
    if hostable() {
        std::fs::write(&settings, "[ai]\nenabled = true\n").unwrap();
        let started = client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await;
        assert!(!is_error(&started), "on again, it starts: {started}");
        let id = json_text(&started)["hosted"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let _ = client.call("agent_host_stop", json!({"id": id})).await;
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `SPEC-0324` v11 AK-27: a device answers exactly the request it was shown, once, and the
/// transcript names it.
#[tokio::test(flavor = "multi_thread")]
async fn v11_a_device_answers_the_request_it_saw() {
    if !hostable() {
        return;
    }
    let peer = "device:ab12:phone";
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s.for_peer(peer)).await;
    configure(&root);
    let started = json_text(
        &client
            .call(
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false}),
            )
            .await,
    );
    let id = started["hosted"]["id"].as_str().unwrap().to_owned();
    let asked = json_text(
        &client
            .call(
                "agent_host_prompt",
                json!({"id": id, "text": "needs-approval", "wait_seconds": 10}),
            )
            .await,
    );
    let request = &asked["hosted"]["pending_approvals"][0];
    assert_eq!(request["complete"], true, "{asked}");
    let (number, seen) = (
        request["request"].as_u64().unwrap(),
        request["seen"].as_str().unwrap(),
    );
    let mut permissions = ferris_idea_core::AgentPermissions::default();
    permissions.allow.insert(Grant::Agents);
    let ws = ferris_idea_core::Workspace::open(&root).unwrap();
    let server = ferris_idea_mcp::IdeServer::with_permissions(ws, permissions);
    let wrong = server
        .answer_for_device(peer, &id, number, "0", true)
        .await
        .unwrap_err();
    assert!(wrong.contains("look at it again"), "{wrong}");
    server
        .answer_for_device(peer, &id, number, seen, true)
        .await
        .unwrap();
    let again = server
        .answer_for_device(peer, &id, number, seen, true)
        .await
        .unwrap_err();
    assert!(again.contains("no longer waits"), "{again}");
    let read = json_text(
        &client
            .call("agent_host_read", json!({"id": id, "wait_seconds": 10}))
            .await,
    );
    let all = read["entries"].to_string();
    assert!(all.contains("mcp:device-ab12-phone allowed once"), "{all}");
    assert!(all.contains("approved"), "{all}");
    client.call("agent_host_stop", json!({"id": id})).await;
}
