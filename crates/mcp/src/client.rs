//! A small MCP client for the running window's HTTP server (`SPEC-0221`), used by the command line
//! (`ferris-idea quit`, `SPEC-0261` v2 behaviour 11). It finds running windows through their discovery
//! files and speaks JSON-RPC over plain HTTP/1.1 to `127.0.0.1`.

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

/// How long one request may take: a call can wait for the user's answer in the window (2 minutes)
/// and for saving files.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(180);
/// The revision spoken without a session (`SPEC-0221` v7 behaviour 25).
const STATELESS: &str = "2026-07-28";
/// The revision of a session, for a window that does not offer [`STATELESS`].
const SESSION: &str = "2025-06-18";

/// A running window found through its discovery file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningWindow {
    /// Its process id.
    pub pid: u32,
    /// The port it listens on (127.0.0.1).
    pub port: u16,
    /// The bearer token of this start.
    pub token: String,
    /// Project roots it serves.
    pub projects: Vec<String>,
}

/// The windows that serve MCP over HTTP for the user whose settings folder is `config_dir`, by
/// process id; files of processes that no longer run are skipped.
pub fn running_windows(config_dir: &Path) -> Vec<RunningWindow> {
    let Ok(entries) = std::fs::read_dir(config_dir.join("mcp-http")) else {
        return Vec::new();
    };
    let mut found: Vec<RunningWindow> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            let pid = u32::try_from(v["pid"].as_u64()?).ok()?;
            Some(RunningWindow {
                pid,
                port: u16::try_from(v["port"].as_u64()?).ok()?,
                token: v["token"].as_str()?.to_owned(),
                projects: v["projects"]
                    .as_array()
                    .map(|ps| {
                        ps.iter()
                            .filter_map(|p| p["root"].as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .filter(|w| alive(w.pid))
        .collect();
    found.sort_by_key(|w| w.pid);
    found
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    pid == std::process::id()
        || std::process::Command::new("kill")
            .arg("-0")
            .arg(pid.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

/// Without a check of other processes a discovery file of a window that ended could name a port
/// someone else holds now, so off Unix only this process's own file counts (`SPEC-0321` v6
/// behaviour 8a).
#[cfg(not(unix))]
fn alive(pid: u32) -> bool {
    pid == std::process::id()
}

/// A connected MCP session with a window.
pub struct Client {
    port: u16,
    token: String,
    /// The route: `/mcp` (the first project) or `/mcp/<id>` of one project.
    path: String,
    session: Option<String>,
    /// The `_meta` of every request of revision `2026-07-28` (no session); `None` with a session.
    meta: Option<Value>,
    next_id: u64,
    /// How long one request may take ([`REQUEST_TIMEOUT`] unless set otherwise).
    timeout: Duration,
    /// When every request ends at the latest, whatever its own limit ([`Client::set_deadline`]).
    deadline: Option<std::time::Instant>,
}

/// Why a call within a limit failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// No answer within the limit; the call was withdrawn (`SPEC-0261` v10 behaviour 11).
    TimedOut,
    /// Refused, failed, or the window could not be reached: the error text.
    Failed(String),
}

impl Client {
    /// Connects to the first project of `window` as client `name` (the name the window shows when it
    /// asks for a right).
    pub fn connect(window: &RunningWindow, name: &str) -> Result<Self, String> {
        Self::connect_path(window, "/mcp".into(), name)
    }

    /// Connects to the route of the project at `root` (as the discovery file names it), so the
    /// client reaches only that project's windows (`SPEC-0319` behaviour 34).
    pub fn connect_project(window: &RunningWindow, root: &str, name: &str) -> Result<Self, String> {
        let id = crate::http::workspace_id(Path::new(root));
        Self::connect_path(window, format!("/mcp/{id}"), name)
    }

    /// [`Client::connect`] that gives up after `limit` (the whole handshake, not each of its
    /// requests), also for every later request until [`Client::set_timeout`] changes it.
    pub fn connect_within(
        window: &RunningWindow,
        name: &str,
        limit: Duration,
    ) -> Result<Self, String> {
        Self::connect_path_within(window, "/mcp".into(), name, limit, true)
    }

    /// [`Client::connect`] with a session of `2025-06-18` even when the window offers
    /// `2026-07-28`: for tests whose subject is what a session keeps, such as a denial that is
    /// not asked again (`SPEC-0221` v7 behaviour 29, `SPEC-0053`).
    pub fn connect_session(window: &RunningWindow, name: &str) -> Result<Self, String> {
        Self::connect_path_within(window, "/mcp".into(), name, REQUEST_TIMEOUT, false)
    }

    /// The limit of each later request.
    pub fn set_timeout(&mut self, limit: Duration) {
        self.timeout = limit;
    }

    /// The moment every later request ends at the latest, also the `notifications/cancelled` of a
    /// call that timed out; a request with no time left is not sent (`SPEC-0261` v10 behaviour 11:
    /// `ferris-idea quit` ends within 10 s).
    pub fn set_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.deadline = deadline;
    }

    fn connect_path(window: &RunningWindow, path: String, name: &str) -> Result<Self, String> {
        Self::connect_path_within(window, path, name, REQUEST_TIMEOUT, true)
    }

    fn connect_path_within(
        window: &RunningWindow,
        path: String,
        name: &str,
        limit: Duration,
        discover: bool,
    ) -> Result<Self, String> {
        let mut client = Self {
            port: window.port,
            token: window.token.clone(),
            path,
            session: None,
            meta: None,
            next_id: 0,
            timeout: limit,
            // One limit for the handshake: `initialize` and `notifications/initialized` together.
            deadline: Some(std::time::Instant::now() + limit),
        };
        let info = json!({"name": name, "version": env!("CARGO_PKG_VERSION")});
        // `server/discover` first: a window that offers `2026-07-28` is spoken to without a
        // session; one that refuses discovery or lists only earlier revisions gets the session of
        // before (`SPEC-0221` v7 behaviours 25 and 26). A refused token or an unreachable window
        // stays an error.
        let meta = json!({"io.modelcontextprotocol/protocolVersion": STATELESS,
            "io.modelcontextprotocol/clientCapabilities": {},
            "io.modelcontextprotocol/clientInfo": info});
        let discovered = if discover {
            client.meta = Some(meta.clone());
            let d = client.request("server/discover", json!({}));
            client.meta = None;
            Some(d)
        } else {
            None
        };
        match discovered {
            Some(Ok(d)) if offers(&d) => {
                client.meta = Some(meta);
                client.deadline = None;
                return Ok(client);
            }
            Some(Err(e)) if !refused_request(&e) => return Err(e),
            _ => {}
        }
        let reply = client.request(
            "initialize",
            json!({"protocolVersion": SESSION, "capabilities": {}, "clientInfo": info}),
        )?;
        if let Some(e) = reply.get("error") {
            return Err(format!("initialize: {}", e["message"]));
        }
        client.post(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        client.deadline = None;
        Ok(client)
    }

    /// The revision spoken with the window: `2026-07-28` without a session, or `2025-06-18`.
    pub fn protocol_version(&self) -> &'static str {
        if self.meta.is_some() {
            STATELESS
        } else {
            SESSION
        }
    }

    /// Calls `tool`: `Ok` with the tool's JSON result (text that is not JSON as a string), `Err` with
    /// the error text of a refused or failed call.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        self.call_with_images(tool, arguments).map(|(v, _)| v)
    }

    /// Like [`Client::call`], with the image content of the result as `(mime type, base64
    /// data)` (`ui_screenshot`, `SPEC-0319` v7 behaviour 53).
    pub fn call_with_images(
        &mut self,
        tool: &str,
        arguments: Value,
    ) -> Result<(Value, Vec<(String, String)>), String> {
        self.call_within_images(tool, arguments, self.timeout)
            .map_err(|e| match e {
                CallError::TimedOut => format!(
                    "no answer within {} s; the call was withdrawn",
                    self.timeout.as_secs()
                ),
                CallError::Failed(m) => m,
            })
    }

    /// [`Client::call`] with its own limit: without an answer by then the connection closes and
    /// the call is cancelled (`notifications/cancelled`), so a question it waits for is withdrawn
    /// and it never takes effect later (`SPEC-0261` v10 behaviour 11, `SPEC-0053` v12 behaviour 8).
    pub fn call_within(
        &mut self,
        tool: &str,
        arguments: Value,
        limit: Duration,
    ) -> Result<Value, CallError> {
        self.call_within_images(tool, arguments, limit)
            .map(|(v, _)| v)
    }

    /// Calls the capability `id`, carried by `tool` with `arguments` (its bound ones set): the
    /// request names it in `_meta`, so that the call's line in the agent log records it
    /// (`SPEC-0361` v5 behaviour 36).
    pub fn call_capability(
        &mut self,
        id: &str,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, String> {
        let meta = json!({ (crate::capabilities::META_KEY): id });
        self.call_meta(tool, arguments, Some(meta), self.timeout)
            .map(|(v, _)| v)
            .map_err(|e| match e {
                CallError::TimedOut => format!(
                    "no answer within {} s; the call was withdrawn",
                    self.timeout.as_secs()
                ),
                CallError::Failed(m) => m,
            })
    }

    fn call_within_images(
        &mut self,
        tool: &str,
        arguments: Value,
        limit: Duration,
    ) -> Result<(Value, Vec<(String, String)>), CallError> {
        self.call_meta(tool, arguments, None, limit)
    }

    fn call_meta(
        &mut self,
        tool: &str,
        arguments: Value,
        meta: Option<Value>,
        limit: Duration,
    ) -> Result<(Value, Vec<(String, String)>), CallError> {
        self.next_id += 1;
        let id = self.next_id;
        let mut message = json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments},
        });
        if let Some(meta) = meta {
            message["params"]["_meta"] = meta;
        }
        let body = match self.post_within(&message, limit) {
            Ok((_, body)) => body,
            Err(PostError::TimedOut) => {
                let note = json!({
                    "jsonrpc": "2.0", "method": "notifications/cancelled",
                    "params": {"requestId": id, "reason": "no answer in time"},
                });
                let _ = self.post_within(&note, Duration::from_secs(1));
                return Err(CallError::TimedOut);
            }
            Err(PostError::Failed(m)) => return Err(CallError::Failed(m)),
        };
        let reply: Value = serde_json::from_str(&body)
            .map_err(|e| CallError::Failed(format!("tools/call: {e}: {body:?}")))?;
        Self::reply_of(reply).map_err(CallError::Failed)
    }

    /// The tool's result and its images in a `tools/call` reply.
    fn reply_of(reply: Value) -> Result<(Value, Vec<(String, String)>), String> {
        if let Some(error) = reply.get("error") {
            return Err(error["message"].as_str().unwrap_or_default().to_owned());
        }
        let result = &reply["result"];
        let text = result["content"]
            .as_array()
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|p| p["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        if result["isError"] == json!(true) {
            return Err(text);
        }
        let images = result["content"]
            .as_array()
            .map(|parts| {
                parts
                    .iter()
                    .filter(|p| p["type"] == json!("image"))
                    .filter_map(|p| {
                        Some((
                            p["mimeType"].as_str()?.to_owned(),
                            p["data"].as_str()?.to_owned(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok((
            serde_json::from_str(&text).unwrap_or(Value::String(text)),
            images,
        ))
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let (session, body) = self.post(&json!({
            "jsonrpc": "2.0", "id": id, "method": method, "params": params,
        }))?;
        if method == "initialize" {
            self.session = session;
        }
        serde_json::from_str(&body).map_err(|e| format!("{method}: {e}: {body:?}"))
    }

    /// One POST; returns the session header and the JSON-RPC message of the body.
    fn post(&self, message: &Value) -> Result<(Option<String>, String), String> {
        self.post_within(message, self.timeout)
            .map_err(|e| match e {
                PostError::TimedOut => format!(
                    "the window at 127.0.0.1:{} did not answer within {} s",
                    self.port,
                    self.timeout.as_secs()
                ),
                PostError::Failed(m) => m,
            })
    }

    /// [`Client::post`] that gives up after `limit`; closing the connection then ends the waiting
    /// call on the server.
    fn post_within(
        &self,
        message: &Value,
        limit: Duration,
    ) -> Result<(Option<String>, String), PostError> {
        let mut message = message.clone();
        let method = message["method"].as_str().unwrap_or_default().to_owned();
        let mut extra = String::new();
        if let Some(meta) = &self.meta {
            // Without a session: the client in `_meta`, method and tool in headers too.
            if message.get("id").is_some()
                && let Some(params) = message["params"].as_object_mut()
            {
                // Keys the call set itself (the capability it names) stay beside the client's.
                let mut merged = meta.as_object().cloned().unwrap_or_default();
                if let Some(own) = params.get("_meta").and_then(Value::as_object) {
                    merged.extend(own.clone());
                }
                params.insert("_meta".into(), Value::Object(merged));
            }
            extra.push_str(&format!("Mcp-Method: {method}\r\n"));
            if method == "tools/call"
                && let Some(name) = message["params"]["name"].as_str()
            {
                extra.push_str(&format!("Mcp-Name: {name}\r\n"));
            }
        }
        let body = message.to_string();
        let mut head = format!(
            "POST {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {}\r\nMCP-Protocol-Version: {}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n",
            self.path,
            self.port,
            self.token,
            self.protocol_version(),
            body.len()
        );
        if let Some(s) = &self.session {
            head.push_str(&format!("Mcp-Session-Id: {s}\r\n"));
        }
        head.push_str("\r\n");
        let port = self.port;
        let failed = move |e: std::io::Error| {
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) {
                PostError::TimedOut
            } else {
                PostError::Failed(format!("the window at 127.0.0.1:{port}: {e}"))
            }
        };
        let start = std::time::Instant::now();
        let limit = match self.deadline {
            Some(deadline) => limit.min(deadline.saturating_duration_since(start)),
            None => limit,
        };
        if limit.is_zero() {
            return Err(PostError::TimedOut);
        }
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], self.port));
        let mut stream = std::net::TcpStream::connect_timeout(&address, limit).map_err(failed)?;
        stream.set_write_timeout(Some(limit)).map_err(failed)?;
        stream.write_all(head.as_bytes()).map_err(failed)?;
        stream.write_all(body.as_bytes()).map_err(failed)?;
        // One limit for the whole answer, also when it arrives in pieces.
        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(PostError::TimedOut);
            }
            stream.set_read_timeout(Some(left)).map_err(failed)?;
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => raw.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(failed(e)),
            }
        }
        parse_response(&String::from_utf8_lossy(&raw)).map_err(PostError::Failed)
    }
}

/// Whether a `server/discover` response lists the revision without a session.
fn offers(discovered: &Value) -> bool {
    discovered["result"]["supportedVersions"]
        .as_array()
        .is_some_and(|v| v.iter().any(|s| s == STATELESS))
}

/// Whether a failed POST is the server refusing the request itself (an HTTP 4xx other than a
/// refused token or origin), which an older window answers to `server/discover`.
fn refused_request(error: &str) -> bool {
    error.starts_with("HTTP 4") && !error.starts_with("HTTP 401") && !error.starts_with("HTTP 403")
}

/// Why one POST failed.
enum PostError {
    TimedOut,
    Failed(String),
}

/// Status, session header and JSON-RPC message of a raw HTTP response (JSON body or event stream,
/// plain or chunked).
fn parse_response(text: &str) -> Result<(Option<String>, String), String> {
    let (head, rest) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "no HTTP answer".to_owned())?;
    let mut lines = head.lines();
    let status: u16 = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "no HTTP status".to_owned())?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let header = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    };
    let body = if header("transfer-encoding").is_some_and(|v| v.contains("chunked")) {
        dechunk(rest)
    } else {
        rest.to_owned()
    };
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}: {}", body.trim()));
    }
    let body = if header("content-type").is_some_and(|v| v.starts_with("text/event-stream")) {
        body.lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .map(str::trim)
            .find(|d| d.starts_with('{'))
            .unwrap_or_default()
            .to_owned()
    } else {
        body
    };
    Ok((header("mcp-session-id").map(str::to_owned), body))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0261 v10 behaviour 11: a deadline ends every request whatever its own limit, also the
    /// `notifications/cancelled` of a call that timed out, and a request with no time left is not
    /// sent at all.
    #[test]
    fn a_deadline_ends_every_request() {
        // A window that takes connections and never answers.
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = Client {
            port,
            token: "t".into(),
            path: "/mcp".into(),
            session: None,
            meta: None,
            next_id: 0,
            timeout: Duration::from_secs(30),
            deadline: Some(std::time::Instant::now() + Duration::from_millis(300)),
        };
        let started = std::time::Instant::now();
        let call = client.call_within("quit_ide", json!({}), Duration::from_secs(30));
        assert_eq!(call, Err(CallError::TimedOut));
        // The call and its `notifications/cancelled` both ended by the deadline, far before the
        // call's own 30 s.
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        client.set_deadline(Some(std::time::Instant::now()));
        drop(listener);
        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        // Not sent: with the listener gone a sent request would fail, not time out.
        assert!(matches!(
            client.post_within(&note, Duration::from_secs(30)),
            Err(PostError::TimedOut)
        ));
    }

    /// What a stand-in window got: the head and the JSON-RPC message of each POST.
    type Seen = std::sync::Arc<std::sync::Mutex<Vec<(String, Value)>>>;

    /// A stand-in window: answers each POST with `answer(method)` and records head and body.
    fn stand_in(answer: fn(&str) -> (u16, Option<&'static str>, String)) -> (RunningWindow, Seen) {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let (head, body) = loop {
                    let n = stream.read(&mut buf).unwrap();
                    raw.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&raw).into_owned();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .lines()
                            .find_map(|l| l.strip_prefix("Content-Length: "))
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(0);
                        if body.len() >= length {
                            break (head.to_owned(), body.to_owned());
                        }
                    }
                };
                let message: Value = serde_json::from_str(&body).unwrap();
                let (status, session, reply) = answer(message["method"].as_str().unwrap());
                log.lock().unwrap().push((head, message));
                let session = session.map_or(String::new(), |s| format!("mcp-session-id: {s}\r\n"));
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n{session}\r\n{reply}"
                );
            }
        });
        let window = RunningWindow {
            pid: std::process::id(),
            port,
            token: "t".into(),
            projects: vec![],
        };
        (window, seen)
    }

    /// SPEC-0221 v7 AK-22: a window that offers `2026-07-28` is spoken to without a session, with
    /// the revision, method and tool in headers and the client in `_meta`; one that refuses
    /// `server/discover` keeps a session of `2025-06-18`.
    #[test]
    fn the_window_client_speaks_2026_07_28_and_falls_back_to_a_session() {
        let (window, seen) = stand_in(|method| {
            match method {
            "server/discover" => (200, None, r#"{"jsonrpc":"2.0","id":1,"result":{"supportedVersions":["2026-07-28","2025-06-18"]}}"#.into()),
            _ => (200, None, r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"ok"}]}}"#.into()),
        }
        });
        let mut client = Client::connect(&window, "agent-test").unwrap();
        assert_eq!(client.protocol_version(), "2026-07-28");
        assert_eq!(
            client.call("read_file", json!({"path": "a"})).unwrap(),
            "ok"
        );
        let seen = seen.lock().unwrap().clone();
        let methods: Vec<&str> = seen
            .iter()
            .map(|(_, m)| m["method"].as_str().unwrap())
            .collect();
        assert_eq!(methods, ["server/discover", "tools/call"]);
        for (head, message) in &seen {
            assert!(head.contains("MCP-Protocol-Version: 2026-07-28"), "{head}");
            assert!(!head.contains("Mcp-Session-Id"), "{head}");
            let meta = &message["params"]["_meta"];
            assert_eq!(
                meta["io.modelcontextprotocol/clientInfo"]["name"],
                "agent-test"
            );
        }
        assert!(
            seen[1]
                .0
                .contains("Mcp-Method: tools/call\r\nMcp-Name: read_file"),
            "{}",
            seen[1].0
        );

        let (window, seen) = stand_in(|method| match method {
            "server/discover" => (400, None, "Bad Request: session required".into()),
            "initialize" => (
                200,
                Some("s1"),
                r#"{"jsonrpc":"2.0","id":2,"result":{}}"#.into(),
            ),
            "notifications/initialized" => (202, None, String::new()),
            _ => (
                200,
                None,
                r#"{"jsonrpc":"2.0","id":3,"result":{"content":[{"type":"text","text":"ok"}]}}"#
                    .into(),
            ),
        });
        let mut client = Client::connect(&window, "agent-test").unwrap();
        assert_eq!(client.protocol_version(), "2025-06-18");
        assert_eq!(
            client.call("read_file", json!({"path": "a"})).unwrap(),
            "ok"
        );
        let seen = seen.lock().unwrap().clone();
        let methods: Vec<&str> = seen
            .iter()
            .map(|(_, m)| m["method"].as_str().unwrap())
            .collect();
        assert_eq!(
            methods,
            [
                "server/discover",
                "initialize",
                "notifications/initialized",
                "tools/call"
            ]
        );
        assert_eq!(seen[1].1["params"]["protocolVersion"], "2025-06-18");
        assert!(seen[3].0.contains("Mcp-Session-Id: s1"), "{}", seen[3].0);
        assert!(seen[3].1["params"].get("_meta").is_none());

        // A refused token is no reason to fall back.
        let (window, seen) = stand_in(|_| (401, None, "missing or wrong bearer token".into()));
        assert!(
            Client::connect(&window, "agent-test")
                .err()
                .is_some_and(|e| e.contains("HTTP 401"))
        );
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn responses_json_chunked_and_streamed() {
        let plain = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nmcp-session-id: s1\r\n\r\n{\"id\":1}";
        assert_eq!(
            parse_response(plain).unwrap(),
            (Some("s1".into()), "{\"id\":1}".into())
        );
        let chunked = "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\ncontent-type: application/json\r\n\r\n4\r\n{\"a\"\r\n4\r\n:1}\n\r\n0\r\n\r\n";
        assert_eq!(parse_response(chunked).unwrap().1, "{\"a\":1}\n");
        let stream =
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\nid: 0\ndata: {\"id\":2}\n\n";
        assert_eq!(parse_response(stream).unwrap().1, "{\"id\":2}");
        let refused = "HTTP/1.1 401 Unauthorized\r\n\r\nmissing or wrong bearer token";
        assert_eq!(
            parse_response(refused).unwrap_err(),
            "HTTP 401: missing or wrong bearer token"
        );
    }

    #[test]
    fn running_windows_skip_dead_processes() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-client-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mcp-http")).unwrap();
        let me = std::process::id();
        std::fs::write(
            dir.join(format!("mcp-http/{me}.json")),
            format!("{{\"pid\": {me}, \"port\": 4000, \"token\": \"t\", \"projects\": [{{\"root\": \"/p\"}}]}}"),
        )
        .unwrap();
        // A process id that does not run.
        std::fs::write(
            dir.join("mcp-http/999999.json"),
            "{\"pid\": 999999, \"port\": 4001, \"token\": \"u\"}",
        )
        .unwrap();
        let found = running_windows(&dir);
        assert_eq!(
            found,
            vec![RunningWindow {
                pid: me,
                port: 4000,
                token: "t".into(),
                projects: vec!["/p".into()]
            }]
        );
        assert!(running_windows(&dir.join("none")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
