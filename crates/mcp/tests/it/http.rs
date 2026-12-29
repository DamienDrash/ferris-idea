//! SPEC-0221 end to end: MCP over Streamable HTTP with raw HTTP/1.1 requests, as a client sends them.

use std::path::{Path, PathBuf};

use ferris_idea_core::Workspace;
use ferris_idea_editor::TextSnapshot;
use ferris_idea_editor::documents::DocumentRegistry;
use ferris_idea_mcp::IdeServer;
use ferris_idea_mcp::http::HttpServer;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-http-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn server_for(root: &Path, documents: &DocumentRegistry) -> IdeServer {
    let permissions = ferris_idea_core::AgentPermissions {
        allow: Default::default(),
        file: Some(root.join("agent-permissions.toml")),
        problem: None,
    };
    IdeServer::with_permissions(Workspace::open(root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
        .with_documents(documents.clone())
        // Every tool, as before SPEC-0006 v58, so both transports list the same.
        .with_tool_offer(ferris_idea_mcp::groups::Offer::all())
}

/// Status, headers (lower-case names) and body of one HTTP/1.1 exchange.
pub(super) struct Reply {
    pub(super) status: u16,
    headers: Vec<(String, String)>,
    pub(super) body: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The JSON-RPC message of the reply: the body, or the event stream's `data:` line.
    pub(super) fn message(&self) -> Value {
        if self
            .header("content-type")
            .is_some_and(|c| c.starts_with("text/event-stream"))
        {
            let data = self
                .body
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .map(str::trim)
                .find(|d| d.starts_with('{'))
                .expect("an event with data");
            serde_json::from_str(data).unwrap()
        } else {
            serde_json::from_str(&self.body).unwrap()
        }
    }
}

/// Whether an MCP server with this token answers `initialize` at `port` with success.
async fn serves(port: u16, auth: &str, init: &Value) -> bool {
    let Ok(mut stream) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await else {
        return false;
    };
    let body = serde_json::to_string(init).unwrap();
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: {auth}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(req.as_bytes()).await.is_err() {
        return false;
    }
    // A listener that is not an HTTP server, or the connection itself, never answers.
    let mut raw = Vec::new();
    let read = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_to_end(&mut raw),
    )
    .await;
    read.is_ok() && String::from_utf8_lossy(&raw).starts_with("HTTP/1.1 200")
}

async fn post(port: u16, path: &str, headers: &[(&str, &str)], body: &Value) -> Reply {
    let body = serde_json::to_string(body).unwrap();
    let mut req = format!(
        "POST {path} HTTP/1.1\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("host")) {
        req.push_str(&format!("Host: 127.0.0.1:{port}\r\n"));
    }
    for (n, v) in headers {
        req.push_str(&format!("{n}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(&body);
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    let read = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        stream.read_to_end(&mut raw),
    );
    read.await.expect("reply in time").unwrap();
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, rest) = text.split_once("\r\n\r\n").expect("a header block");
    let mut lines = head.lines();
    let status = lines
        .next()
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let chunked = headers
        .iter()
        .any(|(n, v)| n == "transfer-encoding" && v.contains("chunked"));
    let body = if chunked {
        dechunk(rest)
    } else {
        rest.to_owned()
    };
    Reply {
        status,
        headers,
        body,
    }
}

fn dechunk(mut s: &str) -> String {
    let mut out = String::new();
    while let Some((size, rest)) = s.split_once("\r\n") {
        let Ok(n) = usize::from_str_radix(size.trim(), 16) else {
            break;
        };
        if n == 0 || rest.len() < n {
            break;
        }
        out.push_str(&rest[..n]);
        s = rest[n..].trim_start_matches("\r\n");
    }
    out
}

/// An MCP client over HTTP with a session as revision 2025-06-18 requires.
struct Client {
    port: u16,
    path: String,
    auth: String,
    session: Option<String>,
    next_id: u64,
}

impl Client {
    async fn connect(port: u16, path: &str, token: &str) -> Self {
        let mut c = Self {
            port,
            path: path.to_owned(),
            auth: format!("Bearer {token}"),
            session: None,
            next_id: 0,
        };
        let init = c
            .exchange(
                json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}}}),
            )
            .await;
        assert_eq!(init.status, 200, "{}", init.body);
        c.session = init.header("mcp-session-id").map(str::to_owned);
        let info = init.message();
        assert_eq!(info["result"]["serverInfo"]["name"], "ferris-idea");
        let note = c
            .exchange(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        assert!(note.status == 202 || note.status == 200, "{}", note.status);
        c
    }

    async fn exchange(&self, body: Value) -> Reply {
        let mut headers = vec![
            ("Authorization", self.auth.as_str()),
            ("MCP-Protocol-Version", "2025-06-18"),
        ];
        if let Some(s) = &self.session {
            headers.push(("Mcp-Session-Id", s.as_str()));
        }
        post(self.port, &self.path, &headers, &body).await
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let reply = self
            .exchange(
                json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params}),
            )
            .await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.message()
    }

    async fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
            .await
    }
}

fn text(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn tool_names(list: &Value) -> Vec<String> {
    let mut names: Vec<String> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

/// The tool names a stdio client sees, for comparison.
async fn stdio_tool_names(server: IdeServer) -> Vec<String> {
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    tokio::spawn(async move {
        let running = server.serve(tokio::io::split(server_io)).await.unwrap();
        let _ = running.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    for m in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
    ] {
        write.write_all(format!("{m}\n").as_bytes()).await.unwrap();
    }
    loop {
        let line = lines.next_line().await.unwrap().unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        if v["id"] == json!(2) {
            return tool_names(&v);
        }
    }
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[tokio::test(flavor = "multi_thread")]
async fn token_origin_host_discovery_and_stdio_parity() {
    let root = temp_dir("ws");
    std::fs::write(root.join("notes.txt"), "one\ntwo\nthree\n").unwrap();
    let config = temp_dir("config");
    let documents = DocumentRegistry::default();
    let server = HttpServer::start(Some(&config)).unwrap();
    let port = server.port();
    let token = server.token().to_owned();
    let url = server.add_workspace(server_for(&root, &documents)).unwrap();
    assert!(url.starts_with(&format!("http://127.0.0.1:{port}/mcp/")));
    let path = url.trim_start_matches(&format!("http://127.0.0.1:{port}"));
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "x", "version": "0"}}});

    // Missing and wrong tokens never reach MCP (behaviour 2).
    let r = post(port, "/mcp", &[], &init).await;
    assert_eq!(r.status, 401);
    assert!(r.header("www-authenticate").unwrap().starts_with("Bearer"));
    let wrong = format!("Bearer {}", "0".repeat(64));
    let r = post(port, "/mcp", &[("Authorization", &wrong)], &init).await;
    assert_eq!(r.status, 401);
    assert!(!r.body.contains("jsonrpc"));

    // DNS rebinding: a foreign Host or Origin is refused even with the token (behaviour 3).
    let auth = format!("Bearer {token}");
    let r = post(
        port,
        "/mcp",
        &[("Authorization", &auth), ("Host", "evil.example")],
        &init,
    )
    .await;
    assert_eq!(r.status, 403);
    let r = post(
        port,
        "/mcp",
        &[("Authorization", &auth), ("Origin", "http://evil.example")],
        &init,
    )
    .await;
    assert_eq!(r.status, 403);
    let other_port = format!("http://127.0.0.1:{}", port.wrapping_add(1));
    let r = post(
        port,
        "/mcp",
        &[("Authorization", &auth), ("Origin", &other_port)],
        &init,
    )
    .await;
    assert_eq!(r.status, 403);
    let r = post(port, "/elsewhere", &[("Authorization", &auth)], &init).await;
    assert_eq!(r.status, 404);

    // With the token and a loopback origin the tools behave as over stdio (behaviour 5).
    let own_origin = format!("http://localhost:{port}");
    let r = post(
        port,
        "/mcp",
        &[("Authorization", &auth), ("Origin", &own_origin)],
        &init,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let mut client = Client::connect(port, path, &token).await;
    let list = client.request("tools/list", json!({})).await;
    let names = tool_names(&list);
    assert!(names.contains(&"open_documents".to_owned()));
    assert_eq!(names, stdio_tool_names(server_for(&root, &documents)).await);
    let read = client
        .call(
            "read_file",
            json!({"path": "notes.txt", "start_line": 2, "end_line": 3}),
        )
        .await;
    assert_eq!(text(&read), "two\nthree");
    let escape = client.call("read_file", json!({"path": "../x"})).await;
    assert!(escape.get("error").is_some() || escape["result"]["isError"] == json!(true));
    // The first project is also served at `/mcp`.
    let mut first = Client::connect(port, "/mcp", &token).await;
    let info = first.call("workspace_info", json!({})).await;
    assert!(text(&info).contains(&*root.to_string_lossy()), "{info}");

    // Discovery file: 0600 in a 0700 folder outside the project, removed on stop (behaviour 4).
    let file = server.discovery_file().unwrap().to_path_buf();
    assert!(file.starts_with(&config) && !file.starts_with(&root));
    let found: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(found["token"], json!(token));
    assert_eq!(found["port"], json!(port));
    assert_eq!(found["projects"][0]["url"], json!(url));
    #[cfg(unix)]
    {
        assert_eq!(mode(&file), 0o600);
        assert_eq!(mode(file.parent().unwrap()), 0o700);
    }
    // Loopback only (behaviour 1).
    assert_eq!(server.local_addr().ip(), std::net::Ipv4Addr::LOCALHOST);
    server.stop();
    assert!(!file.exists());
    // The server no longer answers: a request with its token is refused or answered by no MCP
    // server of this token. The port number itself may meanwhile be given to another listener
    // (a server of a test running beside this one got it on a busy machine) or to this very
    // connection (a loopback connection to itself), so a connection alone proves nothing.
    assert!(!serves(port, &auth, &init).await, "no answer after stop");

    // A stale file of a process that no longer runs is removed at the next start.
    let stale = config.join("mcp-http/999999.json");
    std::fs::write(&stale, "{}").unwrap();
    let again = HttpServer::start(Some(&config)).unwrap();
    assert!(!stale.exists());
    assert_ne!(again.token(), token);
    drop(again);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(config);
}

#[tokio::test(flavor = "multi_thread")]
async fn unsaved_buffer_is_visible_over_http() {
    let root = temp_dir("buffer");
    std::fs::write(root.join("main.rs"), "fn main() {}\n").unwrap();
    let documents = DocumentRegistry::default();
    let server = HttpServer::start(None).unwrap();
    server.add_workspace(server_for(&root, &documents)).unwrap();
    let mut client = Client::connect(server.port(), "/mcp", server.token()).await;
    let empty = client.call("open_documents", json!({})).await;
    assert_eq!(text(&empty), "[]");

    // The window opens the file and types without saving (SPEC-0220 behaviour 2).
    let key = DocumentRegistry::key(&root.join("main.rs"));
    documents.open(&key, TextSnapshot::from_text("fn main() {}\n"), false);
    documents.publish(
        &key,
        TextSnapshot::from_text("fn main() {\n    println!(\"unsaved\");\n}\n"),
        true,
    );
    let read = client.call("read_file", json!({"path": "main.rs"})).await;
    assert!(text(&read).contains("unsaved"), "{read}");
    let open = client.call("open_documents", json!({})).await;
    let list: Value = serde_json::from_str(&text(&open)).unwrap();
    assert_eq!(
        list,
        json!([{"path": "main.rs", "revision": 2, "modified": true}])
    );
    // Closed again, the disk text is read.
    documents.close(&key);
    let read = client.call("read_file", json!({"path": "main.rs"})).await;
    assert_eq!(text(&read), "fn main() {}");
    let _ = std::fs::remove_dir_all(root);
}

/// A stand-in window that allows once and records questions and quits.
#[derive(Default)]
struct AllowingWindow {
    clients: std::sync::Mutex<Vec<String>>,
    quits: std::sync::Mutex<Vec<ferris_idea_mcp::window::QuitMode>>,
}

impl ferris_idea_mcp::window::Window for AllowingWindow {
    fn ask(
        &self,
        request: ferris_idea_mcp::window::PermissionRequest,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PermissionAnswer>,
    ) {
        self.clients.lock().unwrap().push(request.client);
        let _ = reply.send(ferris_idea_mcp::window::PermissionAnswer::AllowOnce);
    }
    fn pending_work(
        &self,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>,
    ) {
        let _ = reply.send(Default::default());
    }
    fn quit(
        &self,
        mode: ferris_idea_mcp::window::QuitMode,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        self.quits.lock().unwrap().push(mode);
        let _ = reply.send(Ok(()));
    }
}

/// SPEC-0221 v2 AK-7, SPEC-0261 v2 AK-4: the command-line client finds the window through the
/// discovery file; the client name it sends reaches the question; `quit_ide` quits.
#[tokio::test(flavor = "multi_thread")]
async fn the_cli_client_is_named_in_the_question_and_quits() {
    let root = temp_dir("cli");
    let config = temp_dir("cli-config");
    let window = std::sync::Arc::new(AllowingWindow::default());
    let server = HttpServer::start(Some(&config)).unwrap();
    let w: std::sync::Arc<dyn ferris_idea_mcp::window::Window> = window.clone();
    server
        .add_workspace(server_for(&root, &DocumentRegistry::default()).with_window(w))
        .unwrap();
    let cfg = config.clone();
    let (created, quit) = tokio::task::spawn_blocking(move || {
        let found = ferris_idea_mcp::client::running_windows(&cfg);
        assert_eq!(found.len(), 1, "{found:?}");
        let mut client =
            ferris_idea_mcp::client::Client::connect(&found[0], "ferris-idea-cli").unwrap();
        let created = client.call(
            "create_file",
            json!({"dir": "", "name": "a.txt", "dry_run": false}),
        );
        let quit = client.call("quit_ide", json!({}));
        (created, quit)
    })
    .await
    .unwrap();
    assert!(created.is_ok(), "{created:?}");
    assert!(root.join("a.txt").exists());
    // Creating the file and quitting are each asked (SPEC-0261 v8: quitting needs `quit`).
    let clients = window.clients.lock().unwrap().clone();
    assert_eq!(clients.len(), 2);
    assert!(
        clients.iter().all(|c| c.starts_with("ferris-idea-cli ")),
        "{clients:?}"
    );
    assert_eq!(quit.unwrap()["quit"], true);
    assert_eq!(
        *window.quits.lock().unwrap(),
        [ferris_idea_mcp::window::QuitMode::IfNothingPending]
    );
    server.stop();
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(config);
}

/// SPEC-0094 v3 behaviour 8: a project whose window closed is no longer served nor listed in the
/// discovery file; the other project stays.
#[tokio::test]
async fn a_closed_project_is_no_longer_served() {
    let one = temp_dir("closed-one");
    let two = temp_dir("closed-two");
    let config = temp_dir("closed-config");
    let documents = DocumentRegistry::default();
    let server = HttpServer::start(Some(&config)).unwrap();
    let port = server.port();
    let token = format!("Bearer {}", server.token());
    let url_one = server.add_workspace(server_for(&one, &documents)).unwrap();
    let url_two = server.add_workspace(server_for(&two, &documents)).unwrap();
    let path_one = url_one.trim_start_matches(&format!("http://127.0.0.1:{port}"));
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "x", "version": "0"}}});
    let ask = |path: String| {
        let (token, init) = (token.clone(), init.clone());
        async move {
            post(port, &path, &[("Authorization", &token)], &init)
                .await
                .status
        }
    };
    assert_eq!(ask(path_one.to_owned()).await, 200);

    assert!(server.remove_workspace(&one).unwrap());
    assert!(!server.remove_workspace(&one).unwrap(), "only once");
    assert_eq!(ask(path_one.to_owned()).await, 404);
    let file = server.discovery_file().unwrap().to_path_buf();
    let found: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(found["projects"].as_array().unwrap().len(), 1);
    assert_eq!(found["projects"][0]["url"], json!(url_two));
}

/// SPEC-0006 v57 behaviour 15 over HTTP: `notifications/cancelled` for a running `run_command`
/// ends the program, and the call's line in the agent log says `cancelled` (OBS-0082).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_call_ends_its_program_over_http() {
    let root = temp_dir("cancel");
    let documents = DocumentRegistry::default();
    // Each HTTP session reads the grant file again (SPEC-0053 v4 behaviour 9).
    let grants = root.with_extension("agent-permissions.toml");
    std::fs::write(
        &grants,
        format!(
            "[[workspace]]\npath = \"{}\"\nallow = [\"run\"]\n",
            root.display()
        ),
    )
    .unwrap();
    let permissions = ferris_idea_core::AgentPermissions {
        allow: [ferris_idea_core::Grant::Run].into_iter().collect(),
        file: Some(grants),
        problem: None,
    };
    let server = IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
        .with_documents(documents);
    let http = HttpServer::start(None).unwrap();
    let url = http.add_workspace(server).unwrap();
    let path = url
        .trim_start_matches(&format!("http://127.0.0.1:{}", http.port()))
        .to_owned();
    let mut client = Client::connect(http.port(), &path, http.token()).await;
    client.next_id = 7;
    let call = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
        "name": "run_command", "arguments": {
            "command": ["sh", "-c", "echo up > started.txt; sleep 3; echo late > marker.txt"], "dry_run": false}}});
    let (port, p, auth, session) = (
        client.port,
        client.path.clone(),
        client.auth.clone(),
        client.session.clone(),
    );
    let running = tokio::spawn(async move {
        let mut headers = vec![
            ("Authorization", auth.as_str()),
            ("MCP-Protocol-Version", "2025-06-18"),
        ];
        if let Some(s) = &session {
            headers.push(("Mcp-Session-Id", s.as_str()));
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(8),
            post(port, &p, &headers, &call),
        )
        .await
    });
    // Cancelled once the program runs, however busy the machine is.
    wait_for_file(&root.join("started.txt")).await;
    let note = client
        .exchange(
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": {"requestId": 7, "reason": "test"}}),
        )
        .await;
    assert!(note.status == 202 || note.status == 200, "{}", note.status);
    running.abort();
    // Longer than the program's own three seconds: an ended program never writes its file.
    tokio::time::sleep(std::time::Duration::from_secs(6)).await;
    assert!(
        !root.join("marker.txt").exists(),
        "the cancelled program ran to its end"
    );
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(last["tool"], "run_command");
    assert_eq!(last["result"], "cancelled", "{log}");
    http.stop();
}

/// Waits up to 60 s for `file` to appear (SPEC-0006 v57 AK-16).
#[cfg(unix)]
async fn wait_for_file(file: &std::path::Path) {
    for _ in 0..600 {
        if file.exists() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("{} did not appear", file.display());
}

/// A stand-in window that keeps each question open: it holds the reply and never answers.
#[derive(Default)]
struct HoldingWindow {
    questions: std::sync::Mutex<
        Vec<tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PermissionAnswer>>,
    >,
}

impl ferris_idea_mcp::window::Window for HoldingWindow {
    fn ask(
        &self,
        _request: ferris_idea_mcp::window::PermissionRequest,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PermissionAnswer>,
    ) {
        self.questions.lock().unwrap().push(reply);
    }
    fn pending_work(
        &self,
        reply: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>,
    ) {
        let _ = reply.send(Default::default());
    }
    fn quit(
        &self,
        _mode: ferris_idea_mcp::window::QuitMode,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        let _ = reply.send(Ok(()));
    }
}

impl HoldingWindow {
    /// Waits up to 30 s until `n` questions were asked.
    async fn asked(&self, n: usize) {
        for _ in 0..300 {
            if self.questions.lock().unwrap().len() >= n {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        panic!("the window was not asked {n} times");
    }

    /// Waits up to 30 s until the waiting side of question `i` went away; then an answer, even
    /// "Always", reaches nobody.
    async fn withdrawn(&self, i: usize) {
        for _ in 0..300 {
            if self.questions.lock().unwrap()[i].is_closed() {
                let reply = self.questions.lock().unwrap().remove(i);
                assert!(
                    reply
                        .send(ferris_idea_mcp::window::PermissionAnswer::Always)
                        .is_err(),
                    "an answer after the call ended reaches nobody"
                );
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        panic!("question {i} is still waiting for an answer");
    }
}

/// SPEC-0261 AK-14 (v10, behaviour 11): a `quit_ide` call whose question for `quit` nobody answers
/// ends with the client's limit: within 10 s the client has a timeout, the question is withdrawn,
/// and the window never quits.
#[tokio::test(flavor = "multi_thread")]
async fn a_quit_the_window_does_not_answer_is_withdrawn() {
    let root = temp_dir("quit-silent");
    let config = temp_dir("quit-silent-config");
    let window = std::sync::Arc::new(HoldingWindow::default());
    let w: std::sync::Arc<dyn ferris_idea_mcp::window::Window> = window.clone();
    let server = HttpServer::start(Some(&config)).unwrap();
    server
        .add_workspace(server_for(&root, &DocumentRegistry::default()).with_window(w))
        .unwrap();
    let cfg = config.clone();
    let (took, outcome) = tokio::task::spawn_blocking(move || {
        let found = ferris_idea_mcp::client::running_windows(&cfg);
        let mut client = ferris_idea_mcp::client::Client::connect_within(
            &found[0],
            "ferris-idea-cli",
            std::time::Duration::from_secs(2),
        )
        .unwrap();
        let start = std::time::Instant::now();
        let outcome = client.call_within(
            "quit_ide",
            json!({"pending": "discard"}),
            std::time::Duration::from_secs(8),
        );
        (start.elapsed(), outcome)
    })
    .await
    .unwrap();
    assert_eq!(outcome, Err(ferris_idea_mcp::client::CallError::TimedOut));
    assert!(took < std::time::Duration::from_secs(10), "took {took:?}");
    window.asked(1).await;
    window.withdrawn(0).await;
    server.stop();
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(config);
}

/// SPEC-0053 v11 behaviour 8 (IMP-0516, OBS-0110 Q1) over HTTP: a question for a right lives as
/// long as its call. When the client cancels the call (`notifications/cancelled`) or ends its
/// session (`DELETE`), the window's question loses its waiting side, so the window withdraws it;
/// an answer given afterwards — even "Always for This Workspace" — creates nothing and writes
/// nothing to the grant file. (The 2-minute limit of behaviour 7 drops the waiting side the same
/// way.)
#[tokio::test(flavor = "multi_thread")]
async fn a_question_ends_with_its_call() {
    let root = temp_dir("withdraw");
    let window = std::sync::Arc::new(HoldingWindow::default());
    let w: std::sync::Arc<dyn ferris_idea_mcp::window::Window> = window.clone();
    let http = HttpServer::start(None).unwrap();
    let url = http
        .add_workspace(server_for(&root, &DocumentRegistry::default()).with_window(w))
        .unwrap();
    let path = url
        .trim_start_matches(&format!("http://127.0.0.1:{}", http.port()))
        .to_owned();
    let create = |id: u64, name: &str| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
            "name": "create_file", "arguments": {"dir": "", "name": name, "dry_run": false}}})
    };
    let pending = |client: &Client, body: Value| {
        let (port, p, auth, session) = (
            client.port,
            client.path.clone(),
            client.auth.clone(),
            client.session.clone(),
        );
        tokio::spawn(async move {
            let mut headers = vec![
                ("Authorization", auth.as_str()),
                ("MCP-Protocol-Version", "2025-06-18"),
            ];
            if let Some(s) = &session {
                headers.push(("Mcp-Session-Id", s.as_str()));
            }
            tokio::time::timeout(
                std::time::Duration::from_secs(30),
                post(port, &p, &headers, &body),
            )
            .await
        })
    };

    // 1. Cancelled by the client.
    let client = Client::connect(http.port(), &path, http.token()).await;
    let call = pending(&client, create(7, "cancelled.txt"));
    window.asked(1).await;
    let note = client
        .exchange(
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": {"requestId": 7, "reason": "test"}}),
        )
        .await;
    assert!(note.status == 202 || note.status == 200, "{}", note.status);
    window.withdrawn(0).await;
    call.abort();

    // 2. The session ends while the question is open.
    let client = Client::connect(http.port(), &path, http.token()).await;
    let call = pending(&client, create(8, "ended.txt"));
    window.asked(1).await;
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", http.port()))
        .await
        .unwrap();
    let delete = format!(
        "DELETE {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: {}\r\nMCP-Protocol-Version: 2025-06-18\r\nMcp-Session-Id: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        http.port(),
        client.auth,
        client.session.as_deref().unwrap()
    );
    stream.write_all(delete.as_bytes()).await.unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer).await;
    assert!(
        answer.starts_with("HTTP/1.1 2"),
        "the session ends: {answer}"
    );
    window.withdrawn(0).await;
    call.abort();

    // 3. The client goes away without a word: it closes the connection of the waiting call, with no
    // `notifications/cancelled` and no `DELETE` (SPEC-0053 v12, OBS-0114 Q2). The call ends at once,
    // not after the 2 minutes of behaviour 7.
    let client = Client::connect(http.port(), &path, http.token()).await;
    let body = create(9, "closed.txt").to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: {}\r\nMCP-Protocol-Version: 2025-06-18\r\nMcp-Session-Id: {}\r\nContent-Length: {}\r\n\r\n{body}",
        http.port(),
        client.auth,
        client.session.as_deref().unwrap(),
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", http.port()))
        .await
        .unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    window.asked(1).await;
    drop(stream);
    window.withdrawn(0).await;
    // The session itself lives on: the same client is asked again for its next call.
    let again = pending(&client, create(10, "again.txt"));
    window.asked(1).await;
    again.abort();
    window.withdrawn(0).await;

    // Nothing the questions would have allowed happened.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!root.join("cancelled.txt").exists());
    assert!(!root.join("ended.txt").exists());
    assert!(!root.join("closed.txt").exists());
    assert!(!root.join("again.txt").exists());
    assert!(!root.join("agent-permissions.toml").exists());
    http.stop();
    let _ = std::fs::remove_dir_all(root);
}

/// SPEC-0006 v61 AK-27: the URL of an HTTP session names its tool groups (`?tools=`), for clients
/// that never reload the list after `notifications/tools/list_changed`; the client's own
/// `initialize` option wins, an unknown group fails the `initialize`.
#[tokio::test(flavor = "multi_thread")]
async fn the_url_names_the_groups_of_an_http_session() {
    let root = temp_dir("url-groups");
    let server = HttpServer::start(None).unwrap();
    let port = server.port();
    let token = server.token().to_owned();
    let permissions = ferris_idea_core::AgentPermissions {
        allow: Default::default(),
        file: Some(root.join("agent-permissions.toml")),
        problem: None,
    };
    // The server's default offer: the core set.
    let ide = IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
        .with_documents(DocumentRegistry::default());
    server.add_workspace(ide).unwrap();
    async fn names(port: u16, path: &str, token: &str) -> Vec<String> {
        let mut c = Client::connect(port, path, token).await;
        tool_names(&c.request("tools/list", json!({})).await)
    }
    let core = names(port, "/mcp", &token).await;
    assert!(core.contains(&"find_tools".to_owned()), "{core:?}");
    assert!(!core.contains(&"git_status".to_owned()), "{core:?}");
    let vcs = names(port, "/mcp?tools=vcs", &token).await;
    assert!(vcs.contains(&"git_status".to_owned()), "{vcs:?}");
    assert!(
        vcs.contains(&"find_tools".to_owned()),
        "core stays: {vcs:?}"
    );
    assert!(!vcs.contains(&"run_sql".to_owned()), "{vcs:?}");
    let all = names(port, "/mcp?tools=all", &token).await;
    assert!(all.len() > vcs.len() && all.contains(&"run_sql".to_owned()));
    let two = names(port, "/mcp?tools=vcs%2Cdatabase", &token).await;
    assert!(two.contains(&"git_status".to_owned()) && two.contains(&"run_sql".to_owned()));

    let auth = format!("Bearer {token}");
    let init = |capabilities: Value| {
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": capabilities,
            "clientInfo": {"name": "t", "version": "0"}}})
    };
    // An unknown group fails the initialize and names the known ones.
    let r = post(
        port,
        "/mcp?tools=gits",
        &[("Authorization", &auth)],
        &init(json!({})),
    )
    .await;
    let m = r.message();
    let error = m["error"]["message"].as_str().unwrap_or_default();
    assert!(error.contains("gits") && error.contains("vcs"), "{m}");

    // The client's own option wins over the URL.
    let r = post(
        port,
        "/mcp?tools=all",
        &[("Authorization", &auth)],
        &init(json!({"experimental": {"ferris-idea/tools": {"groups": ["vcs"]}}})),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let mut c = Client {
        port,
        path: "/mcp?tools=all".into(),
        auth: auth.clone(),
        session: r.header("mcp-session-id").map(str::to_owned),
        next_id: 1,
    };
    c.exchange(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .await;
    let own = tool_names(&c.request("tools/list", json!({})).await);
    assert_eq!(own, vcs);
    server.stop();
    let _ = std::fs::remove_dir_all(root);
}

/// The `_meta` of a request of revision `2026-07-28` from client `name` 3 with `capabilities`.
pub(super) fn meta_2026(name: &str, capabilities: Value) -> Value {
    json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": capabilities,
        "io.modelcontextprotocol/clientInfo": {"name": name, "version": "3"}})
}

/// One request of revision `2026-07-28`: no `initialize`, no session, the version in a header and
/// in `_meta`, `Mcp-Method` and `Mcp-Name` as the revision requires.
pub(super) async fn post_2026(
    port: u16,
    path: &str,
    token: &str,
    method: &str,
    params: Value,
) -> Reply {
    let auth = format!("Bearer {token}");
    let version = params["_meta"]["io.modelcontextprotocol/protocolVersion"]
        .as_str()
        .unwrap_or("2026-07-28")
        .to_owned();
    // `Mcp-Name` names the tool of `tools/call`, the task of `tasks/*`, the URI of `resources/read`.
    let name = params["name"]
        .as_str()
        .or_else(|| params["taskId"].as_str())
        .or_else(|| {
            params["uri"]
                .as_str()
                .filter(|_| method == "resources/read")
        })
        .unwrap_or_default()
        .to_owned();
    let mut headers = vec![
        ("Authorization", auth.as_str()),
        ("MCP-Protocol-Version", version.as_str()),
        ("Mcp-Method", method),
    ];
    if !name.is_empty() {
        headers.push(("Mcp-Name", name.as_str()));
    }
    let r = post(
        port,
        path,
        &headers,
        &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}),
    )
    .await;
    assert!(
        r.header("mcp-session-id").is_none(),
        "no session: {}",
        r.body
    );
    r
}

/// SPEC-0221 v4 AK-9: a client of revision `2026-07-28` is served without `initialize` and
/// without a session; older versions stay listed; an unknown version is refused with the list.
#[tokio::test(flavor = "multi_thread")]
async fn a_client_of_2026_07_28_is_served_without_a_session() {
    let root = temp_dir("stateless");
    let config = temp_dir("stateless-config");
    std::fs::write(root.join("a.txt"), "hello").unwrap();
    let window = std::sync::Arc::new(AllowingWindow::default());
    let w: std::sync::Arc<dyn ferris_idea_mcp::window::Window> = window.clone();
    let server = HttpServer::start(Some(&config)).unwrap();
    let port = server.port();
    let token = server.token().to_owned();
    let permissions = ferris_idea_core::AgentPermissions {
        allow: Default::default(),
        file: Some(root.join("agent-permissions.toml")),
        problem: None,
    };
    // The server's default offer: the core set.
    let ide = IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
        .with_documents(DocumentRegistry::default())
        .with_window(w);
    server.add_workspace(ide).unwrap();
    let meta = meta_2026("agent-2026", json!({}));

    let r = post_2026(
        port,
        "/mcp",
        &token,
        "server/discover",
        json!({"_meta": meta}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let d = r.message();
    let versions = d["result"]["supportedVersions"].as_array().unwrap();
    for v in ["2026-07-28", "2025-11-25", "2025-06-18"] {
        assert!(versions.contains(&json!(v)), "{d}");
    }
    assert_eq!(
        d["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "ferris-idea"
    );
    assert!(d["result"]["capabilities"]["tools"].is_object(), "{d}");

    let r = post_2026(port, "/mcp", &token, "tools/list", json!({"_meta": meta})).await;
    let core = tool_names(&r.message());
    assert!(core.contains(&"find_tools".to_owned()), "{core:?}");
    assert!(!core.contains(&"git_status".to_owned()), "{core:?}");
    assert_eq!(r.message()["result"]["cacheScope"], "private");

    // The groups of the URL and of the request's own capabilities count for that request.
    let r = post_2026(
        port,
        "/mcp?tools=vcs",
        &token,
        "tools/list",
        json!({"_meta": meta}),
    )
    .await;
    let vcs = tool_names(&r.message());
    assert!(vcs.contains(&"git_status".to_owned()) && vcs.contains(&"find_tools".to_owned()));
    let own = meta_2026(
        "agent-2026",
        json!({"experimental": {"ferris-idea/tools": {"groups": ["database"]}}}),
    );
    let r = post_2026(
        port,
        "/mcp?tools=vcs",
        &token,
        "tools/list",
        json!({"_meta": own}),
    )
    .await;
    let db = tool_names(&r.message());
    assert!(
        db.contains(&"run_sql".to_owned()),
        "the request's own groups win: {db:?}"
    );
    assert!(!db.contains(&"git_status".to_owned()), "{db:?}");
    // Nothing carries over to the next request.
    let r = post_2026(port, "/mcp", &token, "tools/list", json!({"_meta": meta})).await;
    assert_eq!(tool_names(&r.message()), core);
    // An unknown group fails the request and names the known ones.
    let r = post_2026(
        port,
        "/mcp?tools=gits",
        &token,
        "tools/list",
        json!({"_meta": meta}),
    )
    .await;
    let m = r.message();
    let error = m["error"]["message"].as_str().unwrap_or_default();
    assert!(error.contains("gits") && error.contains("vcs"), "{m}");

    // A tool call; the window's question names the client of the request's `_meta`.
    let r = post_2026(
        port,
        "/mcp",
        &token,
        "tools/call",
        json!({"_meta": meta, "name": "read_file", "arguments": {"path": "a.txt"}}),
    )
    .await;
    assert!(text(&r.message()).contains("hello"), "{}", r.body);
    let r = post_2026(
        port,
        "/mcp",
        &token,
        "tools/call",
        json!({"_meta": meta, "name": "create_file",
            "arguments": {"dir": "", "name": "b.txt", "dry_run": false}}),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(root.join("b.txt").exists(), "{}", r.body);
    let clients = window.clients.lock().unwrap().clone();
    assert_eq!(clients, ["agent-2026 3"]);

    // A version the server does not know: refused with the versions it supports.
    let unknown = json!({"io.modelcontextprotocol/protocolVersion": "2099-01-01",
        "io.modelcontextprotocol/clientCapabilities": {}});
    let r = post_2026(
        port,
        "/mcp",
        &token,
        "tools/list",
        json!({"_meta": unknown}),
    )
    .await;
    let m = r.message();
    assert_eq!(m["error"]["code"], -32022, "{m}");
    assert!(m.to_string().contains("2026-07-28"), "{m}");

    // The token still guards every request.
    let r = post(
        port,
        "/mcp",
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "server/discover"),
        ],
        &json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": {"_meta": meta}}),
    )
    .await;
    assert_eq!(r.status, 401);
    server.stop();
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(config);
}

/// SPEC-0221 v7 AK-22: the window client of the command line discovers `2026-07-28` at the
/// window's server and calls without a session; the window's question names it.
#[tokio::test(flavor = "multi_thread")]
async fn the_window_client_speaks_2026_07_28() {
    let root = temp_dir("own-client");
    std::fs::write(root.join("a.txt"), "hello").unwrap();
    let window = std::sync::Arc::new(AllowingWindow::default());
    let w: std::sync::Arc<dyn ferris_idea_mcp::window::Window> = window.clone();
    let server = HttpServer::start(None).unwrap();
    let permissions = ferris_idea_core::AgentPermissions {
        allow: Default::default(),
        file: Some(root.join("agent-permissions.toml")),
        problem: None,
    };
    let ide = IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
        .with_documents(DocumentRegistry::default())
        .with_window(w);
    server.add_workspace(ide).unwrap();
    let running = ferris_idea_mcp::client::RunningWindow {
        pid: std::process::id(),
        port: server.port(),
        token: server.token().to_owned(),
        projects: vec![root.display().to_string()],
    };
    let created = root.join("b.txt");
    tokio::task::spawn_blocking(move || {
        let mut client = ferris_idea_mcp::client::Client::connect(&running, "own-client").unwrap();
        assert_eq!(client.protocol_version(), "2026-07-28");
        let text = client.call("read_file", json!({"path": "a.txt"})).unwrap();
        assert!(text.to_string().contains("hello"), "{text}");
        let args = json!({"dir": "", "name": "b.txt", "dry_run": false});
        client.call("create_file", args).unwrap();
    })
    .await
    .unwrap();
    assert!(created.exists());
    let clients = window.clients.lock().unwrap().clone();
    assert_eq!(clients.len(), 1, "{clients:?}");
    assert!(clients[0].starts_with("own-client "), "{clients:?}");
    server.stop();
    let _ = std::fs::remove_dir_all(root);
}

/// SPEC-0221 v4 AK-10: over stdio, a client of revision `2026-07-28` starts with
/// `server/discover` or a request, without `initialize`, and names its groups per request.
#[tokio::test]
async fn a_client_of_2026_07_28_is_served_over_stdio_without_initialize() {
    let root = temp_dir("stateless-stdio");
    let permissions = ferris_idea_core::AgentPermissions {
        allow: Default::default(),
        file: Some(root.join("agent-permissions.toml")),
        problem: None,
    };
    let server = IdeServer::with_permissions(Workspace::open(&root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"));
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    tokio::spawn(async move {
        let running = server.serve(tokio::io::split(server_io)).await.unwrap();
        let _ = running.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let meta = meta_2026("agent-2026", json!({}));
    let vcs = meta_2026(
        "agent-2026",
        json!({"experimental": {"ferris-idea/tools": {"groups": ["vcs"]}}}),
    );
    let mut answers = std::collections::HashMap::new();
    // One at a time: each answer before the next request.
    for m in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": {"_meta": meta}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {"_meta": vcs}}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": {"_meta": meta}}),
    ] {
        let id = m["id"].as_u64().unwrap();
        write.write_all(format!("{m}\n").as_bytes()).await.unwrap();
        loop {
            let line = tokio::time::timeout(std::time::Duration::from_secs(20), lines.next_line())
                .await
                .expect("an answer in time")
                .unwrap()
                .unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"].as_u64() == Some(id) {
                answers.insert(id, v);
                break;
            }
        }
    }
    let d = &answers[&1];
    assert!(
        d["result"]["supportedVersions"]
            .as_array()
            .is_some_and(|v| v.contains(&json!("2026-07-28"))),
        "{d}"
    );
    let with_vcs = tool_names(&answers[&2]);
    assert!(with_vcs.contains(&"git_status".to_owned()), "{with_vcs:?}");
    // The groups counted for that request only.
    let core = tool_names(&answers[&3]);
    assert!(!core.contains(&"git_status".to_owned()), "{core:?}");
    let _ = std::fs::remove_dir_all(root);
}

/// A server of `root` that may run programs (`run` granted), for the task tests.
fn running_server(root: &Path) -> IdeServer {
    let grants = root.with_extension("agent-permissions.toml");
    std::fs::write(
        &grants,
        format!(
            "[[workspace]]\npath = \"{}\"\nallow = [\"run\"]\n",
            root.display()
        ),
    )
    .unwrap();
    let permissions = ferris_idea_core::AgentPermissions {
        allow: [ferris_idea_core::Grant::Run].into_iter().collect(),
        file: Some(grants),
        problem: None,
    };
    IdeServer::with_permissions(Workspace::open(root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
        .with_documents(DocumentRegistry::default())
}

/// Polls `tasks/get` until the task ends (60 s at most); the last answer.
async fn task_end(port: u16, path: &str, token: &str, meta: &Value, id: &str) -> Value {
    for _ in 0..600 {
        let m = post_2026(
            port,
            path,
            token,
            "tasks/get",
            json!({"_meta": meta, "taskId": id}),
        )
        .await
        .message();
        let status = m["result"]["status"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if status != "working" {
            return m;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("task {id} did not end");
}

/// SPEC-0221 v5 AK-11: the Tasks extension over HTTP without a session.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_long_call_becomes_a_task_over_http() {
    let root = temp_dir("tasks");
    let other = temp_dir("tasks-other");
    std::fs::write(root.join("a.txt"), "hello").unwrap();
    let server = HttpServer::start(None).unwrap();
    let (port, token) = (server.port(), server.token().to_owned());
    let url = server.add_workspace(running_server(&root)).unwrap();
    let path = url
        .trim_start_matches(&format!("http://127.0.0.1:{port}"))
        .to_owned();
    let other_url = server.add_workspace(running_server(&other)).unwrap();
    let other_path = other_url
        .trim_start_matches(&format!("http://127.0.0.1:{port}"))
        .to_owned();
    let plain = meta_2026("agent-2026", json!({}));
    let meta = meta_2026(
        "agent-2026",
        json!({"extensions": {"io.modelcontextprotocol/tasks": {}}}),
    );

    // Offered in `server/discover`, not in the `initialize` of an earlier revision.
    let d = post_2026(
        port,
        &path,
        &token,
        "server/discover",
        json!({"_meta": plain}),
    )
    .await;
    let d = d.message();
    assert!(
        d["result"]["capabilities"]["extensions"]["io.modelcontextprotocol/tasks"].is_object(),
        "{d}"
    );
    let init = post(
        port,
        &path,
        &[("Authorization", &format!("Bearer {token}"))],
        &json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "old", "version": "0"}}}),
    )
    .await
    .message();
    assert!(init["result"]["serverInfo"].is_object(), "{init}");
    assert!(
        !init.to_string().contains("io.modelcontextprotocol/tasks"),
        "{init}"
    );

    // A quick call is answered directly.
    let r = post_2026(
        port,
        &path,
        &token,
        "tools/call",
        json!({"_meta": meta, "name": "read_file", "arguments": {"path": "a.txt"}}),
    )
    .await;
    assert!(text(&r.message()).contains("hello"), "{}", r.body);

    // A long one with a task handle.
    let r = post_2026(
        port,
        &path,
        &token,
        "tools/call",
        json!({"_meta": meta, "name": "run_command", "arguments": {
            "command": ["sh", "-c", "sleep 4; echo finished-late"], "dry_run": false}}),
    )
    .await
    .message();
    assert_eq!(r["result"]["resultType"], "task", "{r}");
    assert_eq!(r["result"]["status"], "working", "{r}");
    assert_eq!(r["result"]["ttlMs"], 3_600_000, "{r}");
    let id = r["result"]["taskId"].as_str().unwrap().to_owned();
    assert!(
        id.len() == 64 && id.chars().all(|c| c.is_ascii_hexdigit()),
        "{id}"
    );

    // Another project does not know it; a client without the extension cannot ask.
    let m = post_2026(
        port,
        &other_path,
        &token,
        "tasks/get",
        json!({"_meta": meta, "taskId": id}),
    )
    .await
    .message();
    assert_eq!(m["error"]["code"], -32602, "{m}");
    let m = post_2026(
        port,
        &path,
        &token,
        "tasks/get",
        json!({"_meta": plain, "taskId": id}),
    )
    .await
    .message();
    assert_eq!(m["error"]["code"], -32021, "{m}");

    let m = post_2026(
        port,
        &path,
        &token,
        "tasks/get",
        json!({"_meta": meta, "taskId": id}),
    )
    .await
    .message();
    assert_eq!(m["result"]["status"], "working", "{m}");
    let done = task_end(port, &path, &token, &meta, &id).await;
    assert_eq!(done["result"]["status"], "completed", "{done}");
    assert!(
        done["result"]["result"]
            .to_string()
            .contains("finished-late"),
        "{done}"
    );

    // `tasks/cancel` stops the program.
    let r = post_2026(
        port,
        &path,
        &token,
        "tools/call",
        json!({"_meta": meta, "name": "run_command", "arguments": {
            "command": ["sh", "-c", "echo up > started.txt; sleep 4; echo late > marker.txt"],
            "dry_run": false}}),
    )
    .await
    .message();
    let id = r["result"]["taskId"].as_str().expect("a task").to_owned();
    wait_for_file(&root.join("started.txt")).await;
    let m = post_2026(
        port,
        &path,
        &token,
        "tasks/cancel",
        json!({"_meta": meta, "taskId": id}),
    )
    .await
    .message();
    assert!(m["result"].is_object(), "{m}");
    let ended = task_end(port, &path, &token, &meta, &id).await;
    assert_eq!(ended["result"]["status"], "cancelled", "{ended}");
    tokio::time::sleep(std::time::Duration::from_secs(6)).await;
    assert!(
        !root.join("marker.txt").exists(),
        "the cancelled program ran to its end"
    );
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(last["result"], "cancelled", "{log}");
    server.stop();
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(other);
}

/// SPEC-0221 v5 AK-12: over stdio, a long call answers with a task handle that completes.
#[tokio::test]
async fn a_long_call_becomes_a_task_over_stdio() {
    let root = temp_dir("tasks-stdio");
    let server = running_server(&root);
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    tokio::spawn(async move {
        let running = server.serve(tokio::io::split(server_io)).await.unwrap();
        let _ = running.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let meta = meta_2026(
        "agent-2026",
        json!({"extensions": {"io.modelcontextprotocol/tasks": {}}}),
    );
    let mut next = 0;
    let mut ask = async |method: &str, params: Value| -> Value {
        next += 1;
        let m = json!({"jsonrpc": "2.0", "id": next, "method": method, "params": params});
        write.write_all(format!("{m}\n").as_bytes()).await.unwrap();
        loop {
            let line = tokio::time::timeout(std::time::Duration::from_secs(30), lines.next_line())
                .await
                .expect("an answer in time")
                .unwrap()
                .unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"].as_u64() == Some(next) {
                return v;
            }
        }
    };
    let r = ask(
        "tools/call",
        json!({"_meta": meta, "name": "run_command", "arguments": {
            "command": ["sh", "-c", "sleep 3; echo stdio-late"], "dry_run": false}}),
    )
    .await;
    assert_eq!(r["result"]["resultType"], "task", "{r}");
    let id = r["result"]["taskId"].as_str().unwrap().to_owned();
    let mut done = Value::Null;
    for _ in 0..600 {
        done = ask("tasks/get", json!({"_meta": meta, "taskId": id})).await;
        if done["result"]["status"] != "working" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(done["result"]["status"], "completed", "{done}");
    assert!(done.to_string().contains("stdio-late"), "{done}");
    let _ = std::fs::remove_dir_all(root);
}
