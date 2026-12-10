//! SPEC-0221 v6: `subscriptions/listen` of revision `2026-07-28` over HTTP and stdio.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_core::Workspace;
use ferris_idea_mcp::IdeServer;
use ferris_idea_mcp::http::HttpServer;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-listen-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn server_for(root: &Path) -> IdeServer {
    let permissions = ferris_idea_core::AgentPermissions {
        allow: Default::default(),
        file: Some(root.join("agent-permissions.toml")),
        problem: None,
    };
    IdeServer::with_permissions(Workspace::open(root).unwrap(), permissions)
        .with_plugins_dir(root.join(".test-plugins"))
}

fn meta() -> Value {
    json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": "listener", "version": "1"}})
}

/// One open HTTP exchange whose response is read as it comes.
struct Exchange {
    stream: tokio::net::TcpStream,
    text: String,
    ended: bool,
}

impl Exchange {
    /// Sends `subscriptions/listen` with request id `id` and `filter`, with `auth` as the
    /// `Authorization` header.
    async fn listen(port: u16, auth: &str, id: u64, filter: Value) -> Self {
        let body = json!({"jsonrpc": "2.0", "id": id, "method": "subscriptions/listen",
            "params": {"_meta": meta(), "notifications": filter}})
        .to_string();
        let request = format!(
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\nAuthorization: {auth}\r\n\
             MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: subscriptions/listen\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        Exchange {
            stream,
            text: String::new(),
            ended: false,
        }
    }

    /// Reads until the text holds `needle` or the response ends (10 s at most); whether it holds it.
    async fn until(&mut self, needle: &str) -> bool {
        self.until_within(needle, Duration::from_secs(10)).await
    }

    /// As [`Self::until`], waiting `timeout` at most.
    async fn until_within(&mut self, needle: &str, timeout: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + timeout;
        let mut buf = [0u8; 4096];
        while !self.text.contains(needle) && !self.ended {
            match tokio::time::timeout_at(deadline, self.stream.read(&mut buf)).await {
                Ok(Ok(0)) | Ok(Err(_)) => self.ended = true,
                Ok(Ok(n)) => self.text.push_str(&String::from_utf8_lossy(&buf[..n])),
                Err(_) => break,
            }
        }
        self.text.contains(needle)
    }

    /// The JSON-RPC messages of the event stream so far.
    fn messages(&self) -> Vec<Value> {
        self.text
            .lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .filter_map(|d| serde_json::from_str(d.trim()).ok())
            .collect()
    }

    fn status(&self) -> &str {
        self.text.split(' ').nth(1).unwrap_or_default()
    }
}

/// SPEC-0221 v6 AK-14: a listen stream over HTTP is acknowledged with the honoured filter, bounded
/// per token, frees its place when closed and ends with a result when the project closes.
#[tokio::test(flavor = "multi_thread")]
async fn a_listen_stream_over_http() {
    let root = temp_dir("http");
    let server = HttpServer::start(None).unwrap();
    let port = server.port();
    let auth = format!("Bearer {}", server.token());
    server.add_workspace(server_for(&root)).unwrap();
    let filter = json!({"toolsListChanged": true, "resourceSubscriptions": ["file:///x"]});

    // Without the token nothing reaches MCP.
    let mut refused = Exchange::listen(port, "Bearer wrong", 1, filter.clone()).await;
    refused.until("\r\n\r\n").await;
    assert_eq!(refused.status(), "401", "{}", refused.text);

    let mut first = Exchange::listen(port, &auth, 7, filter.clone()).await;
    assert!(first.until("acknowledged").await, "{}", first.text);
    assert!(first.text.contains("text/event-stream"), "{}", first.text);
    let ack = &first.messages()[0];
    assert_eq!(
        ack["method"], "notifications/subscriptions/acknowledged",
        "{ack}"
    );
    assert_eq!(
        ack["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
        7
    );
    assert_eq!(
        ack["params"]["notifications"],
        json!({"toolsListChanged": true})
    );

    // Eight streams per token and project; the ninth ends with an error.
    let mut open = Vec::new();
    for id in 8..15 {
        let mut e = Exchange::listen(port, &auth, id, filter.clone()).await;
        assert!(e.until("acknowledged").await, "{}", e.text);
        open.push(e);
    }
    let mut ninth = Exchange::listen(port, &auth, 15, filter.clone()).await;
    assert!(
        ninth.until("too many listen streams").await,
        "{}",
        ninth.text
    );
    let error = ninth
        .messages()
        .into_iter()
        .find(|m| m.get("error").is_some())
        .unwrap();
    assert_eq!(error["error"]["code"], -32600, "{error}");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("at most 8")
    );

    // A stream its client closes frees its place.
    drop(open.pop());
    let mut freed = false;
    for id in 100..150 {
        let mut e = Exchange::listen(port, &auth, id, filter.clone()).await;
        // A refused stream ends with its error right after the acknowledgment.
        e.until("acknowledged").await;
        e.until_within("too many", Duration::from_millis(500)).await;
        if !e.text.contains("too many") && e.text.contains("acknowledged") {
            freed = true;
            open.push(e);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(freed, "a closed stream freed its place");

    // Closing the project ends its streams with a result.
    assert!(server.remove_workspace(&root).unwrap());
    assert!(first.until("\"resultType\"").await, "{}", first.text);
    let end = first.messages().into_iter().find(|m| m["id"] == 7).unwrap();
    assert_eq!(end["result"]["resultType"], "complete", "{end}");
    assert_eq!(
        end["result"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
        7
    );
    server.stop();
    let _ = std::fs::remove_dir_all(root);
}

/// Reads stdio lines until `want` holds for one (`timeout` at most); the lines read.
async fn read_until<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut tokio::io::Lines<R>,
    timeout: Duration,
    want: impl Fn(&Value) -> bool,
) -> Vec<Value> {
    let mut read = Vec::new();
    let deadline = tokio::time::Instant::now() + timeout;
    while let Ok(Ok(Some(line))) = tokio::time::timeout_at(deadline, lines.next_line()).await {
        let v: Value = serde_json::from_str(&line).unwrap();
        let done = want(&v);
        read.push(v);
        if done {
            break;
        }
    }
    read
}

fn list_changed(v: &Value) -> bool {
    v["method"] == "notifications/tools/list_changed"
}

/// SPEC-0221 v6 AK-15: over stdio a listener hears once of each change of the offered tools,
/// and nothing after it cancelled its stream; a session cannot listen.
#[tokio::test]
async fn a_listen_stream_over_stdio() {
    let root = temp_dir("stdio");
    let server = server_for(&root);
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    tokio::spawn(async move {
        let running = server.serve(tokio::io::split(server_io)).await.unwrap();
        let _ = running.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let mut send = async |m: Value| {
        write.write_all(format!("{m}\n").as_bytes()).await.unwrap();
    };
    let find = |id: u64, group: &str| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"_meta": meta(),
            "name": "find_tools", "arguments": {"group": group, "enable": true}}})
    };

    send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "subscriptions/listen",
        "params": {"_meta": meta(), "notifications": {"toolsListChanged": true}}}),
    )
    .await;
    let read = read_until(&mut lines, Duration::from_secs(20), |v| {
        v["method"] == "notifications/subscriptions/acknowledged"
    })
    .await;
    assert_eq!(
        read.last().unwrap()["params"]["notifications"],
        json!({"toolsListChanged": true}),
        "{read:?}"
    );

    // `find_tools` enables the Git tools: one notification, carrying only its subscription id.
    send(find(2, "vcs")).await;
    let mut read = read_until(&mut lines, Duration::from_secs(20), |v| v["id"] == 2).await;
    if !read.iter().any(list_changed) {
        read.extend(read_until(&mut lines, Duration::from_secs(10), list_changed).await);
    }
    let changed: Vec<&Value> = read.iter().filter(|v| list_changed(v)).collect();
    assert_eq!(changed.len(), 1, "{read:?}");
    assert_eq!(
        changed[0]["params"],
        json!({"_meta": {"io.modelcontextprotocol/subscriptionId": 1}})
    );

    // The same group again changes nothing: no notification.
    send(find(3, "vcs")).await;
    let mut read = read_until(&mut lines, Duration::from_secs(20), |v| v["id"] == 3).await;
    read.extend(read_until(&mut lines, Duration::from_millis(500), list_changed).await);
    assert!(!read.iter().any(list_changed), "{read:?}");

    // After the client cancelled its stream it hears of no change.
    send(
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": 1, "reason": "done"}}),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    send(find(4, "database")).await;
    let mut read = read_until(&mut lines, Duration::from_secs(20), |v| v["id"] == 4).await;
    assert!(
        read.iter()
            .any(|v| v["id"] == 4 && v["result"]["isError"] != true),
        "{read:?}"
    );
    read.extend(read_until(&mut lines, Duration::from_millis(500), list_changed).await);
    assert!(!read.iter().any(list_changed), "{read:?}");

    // A session of an earlier revision cannot listen.
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    let server = server_for(&root);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(tokio::io::split(server_io)).await {
            let _ = running.waiting().await;
        }
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    for m in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "old", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "subscriptions/listen",
            "params": {"notifications": {"toolsListChanged": true}}}),
    ] {
        write.write_all(format!("{m}\n").as_bytes()).await.unwrap();
    }
    let read = read_until(&mut lines, Duration::from_secs(20), |v| v["id"] == 2).await;
    let refused = read.last().unwrap();
    assert_eq!(refused["error"]["code"], -32601, "{read:?}");
    let _ = std::fs::remove_dir_all(root);
}
