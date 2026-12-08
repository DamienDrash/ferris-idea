//! The session bridge of a Claude plan session (`SPEC-0368` behaviours 20–22, S5): Ferris IDEA's
//! tools reach one plan session through an MCP server named `ferris-idea` in the session's
//! `--mcp-config`. That server is the running Ferris IDEA binary (`ferris-idea claude-bridge
//! <socket>`, [`run_client`]), a stdio pipe to the project window over a Unix domain socket in the
//! session's private folder. It presents a 32-byte random token from the configuration file
//! (0600); the window ([`serve`]) refuses a connection without it, with another one, from another
//! user and after the session ended.
//!
//! The window serves the workspace's tools with the person's agent rights through an
//! [`IdeServer`](crate::IdeServer) and adds, for this session only, the approval tool `approve`
//! whose requests go to the session's request dock ([`Approver`]). Between the two it answers
//! `server/discover` at once with "method not found", names the client `claude-plan:<id>` in the
//! `initialize` it passes on, and leaves out every tool a plan session may not have: a chat's
//! bridge offers only tools that change nothing (behaviour 18), and no bridge offers a tool that
//! starts, prompts or answers plan sessions or changes settings (behaviour 20).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// The server's name in the session's `--mcp-config`.
pub const SERVER_NAME: &str = "ferris-idea";
/// The approval tool's name on the bridge (Claude Code calls it `mcp__ferris-idea__approve`).
pub const APPROVE: &str = "approve";
/// The environment variable that carries the token from the configuration file to
/// [`run_client`].
pub const TOKEN_VAR: &str = "FERRIS_IDEA_BRIDGE_TOKEN";
/// The socket's file name in the session folder.
pub const SOCKET: &str = "bridge.sock";
/// The configuration's file name in the session folder.
pub const CONFIG: &str = "mcp.json";
/// The longest message read from the client.
const MAX_LINE: usize = 16 * 1024 * 1024;
/// How long the client has to present its token.
const TOKEN_WAIT: Duration = Duration::from_secs(5);

/// Which tools the bridge offers (behaviours 18 and 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// The workspace's tools with the person's agent rights.
    Agent,
    /// A chat: only the tools that change nothing (reading, searching, context).
    Chat,
}

/// Answers one approval request (behaviour 22): the text of the tool's answer, as
/// `claude_session::allow` / `deny` make it.
pub type Approver =
    Arc<dyn Fn(Value) -> Pin<Box<dyn Future<Output = String> + Send>> + Send + Sync>;

/// One session's bridge settings.
#[derive(Clone)]
pub struct Session {
    /// The session's id, for the client name `claude-plan:<id>`.
    pub id: String,
    /// The token in the configuration file (64 hex digits).
    pub token: String,
    /// Which tools are offered.
    pub offer: Offer,
    /// Where approvals go.
    pub approver: Approver,
    /// False once the session ended: new connections are refused.
    pub alive: Arc<AtomicBool>,
    /// The user id a client must have.
    pub uid: u32,
}

/// Whether a tool may be offered to a plan session (behaviour 20, 18).
pub fn offered(tool: &str, offer: Offer) -> bool {
    // Never one that starts, prompts, queues into or answers plan sessions, or changes settings.
    let never = tool.starts_with("claude_plan")
        || tool == "ai_queue"
        || tool.starts_with("agent_host")
        || tool.starts_with("agent_control");
    if never {
        return false;
    }
    let Some(e) = crate::effects::effect(tool) else {
        return false;
    };
    if e.changes.contains(&crate::effects::Change::Settings) {
        return false;
    }
    match offer {
        Offer::Agent => true,
        Offer::Chat => e.changes.is_empty(),
    }
}

/// The approval tool's definition on the bridge.
fn approve_tool() -> Value {
    json!({
        "name": APPROVE,
        "description": "Asks the person in Ferris IDEA whether Claude Code may use a tool.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "tool_name": {"type": "string"},
                "input": {"type": "object"},
                "tool_use_id": {"type": "string"}
            },
            "required": ["tool_name", "input"]
        }
    })
}

fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Writes the session folder (0700) and its MCP configuration (0600) for `program` (the running
/// Ferris IDEA binary by absolute path); the configuration's path.
pub fn write_config(folder: &Path, program: &Path, token: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    let config = json!({
        "mcpServers": {
            SERVER_NAME: {
                "type": "stdio",
                "command": program,
                "args": ["claude-bridge", folder.join(SOCKET)],
                "env": {TOKEN_VAR: token}
            }
        }
    });
    let file = folder.join(CONFIG);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(&file)?;
    std::io::Write::write_all(&mut f, config.to_string().as_bytes())?;
    Ok(file)
}

/// `ferris-idea claude-bridge <socket>`: connects to the window, presents the token of
/// [`TOKEN_VAR`] and pipes standard input and output through until either side ends.
#[cfg(unix)]
pub fn run_client(socket: &Path) -> std::io::Result<()> {
    use std::io::{Read, Write};
    let token = std::env::var(TOKEN_VAR)
        .map_err(|_| std::io::Error::other(format!("{TOKEN_VAR} is not set")))?;
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    stream.write_all(format!("{token}\n").as_bytes())?;
    let mut back = stream.try_clone()?;
    let out = std::thread::spawn(move || {
        let mut stdout = std::io::stdout();
        let mut buf = [0u8; 64 * 1024];
        loop {
            match back.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if stdout
                        .write_all(&buf[..n])
                        .and_then(|_| stdout.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    });
    let mut stdin = std::io::stdin();
    let _ = std::io::copy(&mut stdin, &mut stream);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = out.join();
    Ok(())
}

/// Serves `session` on `listener` until the session ends: each connection that passes the checks
/// gets its own server made by `server` (the workspace with the person's rights and the window).
#[cfg(unix)]
pub async fn serve(
    listener: tokio::net::UnixListener,
    session: Session,
    server: Arc<dyn Fn() -> crate::IdeServer + Send + Sync>,
) {
    while session.alive.load(Ordering::SeqCst) {
        let Ok((stream, _)) = listener.accept().await else {
            break;
        };
        let session = session.clone();
        let server = server.clone();
        tokio::spawn(async move {
            let _ = connection(stream, session, server).await;
        });
    }
}

#[cfg(unix)]
async fn connection(
    stream: tokio::net::UnixStream,
    session: Session,
    server: Arc<dyn Fn() -> crate::IdeServer + Send + Sync>,
) -> std::io::Result<()> {
    use rmcp::ServiceExt;
    if !session.alive.load(Ordering::SeqCst) {
        return Ok(());
    }
    let peer = stream.peer_cred()?;
    if peer.uid() != session.uid {
        return Ok(());
    }
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    let mut first = Vec::new();
    let got = tokio::time::timeout(
        TOKEN_WAIT,
        (&mut read).take(256).read_until(b'\n', &mut first),
    )
    .await;
    if !matches!(got, Ok(Ok(_))) {
        return Ok(());
    }
    let presented = String::from_utf8_lossy(&first).trim().to_owned();
    if !same_secret(presented.as_bytes(), session.token.as_bytes()) {
        return Ok(());
    }

    // The workspace's server on one end of a pipe, this proxy on the other.
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    let (their_read, their_write) = tokio::io::split(theirs);
    // The workspace's server is made off the runtime's threads: `server/discover` is answered
    // at once while it opens the workspace (AK-23); what Claude Code sends meanwhile waits in the
    // pipe.
    let running = tokio::spawn(async move {
        let Ok(ide) = tokio::task::spawn_blocking(move || server()).await else {
            return;
        };
        if let Ok(service) = ide.serve((their_read, their_write)).await {
            let _ = service.waiting().await;
        }
    });
    let (our_read, mut our_write) = tokio::io::split(ours);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if write.write_all(line.as_bytes()).await.is_err()
                || write.write_all(b"\n").await.is_err()
            {
                break;
            }
            let _ = write.flush().await;
        }
    });
    let lists: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
    // From the server to Claude Code: tool lists filtered, the approval tool added.
    let from_server = {
        let tx = tx.clone();
        let lists = lists.clone();
        let offer = session.offer;
        tokio::spawn(async move {
            let mut lines = BufReader::new(our_read).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let mut v: Value = match serde_json::from_str(&line) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let is_list = v.get("id").is_some_and(|id| {
                    let mut l = lists.lock().unwrap_or_else(|e| e.into_inner());
                    let at = l.iter().position(|x| x == id);
                    at.map(|i| l.remove(i)).is_some()
                });
                if is_list && let Some(tools) = v["result"]["tools"].as_array_mut() {
                    tools.retain(|t| t["name"].as_str().is_some_and(|n| offered(n, offer)));
                    tools.push(approve_tool());
                }
                if tx.send(v.to_string()).is_err() {
                    break;
                }
            }
        })
    };
    // From Claude Code to the server.
    let mut lines = read;
    loop {
        let mut buf = Vec::new();
        let n = (&mut lines)
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut buf)
            .await?;
        if n == 0 || buf.len() > MAX_LINE || !session.alive.load(Ordering::SeqCst) {
            break;
        }
        let Ok(mut v) = serde_json::from_slice::<Value>(&buf) else {
            continue;
        };
        let id = v.get("id").cloned();
        let method = v["method"].as_str().unwrap_or_default().to_owned();
        match method.as_str() {
            // The newer protocol is not served yet: an error at once, never silence (AK-23).
            "server/discover" => {
                if let Some(id) = id {
                    let _ = tx.send(error(id, -32601, "method not found"));
                }
                continue;
            }
            "initialize" => {
                v["params"]["clientInfo"]["name"] = json!(format!("claude-plan:{}", session.id));
            }
            "tools/list" => {
                if let Some(id) = &id {
                    lists
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(id.clone());
                }
            }
            "tools/call" => {
                let name = v["params"]["name"].as_str().unwrap_or_default().to_owned();
                if name == APPROVE {
                    let approver = session.approver.clone();
                    let arguments = v["params"]["arguments"].clone();
                    let tx = tx.clone();
                    tokio::spawn(async move {
                        let answer = approver(arguments).await;
                        if let Some(id) = id {
                            let _ = tx.send(
                                json!({"jsonrpc": "2.0", "id": id, "result": {
                                    "content": [{"type": "text", "text": answer}]
                                }})
                                .to_string(),
                            );
                        }
                    });
                    continue;
                }
                if !offered(&name, session.offer) {
                    if let Some(id) = id {
                        let _ = tx.send(error(id, -32602, "tool not offered to this session"));
                    }
                    continue;
                }
            }
            _ => {}
        }
        let mut line = v.to_string();
        line.push('\n');
        if our_write.write_all(line.as_bytes()).await.is_err() {
            break;
        }
    }
    drop(our_write);
    running.abort();
    from_server.abort();
    drop(tx);
    let _ = writer.await;
    Ok(())
}

fn error(id: Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-bridge-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn own_uid() -> u32 {
        ferris_idea_core::shell_env::own_account()
            .map(|(u, _)| u)
            .unwrap()
    }

    async fn start(
        tag: &str,
        offer: Offer,
    ) -> (
        PathBuf,
        String,
        Arc<AtomicBool>,
        Arc<std::sync::Mutex<Vec<Value>>>,
    ) {
        let dir = folder(tag);
        let root = dir.join("project");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.txt"), "hello\n").unwrap();
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).unwrap();
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let alive = Arc::new(AtomicBool::new(true));
        let asked: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
        let seen = asked.clone();
        let approver: Approver = Arc::new(move |args| {
            seen.lock().unwrap().push(args.clone());
            Box::pin(async move {
                json!({"behavior": "allow", "updatedInput": args["input"]}).to_string()
            })
        });
        let socket = dir.join(SOCKET);
        let listener = tokio::net::UnixListener::bind(&socket).unwrap();
        let session = Session {
            id: "s1".into(),
            token: token.clone(),
            offer,
            approver,
            alive: alive.clone(),
            uid: own_uid(),
        };
        let server: Arc<dyn Fn() -> crate::IdeServer + Send + Sync> = Arc::new(move || {
            crate::IdeServer::new(ferris_idea_core::Workspace::open(&root).unwrap())
        });
        tokio::spawn(serve(listener, session, server));
        (socket, token, alive, asked)
    }

    struct Client {
        lines: tokio::io::Lines<BufReader<tokio::net::unix::OwnedReadHalf>>,
        write: tokio::net::unix::OwnedWriteHalf,
    }

    impl Client {
        async fn connect(socket: &Path, token: &str) -> Client {
            let s = tokio::net::UnixStream::connect(socket).await.unwrap();
            let (r, mut w) = s.into_split();
            w.write_all(format!("{token}\n").as_bytes()).await.unwrap();
            Client {
                lines: BufReader::new(r).lines(),
                write: w,
            }
        }

        async fn send(&mut self, v: Value) {
            self.write
                .write_all(format!("{v}\n").as_bytes())
                .await
                .unwrap();
        }

        async fn answer(&mut self, id: i64) -> Value {
            loop {
                let line = tokio::time::timeout(Duration::from_secs(10), self.lines.next_line())
                    .await
                    .expect("an answer in time")
                    .unwrap()
                    .expect("the connection stays open");
                let v: Value = serde_json::from_str(&line).unwrap();
                if v["id"] == json!(id) {
                    return v;
                }
            }
        }
    }

    async fn refused(socket: &Path, token: &str) -> bool {
        let s = tokio::net::UnixStream::connect(socket).await.unwrap();
        let (mut r, mut w) = s.into_split();
        let _ = w.write_all(format!("{token}\n").as_bytes()).await;
        let _ = w
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"server/discover\"}\n")
            .await;
        // Refused: not one byte comes back and the window ends the connection. Linux reports the
        // end as a reset when the window closed with the request still unread (it never reads past
        // a wrong token), macOS as end of file; both are the end. The wait only keeps a connection
        // that stays open (not refused) from hanging the test.
        let mut buf = [0u8; 1];
        let ended = tokio::time::timeout(Duration::from_secs(60), r.read(&mut buf)).await;
        match ended {
            Ok(Ok(0)) => true,
            Ok(Err(e)) => e.kind() == std::io::ErrorKind::ConnectionReset,
            Ok(Ok(_)) | Err(_) => false,
        }
    }

    async fn handshake(c: &mut Client) {
        let start = std::time::Instant::now();
        c.send(
            json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover",
            "params": {"_meta": {"protocolVersion": "2026-07-28"}}}),
        )
        .await;
        let a = c.answer(1).await;
        assert_eq!(a["error"]["code"], -32601);
        assert!(start.elapsed() < Duration::from_secs(1), "at once");
        c.send(
            json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {"roots": {}, "elicitation": {}},
            "clientInfo": {"name": "claude-code", "version": "2.1.334"}}}),
        )
        .await;
        let a = c.answer(2).await;
        assert!(a["result"]["protocolVersion"].is_string(), "{a}");
        c.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
    }

    async fn tools(c: &mut Client) -> Vec<String> {
        c.send(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}))
            .await;
        let a = c.answer(3).await;
        a["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// AK-10, AK-23: the token, the handshake as Claude Code 2.1.334 sends it, the tools with
    /// the approval tool, approvals to the dock, refused after the session ended.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_bridge_takes_only_its_session() {
        let (socket, token, alive, asked) = start("agent", Offer::Agent).await;
        assert!(refused(&socket, "").await, "no token");
        assert!(refused(&socket, &"0".repeat(64)).await, "another token");
        assert!(refused(&socket, &token[..63]).await, "one character short");

        let mut c = Client::connect(&socket, &token).await;
        handshake(&mut c).await;
        let names = tools(&mut c).await;
        assert!(names.iter().any(|n| n == APPROVE));
        assert!(names.iter().any(|n| n == "read_file"), "{names:?}");
        assert!(
            !names
                .iter()
                .any(|n| n.starts_with("claude_plan") || n == "ai_queue")
        );
        c.send(json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {
            "name": APPROVE,
            "arguments": {"tool_name": "Edit", "input": {"file_path": "/p/a"}, "tool_use_id": "t1"}}}))
            .await;
        let a = c.answer(4).await;
        let text = a["result"]["content"][0]["text"].as_str().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(text).unwrap(),
            json!({"behavior": "allow", "updatedInput": {"file_path": "/p/a"}})
        );
        assert_eq!(asked.lock().unwrap().len(), 1);
        c.send(
            json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {
            "name": "read_file", "arguments": {"path": "a.txt"}}}),
        )
        .await;
        let a = c.answer(5).await;
        assert!(a.to_string().contains("hello"), "{a}");

        // A changing tool reaches the server, which applies the person's rights itself.
        c.send(
            json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
            "name": "create_file", "arguments": {"path": "b.txt", "text": "x"}}}),
        )
        .await;
        let a = c.answer(7).await;
        assert_ne!(
            a["error"]["message"], "tool not offered to this session",
            "{a}"
        );

        alive.store(false, Ordering::SeqCst);
        assert!(refused(&socket, &token).await, "after the session ended");
        let _ = std::fs::remove_dir_all(socket.parent().unwrap());
    }

    /// AK-26: a chat's bridge lists only tools that change nothing; others are refused.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_chat_gets_only_tools_that_change_nothing() {
        let (socket, token, _alive, _) = start("chat", Offer::Chat).await;
        let mut c = Client::connect(&socket, &token).await;
        handshake(&mut c).await;
        let names = tools(&mut c).await;
        assert!(names.iter().any(|n| n == "read_file"));
        for n in names.iter().filter(|n| *n != APPROVE) {
            assert!(
                crate::effects::effect(n).is_some_and(|e| e.changes.is_empty()),
                "{n} changes something"
            );
        }
        c.send(
            json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {
            "name": "create_file", "arguments": {"path": "b.txt", "text": "x"}}}),
        )
        .await;
        let a = c.answer(6).await;
        assert_eq!(a["error"]["code"], -32602);
        assert!(!socket.parent().unwrap().join("project/b.txt").exists());
        let _ = std::fs::remove_dir_all(socket.parent().unwrap());
    }

    #[test]
    fn the_configuration_is_private_and_names_the_bridge() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("config").join("session");
        let file = write_config(
            &dir,
            Path::new("/Applications/Ferris IDEA/ferris-idea"),
            "ab12",
        )
        .unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&dir), mode(&file)), (0o700, 0o600));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let s = &v["mcpServers"][SERVER_NAME];
        assert_eq!(s["args"][0], "claude-bridge");
        assert_eq!(s["env"][TOKEN_VAR], "ab12");
        assert!(s["args"][1].as_str().unwrap().ends_with(SOCKET));
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}
