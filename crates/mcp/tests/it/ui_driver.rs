//! The UI driver's MCP tools (`SPEC-0319` behaviours 29 and 32-39) against a window stand-in that
//! runs the real engine on a fixture tree: UISEC-1, UISEC-2, UISEC-3, UISEC-7 (the route's
//! workspace), UISEC-10 (`ui_driver_stop`), UISEC-13, the MCP part of AK-8, and a paired device's
//! calls within its own grants (SPEC-0324 v10 AK-24).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_core::Workspace;
use ferris_idea_mcp::IdeServer;
use ferris_idea_mcp::window::{PermissionAnswer, UiCall, UiCallKind, Window};
use ferris_idea_uidriver::engine::{Engine, Keys};
use ferris_idea_uidriver::trace::AuditFacts;
use ferris_idea_uidriver::{
    AxAction, Effect, KeyPress, Rect, Reply, Role, Semantics, Tree, TreeBuilder,
};
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, WriteHalf};

const WINDOW: u64 = 42;
const SECRET: &str = "hunter2-KNOWN-SECRET";

struct Client {
    write: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<tokio::io::ReadHalf<DuplexStream>>>,
    next_id: u64,
}

impl Client {
    async fn send(&mut self, message: Value) {
        let mut line = serde_json::to_string(&message).unwrap();
        line.push('\n');
        self.write.write_all(line.as_bytes()).await.unwrap();
        self.write.flush().await.unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let line = self
                .lines
                .next_line()
                .await
                .unwrap()
                .expect("server closed");
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == json!(id) {
                return message;
            }
        }
    }

    async fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
            .await
    }
}

/// The error text of a refused call, or panics.
fn error(response: &Value) -> String {
    if let Some(e) = response.get("error") {
        return e["message"].as_str().unwrap_or_default().to_owned();
    }
    assert_eq!(response["result"]["isError"], json!(true), "{response}");
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn ok(response: &Value) -> Value {
    assert!(
        response.get("error").is_none() && response["result"]["isError"] != json!(true),
        "{response}"
    );
    let text = response["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

/// The fixture window: a Commit button (vcs-write), a message field (none), a password field,
/// a disabled "Push" button.
fn fixture(frame: u64) -> Tree {
    let mut b = TreeBuilder::new();
    let mut push = |s: Semantics, r: Rect| b.push(s, r, Some(r));
    push(
        Semantics::new(Role::Button)
            .name("Commit")
            .test_id("commit-button")
            .action(AxAction::Click)
            .effects(&[Effect::VcsWrite]),
        Rect::new(10., 700., 80., 24.),
    );
    push(
        Semantics::new(Role::Button)
            .name("Push")
            .test_id("push-button")
            .enabled(false)
            .action(AxAction::Click)
            .effects(&[Effect::VcsWrite, Effect::Remote]),
        Rect::new(100., 700., 80., 24.),
    );
    push(
        Semantics::new(Role::MultilineTextInput)
            .name("Commit message")
            .test_id("commit-message")
            .effects(&[Effect::None]),
        Rect::new(10., 500., 600., 150.),
    );
    push(
        Semantics::new(Role::MenuItem)
            .name("File")
            .test_id("file-menu")
            .action(AxAction::Click)
            .effects(&[Effect::None]),
        Rect::new(10., 2., 40., 20.),
    );
    push(
        Semantics::new(Role::Button)
            .name("Save")
            .test_id("save-button")
            .action(AxAction::Click)
            .effects(&[Effect::Write]),
        Rect::new(60., 2., 40., 20.),
    );
    push(
        Semantics::new(Role::PasswordInput)
            .name("Password")
            .test_id("password")
            .value(SECRET)
            .effects(&[Effect::None]),
        Rect::new(700., 100., 200., 24.),
    );
    push(
        Semantics::new(Role::Terminal)
            .name("Terminal")
            .test_id("terminal-view")
            .action(AxAction::Click)
            .effects(&[Effect::Run]),
        Rect::new(10., 300., 600., 150.),
    );
    b.finish(frame)
}

/// The emergency stop counts for the whole process, so the tests that give one run one at a time.
static STOPS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct FakeKeys;

impl Keys for FakeKeys {
    fn actions_for(&self, key: &KeyPress) -> Vec<String> {
        match key.to_text().as_str() {
            "cmd-0" => vec!["ActivateCommitToolWindow".into()],
            "cmd-v" => vec!["$Paste".into()],
            _ => Vec::new(),
        }
    }
}

/// A window that serves UI calls with the real engine, frames every millisecond.
#[derive(Default)]
struct DriverWindow {
    engine: Arc<Mutex<Engine>>,
    calls: Mutex<Vec<(PathBuf, String)>>,
    delivered: Arc<Mutex<usize>>,
    asked: Mutex<usize>,
    /// What the person answers to a question for a right; `None`: nobody answers.
    answer: Mutex<Option<PermissionAnswer>>,
}

impl Window for DriverWindow {
    fn ask(
        &self,
        _request: ferris_idea_mcp::window::PermissionRequest,
        reply: tokio::sync::oneshot::Sender<PermissionAnswer>,
    ) {
        *self.asked.lock().unwrap() += 1;
        match *self.answer.lock().unwrap() {
            Some(answer) => drop(reply.send(answer)),
            // Nobody answers: the call is refused as not granted.
            None => drop(reply),
        }
    }
    fn pending_work(
        &self,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>,
    ) {
        drop(reply);
    }
    fn quit(
        &self,
        _mode: ferris_idea_mcp::window::QuitMode,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        drop(reply);
    }

    fn ui(&self, call: UiCall, reply: tokio::sync::oneshot::Sender<Reply>) {
        let kind = match &call.kind {
            UiCallKind::Driver(r) => format!("driver {}", r.op.tool()),
            other => format!("{other:?}"),
        };
        self.calls
            .lock()
            .unwrap()
            .push((call.workspace.clone(), kind));
        let engine = self.engine.clone();
        let delivered = self.delivered.clone();
        std::thread::spawn(move || {
            let now = Instant::now();
            let answer = |result| Reply {
                result,
                facts: AuditFacts::default(),
            };
            let request = match call.kind {
                UiCallKind::Driver(r) => r,
                UiCallKind::Status => {
                    let _ = reply.send(answer(Ok(engine.lock().unwrap().status(now))));
                    return;
                }
                UiCallKind::Stop(source) => {
                    let (_, ended) = engine.lock().unwrap().stop(source);
                    let _ = reply.send(answer(Ok(
                        json!({"stopped": true, "sessions_ended": ended.len()}),
                    )));
                    return;
                }
                UiCallKind::Screenshot { .. } => {
                    let _ = reply.send(answer(Err(ferris_idea_uidriver::UiError::new(
                        ferris_idea_uidriver::ErrorCode::Unsupported,
                        "unsupported: no frame read-back",
                        "",
                    ))));
                    return;
                }
                _ => {
                    let _ = reply.send(answer(Ok(json!({}))));
                    return;
                }
            };
            let id = match engine.lock().unwrap().submit(WINDOW, request, now) {
                Ok(id) => id,
                Err(e) => {
                    let _ = reply.send(answer(Err(e)));
                    return;
                }
            };
            for frame in 1..20_000u64 {
                let out = engine.lock().unwrap().frame(
                    WINDOW,
                    &fixture(frame),
                    Instant::now(),
                    &FakeKeys,
                );
                *delivered.lock().unwrap() += out
                    .commands
                    .iter()
                    .filter(|c| matches!(c, ferris_idea_uidriver::Command::Deliver { .. }))
                    .count();
                if let Some(d) = out.done.into_iter().find(|d| d.op == id) {
                    let _ = reply.send(d.reply);
                    return;
                }
                // The stand-in's frame clock.
                std::thread::sleep(Duration::from_millis(1));
            }
        });
    }
}

fn temp_workspace() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("ferris-idea-mcp-ui-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn settings_file(root: &Path) -> PathBuf {
    root.with_extension("settings.toml")
}

fn set_external(root: &Path, on: bool) {
    let mut s = ferris_idea_core::load_ide_settings(&settings_file(root));
    s.ui.driver.external = on;
    ferris_idea_core::save_ide_settings(&settings_file(root), &s).unwrap();
}

async fn connect(
    grants: &[ferris_idea_core::Grant],
    window: Option<Arc<DriverWindow>>,
) -> (Client, PathBuf) {
    connect_with(grants, window, true, None).await
}

/// Like [`connect`]; without `keeps` there is no grant file, so what the person allows holds for
/// this session only.
async fn connect_with(
    grants: &[ferris_idea_core::Grant],
    window: Option<Arc<DriverWindow>>,
    keeps: bool,
    trust: Option<ferris_idea_core::trust::TrustSettings>,
) -> (Client, PathBuf) {
    let root = temp_workspace();
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    let permissions = ferris_idea_core::AgentPermissions {
        allow: grants.iter().copied().collect(),
        file: keeps.then(|| root.with_extension("agent-permissions.toml")),
        problem: None,
    };
    let mut server = IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
        .with_ide_settings_file(settings_file(&root))
        .with_plugins_dir(root.join(".test-plugins"));
    if let Some(w) = window {
        let w: Arc<dyn Window> = w;
        server = server.with_window(w);
    }
    if let Some(trust) = trust {
        server = server.with_trust(trust);
    }
    tokio::spawn(async move {
        let running = server.serve(tokio::io::split(server_io)).await.unwrap();
        let _ = running.waiting().await;
    });
    let (read, write) = tokio::io::split(client_io);
    let mut client = Client {
        write,
        lines: BufReader::new(read).lines(),
        next_id: 0,
    };
    client
        .request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "ui-test", "version": "1"}}),
        )
        .await;
    client
        .send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .await;
    (client, root)
}

fn all_tools() -> Vec<(&'static str, Value)> {
    vec![
        ("ui_snapshot", json!({})),
        ("ui_find", json!({"locator": "id=commit-button"})),
        (
            "ui_act",
            json!({"locator": "id=commit-button", "action": "click"}),
        ),
        (
            "ui_expect",
            json!({"locator": "id=commit-button", "matcher": "visible"}),
        ),
        ("ui_screenshot", json!({})),
        ("ui_trace", json!({"command": "start"})),
        (
            "ui_command",
            json!({"command": "open_file", "path": "src/main.rs"}),
        ),
    ]
}

/// The lines the UI driver writes itself, without the line every changing call gets
/// (`SPEC-0053` v7 behaviour 11, `"call":true`).
fn log_of(root: &Path) -> String {
    std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.contains("\"call\":true"))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// UISEC-1: with fresh settings every tool but status and stop answers `unavailable` with the
/// hint, and the window is never asked; the stdio server answers `unavailable` too.
#[tokio::test]
async fn uisec1_off_by_default() {
    let _one = STOPS.lock().await;
    let window = Arc::new(DriverWindow::default());
    let all = [
        ferris_idea_core::Grant::Ui,
        ferris_idea_core::Grant::VcsWrite,
    ];
    let (mut client, root) = connect(&all, Some(window.clone())).await;
    for (tool, args) in all_tools() {
        let e = error(&client.call(tool, args).await);
        assert!(e.starts_with("unavailable:"), "{tool}: {e}");
        assert!(
            e.contains("Allow agents and scripts to operate the window"),
            "{tool}: {e}"
        );
    }
    assert!(
        window.calls.lock().unwrap().is_empty(),
        "the window was asked"
    );
    let status = ok(&client.call("ui_driver_status", json!({})).await);
    assert_eq!(status["external"], false);
    let stop = ok(&client.call("ui_driver_stop", json!({})).await);
    assert_eq!(stop["stopped"], true);
    assert_eq!(*window.delivered.lock().unwrap(), 0);
    assert!(log_of(&root).is_empty() || !log_of(&root).contains("ui_act"));
    // Without a window (stdio): `unavailable` naming the window's HTTP server.
    let (mut stdio, root) = connect(&all, None).await;
    set_external(&root, true);
    let e = error(&stdio.call("ui_snapshot", json!({})).await);
    assert!(
        e.starts_with("unavailable:") && e.contains("over HTTP"),
        "{e}"
    );
}

/// UISEC-2: `set_ide_settings` cannot switch it on; the setting stays off.
#[tokio::test]
async fn uisec2_the_setting_is_not_writable_by_agents() {
    let (mut client, root) = connect(
        &[
            ferris_idea_core::Grant::Ui,
            ferris_idea_core::Grant::Settings,
        ],
        None,
    )
    .await;
    for key in ["ui_driver_external", "ui.driver.external"] {
        let e = error(
            &client
                .call("set_ide_settings", json!({key: true, "dry_run": false}))
                .await,
        );
        // Refused as an argument the tool does not declare (SPEC-0006 v59 behaviour 21).
        assert!(e.contains(&format!("no argument `{key}`")), "{e}");
    }
    assert!(
        !ferris_idea_core::load_ide_settings(&settings_file(&root))
            .ui
            .driver
            .external
    );
    // Other settings still go.
    let r = client
        .call(
            "set_ide_settings",
            json!({"font_size": 15.0, "dry_run": false}),
        )
        .await;
    assert!(r.get("error").is_none(), "{r}");
}

/// UISEC-3 over MCP: no `ui` → `not_granted` naming `ui`; with `ui` but not `vcs-write` the
/// Commit button → `not_granted` naming `vcs-write`; nothing delivered; both logged.
#[tokio::test]
async fn uisec3_missing_rights_over_mcp() {
    let window = Arc::new(DriverWindow::default());
    let (mut client, root) = connect(&[], Some(window.clone())).await;
    set_external(&root, true);
    let e = error(
        &client
            .call(
                "ui_act",
                json!({"locator": "id=commit-button", "action": "click"}),
            )
            .await,
    );
    assert!(e.starts_with("not_granted:") && e.contains("`ui`"), "{e}");
    assert!(window.calls.lock().unwrap().is_empty());
    let (mut client, root) = connect(&[ferris_idea_core::Grant::Ui], Some(window.clone())).await;
    set_external(&root, true);
    let e = error(
        &client
            .call(
                "ui_act",
                json!({"locator": "id=commit-button", "action": "click"}),
            )
            .await,
    );
    assert!(
        e.starts_with("not_granted:") && e.contains("`vcs-write`"),
        "{e}"
    );
    assert_eq!(*window.delivered.lock().unwrap(), 0);
    let log = log_of(&root);
    assert!(
        log.contains("\"outcome\":\"not_granted\"") && log.contains("commit-button"),
        "{log}"
    );
}

/// SPEC-0319 v16 behaviour 34, SPEC-0278 v11 AK-18: in a project that is not trusted `run` does
/// not reach the window, nobody is asked for it, and the words are those of safe mode.
#[tokio::test]
async fn v16_no_run_through_the_window_in_an_untrusted_project() {
    use ferris_idea_core::Grant;
    let click = json!({"locator": "id=terminal-view", "action": "click"});
    let shown = json!({"command": "tool_window", "id": "terminal"});
    let file = std::env::temp_dir().join(format!("ferris-idea-ui-trust-{}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    for grants in [&[Grant::Ui][..], &[Grant::Ui, Grant::Run]] {
        let window = Arc::new(DriverWindow::default());
        *window.answer.lock().unwrap() = Some(PermissionAnswer::AllowOnce);
        let trust = ferris_idea_core::trust::TrustSettings::with_file(&file);
        let (mut client, root) =
            connect_with(grants, Some(window.clone()), true, Some(trust)).await;
        set_external(&root, true);
        for (tool, arguments) in [("ui_act", &click), ("ui_command", &shown)] {
            let e = error(&client.call(tool, arguments.clone()).await);
            assert!(e.starts_with("Safe mode:"), "{tool}: {e}");
        }
        assert_eq!(*window.delivered.lock().unwrap(), 0);
        assert_eq!(*window.asked.lock().unwrap(), 0);
        // Reading the window stays as it was.
        ok(&client
            .call("ui_find", json!({"locator": "id=terminal-view"}))
            .await);
    }
    // Trusted (safe mode is off in this program), the same click arrives.
    let window = Arc::new(DriverWindow::default());
    let (mut client, root) = connect(&[Grant::Ui, Grant::Run], Some(window.clone())).await;
    set_external(&root, true);
    ok(&client.call("ui_act", click).await);
    assert!(*window.delivered.lock().unwrap() > 0);
}

/// AK-8 (MCP part) and UISEC-7: a shortcut, a find, an assertion; every call carries the route's
/// own workspace; a disabled button is found and asserted disabled.
#[tokio::test]
async fn ak8_press_find_expect_over_mcp() {
    let window = Arc::new(DriverWindow::default());
    let (mut client, root) = connect(&[ferris_idea_core::Grant::Ui], Some(window.clone())).await;
    set_external(&root, true);
    let r = ok(&client
        .call("ui_act", json!({"action": "press", "keys": "cmd-0"}))
        .await);
    assert_eq!(r["inputs"], 1);
    let found = ok(&client
        .call("ui_find", json!({"locator": "role=button[name=\"Push\"]"}))
        .await);
    assert_eq!(found["count"], 1);
    assert_eq!(found["matches"][0]["test_id"], "push-button");
    assert_eq!(
        found["matches"][0]["effects"],
        json!(["vcs-write", "remote"])
    );
    let held = ok(&client
        .call(
            "ui_expect",
            json!({"locator": "id=push-button", "matcher": "disabled", "timeout_ms": 500}),
        )
        .await);
    assert_eq!(held["passed"], true);
    let e = error(
        &client
            .call(
                "ui_expect",
                json!({"locator": "id=push-button", "matcher": "enabled", "timeout_ms": 200}),
            )
            .await,
    );
    assert!(e.starts_with("deadline_exceeded:"), "{e}");
    let e = error(
        &client
            .call("ui_find", json!({"locator": "role=buton"}))
            .await,
    );
    assert!(e.starts_with("invalid:") && e.contains("position 0"), "{e}");
    // Paste is the user's.
    let e = error(
        &client
            .call("ui_act", json!({"action": "press", "keys": "cmd-v"}))
            .await,
    );
    assert!(e.starts_with("reserved:"), "{e}");
    // Screenshots are not there yet.
    let e = error(&client.call("ui_screenshot", json!({})).await);
    assert!(e.starts_with("unsupported:"), "{e}");
    let calls = window.calls.lock().unwrap().clone();
    assert!(!calls.is_empty());
    let root = std::fs::canonicalize(&root).unwrap();
    assert!(
        calls
            .iter()
            .all(|(w, _)| std::fs::canonicalize(w).unwrap() == root),
        "{calls:?}"
    );
}

/// UISEC-6 over MCP and UISEC-13: the password appears in no answer; typed text appears in no
/// log line, only its length.
#[tokio::test]
async fn uisec6_and_13_no_secret_and_no_typed_text_leaves() {
    const TYPED: &str = "the-KNOWN-typed-text";
    let window = Arc::new(DriverWindow::default());
    let (mut client, root) = connect(&[ferris_idea_core::Grant::Ui], Some(window.clone())).await;
    set_external(&root, true);
    let snap = client.call("ui_snapshot", json!({"format": "json"})).await;
    let find = client
        .call("ui_find", json!({"locator": "id=password"}))
        .await;
    let expect = client
        .call("ui_expect", json!({"locator": "id=password", "matcher": "value", "text": SECRET, "timeout_ms": 100}))
        .await;
    for r in [&snap, &find, &expect] {
        assert!(!r.to_string().contains("hunter2"), "{r}");
    }
    let typing = client
        .call(
            "ui_act",
            json!({"locator": "id=password", "action": "type", "text": "guess"}),
        )
        .await;
    assert!(error(&typing).starts_with("reserved:"));
    let r = client
        .call(
            "ui_act",
            json!({"locator": "id=commit-message", "action": "type", "text": TYPED}),
        )
        .await;
    ok(&r);
    let log = log_of(&root);
    assert!(log.contains("\"typed_length\":20"), "{log}");
    assert!(!log.contains("KNOWN"), "{log}");
    assert!(!log.contains("hunter2"), "{log}");
}

/// UISEC-10 over MCP: `ui_driver_stop` switches the setting off; the next call answers
/// `unavailable`.
#[tokio::test]
async fn uisec10_stop_switches_driving_off() {
    let _one = STOPS.lock().await;
    let window = Arc::new(DriverWindow::default());
    let (mut client, root) = connect(&[ferris_idea_core::Grant::Ui], Some(window.clone())).await;
    set_external(&root, true);
    ok(&client
        .call("ui_find", json!({"locator": "id=commit-button"}))
        .await);
    let before = ferris_idea_uidriver::security::stop_generation();
    let stop = ok(&client.call("ui_driver_stop", json!({})).await);
    assert_eq!(stop["external"], false);
    assert!(ferris_idea_uidriver::security::stop_generation() > before);
    assert!(
        !ferris_idea_core::load_ide_settings(&settings_file(&root))
            .ui
            .driver
            .external
    );
    let e = error(
        &client
            .call("ui_find", json!({"locator": "id=commit-button"}))
            .await,
    );
    assert!(e.starts_with("unavailable:"), "{e}");
    assert!(log_of(&root).contains("ui_driver_stop"));
}

/// UISEC-10: `ui` allowed for this session only is gone after the emergency stop: when the person
/// switches driving on again, the same client is asked for anew and gets nothing unanswered.
#[tokio::test]
async fn uisec10_stop_withdraws_ui_of_this_session() {
    let _one = STOPS.lock().await;
    let window = Arc::new(DriverWindow::default());
    *window.answer.lock().unwrap() = Some(PermissionAnswer::Always);
    let (mut client, root) = connect_with(&[], Some(window.clone()), false, None).await;
    set_external(&root, true);
    let find = json!({"locator": "id=commit-button"});
    ok(&client.call("ui_find", find.clone()).await);
    ok(&client.call("ui_find", find.clone()).await);
    assert_eq!(*window.asked.lock().unwrap(), 1, "allowed for the session");

    ok(&client.call("ui_driver_stop", json!({})).await);
    set_external(&root, true);
    *window.answer.lock().unwrap() = None;
    let served = window.calls.lock().unwrap().len();
    let e = error(&client.call("ui_find", find).await);
    assert!(e.starts_with("not_granted:"), "{e}");
    assert_eq!(*window.asked.lock().unwrap(), 2, "asked again");
    assert_eq!(window.calls.lock().unwrap().len(), served, "nothing served");
}

/// SPEC-0319 v7, UISEC-16 and UISEC-17 at the MCP server: a command passes the switch and the
/// right `ui` first; an action off the allow list and a reserved Settings page are refused before
/// the window hears of them; every call is logged with its target and never typed text; the
/// window gets the command with the client's rights.
#[tokio::test]
async fn v7_commands_are_checked_before_the_window_and_logged() {
    let window = Arc::new(DriverWindow::default());
    let (mut client, root) = connect(&[], Some(window.clone())).await;
    set_external(&root, true);
    let e = error(&client.call("ui_command", json!({"command": "popup"})).await);
    assert!(e.starts_with("not_granted") && e.contains("ui"), "{e}");

    let (mut client, root) = connect(&[ferris_idea_core::Grant::Ui], Some(window.clone())).await;
    set_external(&root, true);
    for (args, code) in [
        (
            json!({"command": "invoke", "action": "SafeDelete"}),
            "reserved",
        ),
        (json!({"command": "invoke", "action": "$Paste"}), "reserved"),
        (
            json!({"command": "invoke", "action": "Vcs.Push"}),
            "reserved",
        ),
        (
            json!({"command": "settings", "page": "ai-assistant"}),
            "reserved",
        ),
        (json!({"command": "choose"}), "invalid"),
        (json!({"command": "dance"}), "invalid"),
    ] {
        let e = error(&client.call("ui_command", args.clone()).await);
        assert!(e.starts_with(code), "{args}: {e}");
    }
    assert!(
        !window
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|(_, k)| k.starts_with("Command")),
        "refused before the window"
    );
    // A command the window carries out (the stand-in answers `{}`).
    ok(&client
        .call(
            "ui_command",
            json!({"command": "type_text", "text": "hunter2-TYPED"}),
        )
        .await);
    let calls = window.calls.lock().unwrap().clone();
    assert!(
        calls.iter().any(|(w, k)| w.file_name() == root.file_name()
            && k.contains("TypeText")
            && k.contains("\"ui\"")),
        "{calls:?}"
    );
    let log = log_of(&root);
    assert!(log.contains("invoke SafeDelete"), "{log}");
    assert!(log.contains("settings ai-assistant"), "{log}");
    assert!(log.contains("\"typed_length\":13"), "{log}");
    let full =
        std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap_or_default();
    assert!(
        !full.contains("hunter2-TYPED"),
        "typed text never in the log"
    );
}

/// SPEC-0324 v10 AK-24: a paired device with `view` and `ui` opens a menu but cannot save (the
/// action's effect `write` needs `edit`), and the refused click never reaches the window; with
/// `edit` and `ui` it saves; without `ui` nothing runs; the grant file plays no part and nothing is
/// asked in the window.
#[test]
fn v10_a_device_operates_the_window_only_within_its_grants() {
    let root = temp_workspace();
    set_external(&root, true);
    let window = Arc::new(DriverWindow::default());
    let call = |rights: &[&str], locator: &str| {
        let w: Arc<dyn Window> = window.clone();
        ferris_idea_mcp::ui_for_device(
            &root,
            w,
            Some(settings_file(&root)),
            "device:ab12cd34ef56ab78:phone",
            rights,
            "ui_act",
            json!({"locator": locator, "action": "click"}),
        )
    };
    // `view` + `ui`: the menu opens.
    call(&["ui"], "id=file-menu").unwrap();
    let delivered = *window.delivered.lock().unwrap();
    assert!(delivered > 0);
    // Saving needs `write`, which only `edit` gives: refused, nothing delivered.
    let e = call(&["ui"], "id=save-button").unwrap_err();
    assert!(e.contains("not_granted") && e.contains("`write`"), "{e}");
    assert_eq!(*window.delivered.lock().unwrap(), delivered);
    // `edit` + `ui`: it saves.
    call(&["ui", "write"], "id=save-button").unwrap();
    assert!(*window.delivered.lock().unwrap() > delivered);
    // Without `ui`: nothing reaches the window, whatever else the device holds.
    let before = window.calls.lock().unwrap().len();
    let e = call(&["write", "run"], "id=file-menu").unwrap_err();
    assert!(e.contains("not_granted") && e.contains("`ui`"), "{e}");
    assert_eq!(window.calls.lock().unwrap().len(), before);
    // Only the driver tools of the family, and nothing was ever asked in the window.
    let w: Arc<dyn Window> = window.clone();
    let e = ferris_idea_mcp::ui_for_device(
        &root,
        w,
        Some(settings_file(&root)),
        "device:ab12cd34ef56ab78:phone",
        &["ui", "write"],
        "create_file",
        json!({}),
    )
    .unwrap_err();
    assert!(e.starts_with("denied"), "{e}");
    assert_eq!(*window.asked.lock().unwrap(), 0);
}
