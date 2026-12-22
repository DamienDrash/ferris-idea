//! The forwarding proxy in front of previews (`SPEC-0387` behaviours 12–21): it checks `Host`
//! against the published previews, authenticates every request, overwrites `X-Forwarded-*` and
//! `Forwarded`, forwards one request per connection with its body framed exactly, passes WebSocket
//! upgrades, and closes a preview's connections when it is removed. It speaks plain HTTP on its
//! listener; TLS is the server's listener in front of it.

use std::collections::HashMap;
use std::io::{self, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::auth::{COOKIE, PreviewKeys};
use crate::http1::{
    Framing, HEAD_TIMEOUT, Head, MAX_HEAD, copy_body, parse_head, read_head, request_framing,
};
use crate::preview::{Audience, Preview, PreviewDomain, Visibility};

/// The path a ticket is posted to (behaviour 12).
pub const AUTH_PATH: &str = "/.ferris/preview-auth";
/// Most connections at once (behaviour 21).
pub const MAX_CONNECTIONS: usize = 256;
/// Time to connect to the application.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Time for the application's response head (a dev server's first build can take a while).
pub const RESPONSE_TIMEOUT: Duration = Duration::from_secs(120);
/// Longest pause while a request body is read.
pub const BODY_IDLE: Duration = Duration::from_secs(60);
/// Longest ticket form.
const MAX_AUTH_BODY: u64 = 4096;

/// A published port: where it is and who may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The workspace's address and port.
    pub target: SocketAddr,
    /// Who may see it.
    pub visibility: Visibility,
    /// Its owner and room.
    pub audience: Audience,
}

struct Shared {
    domain: PreviewDomain,
    keys: Arc<PreviewKeys>,
    routes: Mutex<HashMap<Preview, Route>>,
    open: Mutex<HashMap<u64, (Preview, TcpStream)>>,
    next: AtomicU64,
    connections: AtomicUsize,
    stop: AtomicBool,
}

/// A running proxy; it stops accepting when dropped.
pub struct PreviewProxy {
    addr: SocketAddr,
    shared: Arc<Shared>,
    accept: Option<JoinHandle<()>>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl PreviewProxy {
    /// Starts the proxy on `addr` for the previews under `domain`.
    pub fn start(
        addr: SocketAddr,
        domain: PreviewDomain,
        keys: Arc<PreviewKeys>,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        let addr = listener.local_addr()?;
        let shared = Arc::new(Shared {
            domain,
            keys,
            routes: Mutex::new(HashMap::new()),
            open: Mutex::new(HashMap::new()),
            next: AtomicU64::new(0),
            connections: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
        });
        let s = shared.clone();
        let accept = std::thread::Builder::new()
            .name("preview-proxy".into())
            .spawn(move || {
                for conn in listener.incoming() {
                    if s.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(mut conn) = conn else { continue };
                    if s.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                        s.connections.fetch_sub(1, Ordering::SeqCst);
                        let _ = answer(&mut conn, 503, "Too many connections.", &[]);
                        continue;
                    }
                    let s = s.clone();
                    let _ = std::thread::Builder::new()
                        .name("preview-proxy-conn".into())
                        .spawn(move || {
                            serve(conn, &s);
                            s.connections.fetch_sub(1, Ordering::SeqCst);
                        });
                }
            })?;
        Ok(Self {
            addr,
            shared,
            accept: Some(accept),
        })
    }

    /// The address it listens on.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Publishes a port or changes its route; applies to the next request (behaviour 11).
    pub fn publish(&self, preview: Preview, route: Route) {
        lock(&self.shared.routes).insert(preview, route);
    }

    /// Removes a port and closes its open connections (behaviour 15).
    pub fn remove(&self, preview: &Preview) {
        lock(&self.shared.routes).remove(preview);
        for (p, s) in lock(&self.shared.open).values() {
            if p == preview {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

impl Drop for PreviewProxy {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
        if let Some(t) = self.accept.take() {
            let _ = t.join();
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A short answer that closes the connection; the page names no address.
fn answer(c: &mut TcpStream, status: u16, text: &str, extra: &[(&str, String)]) -> io::Result<()> {
    let reason = match status {
        303 => "See Other",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        421 => "Misdirected Request",
        502 => "Bad Gateway",
        _ => "Service Unavailable",
    };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        text.len()
    );
    for (n, v) in extra {
        head.push_str(&format!("{n}: {v}\r\n"));
    }
    c.write_all(format!("{head}\r\n{text}").as_bytes())
}

/// [`answer`], ignoring a client that is gone, then a lingering close: what the client still
/// sends is read and dropped for a moment, so closing with unread bytes does not reset the
/// connection before the client has read the answer.
fn refuse(c: &mut TcpStream, status: u16, text: &str) {
    if answer(c, status, text, &[]).is_ok() && c.shutdown(Shutdown::Write).is_ok() {
        let _ = c.set_read_timeout(Some(Duration::from_millis(500)));
        let _ = io::copy(&mut io::Read::take(&mut *c, 64 * 1024), &mut io::sink());
    }
}

/// Hop-by-hop fields (behaviour 19).
fn hop_by_hop(name: &str, listed: &[String]) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(
        n.as_str(),
        "connection" | "keep-alive" | "te" | "trailer" | "upgrade"
    ) || n.starts_with("proxy-")
        || listed.contains(&n)
}

/// Fields of a request the proxy drops: hop-by-hop ones and those a client must never choose
/// (behaviour 17).
fn dropped(name: &str, listed: &[String]) -> bool {
    let n = name.to_ascii_lowercase();
    hop_by_hop(&n, listed)
        || matches!(n.as_str(), "forwarded" | "x-real-ip")
        || n.starts_with("x-forwarded-")
        // The proxy reads the whole body before the answer; it never asks for `100 Continue`.
        || n == "expect"
}

fn connection_tokens(head: &Head) -> Vec<String> {
    head.all("connection")
        .flat_map(|v| v.split(','))
        .map(|t| t.trim().to_ascii_lowercase())
        .collect()
}

/// The `Cookie` value without the proxy's own cookie.
fn strip_cookie(value: &str) -> String {
    value
        .split(';')
        .map(str::trim)
        .filter(|c| !c.is_empty() && !c.starts_with(&format!("{COOKIE}=")))
        .collect::<Vec<_>>()
        .join("; ")
}

fn token_of(head: &Head) -> Option<String> {
    head.all("cookie").flat_map(|v| v.split(';')).find_map(|c| {
        c.trim()
            .strip_prefix(&format!("{COOKIE}="))
            .map(str::to_string)
    })
}

fn serve(mut client: TcpStream, s: &Shared) {
    let Ok(peer) = client.peer_addr() else { return };
    let (raw, rest) = match read_head(&mut client, Vec::new(), MAX_HEAD, HEAD_TIMEOUT) {
        Ok(h) => h,
        Err(_) => return refuse(&mut client, 400, "Bad request."),
    };
    let head = match parse_head(&raw) {
        Ok(h) => h,
        Err(why) => return refuse(&mut client, 400, why),
    };
    let mut start = head.start.split(' ');
    let (method, target, version) = (start.next(), start.next(), start.next());
    let (Some(method), Some(target), Some("HTTP/1.1" | "HTTP/1.0"), None) =
        (method, target, version, start.next())
    else {
        return refuse(&mut client, 400, "Bad request line.");
    };
    if !target.starts_with('/') || method == "CONNECT" {
        return refuse(&mut client, 400, "Only origin-form request targets.");
    }
    let hosts: Vec<&str> = head.all("host").collect();
    let [host] = hosts.as_slice() else {
        return refuse(&mut client, 400, "Exactly one Host is needed.");
    };
    let Some(preview) = s.domain.parse(host) else {
        return refuse(&mut client, 421, "No preview here.");
    };
    let Some(route) = lock(&s.routes).get(&preview).cloned() else {
        return refuse(&mut client, 421, "No preview here.");
    };
    let host = s.domain.host(&preview);
    let framing = match request_framing(&head) {
        Ok(f) => f,
        Err(why) => return refuse(&mut client, 400, why),
    };
    let websocket = head.all("upgrade").next().is_some();
    if websocket
        && !(head.has_token("upgrade", "websocket")
            && head.all("upgrade").count() == 1
            && head.has_token("connection", "upgrade"))
    {
        return refuse(&mut client, 400, "Only WebSocket upgrades.");
    }
    if method == "POST" && target == AUTH_PATH {
        return auth(&mut client, s, &host, framing, &rest);
    }
    if route.visibility != Visibility::Public {
        let person = token_of(&head).and_then(|t| s.keys.check(&t, &host, now()).ok());
        let Some(person) = person else {
            return refuse(&mut client, 401, "Open this preview from Ferris IDEA.");
        };
        if !route.visibility.admits(&route.audience, Some(&person)) {
            return refuse(&mut client, 403, "This preview is not shared with you.");
        }
    }
    forward(
        client, s, &head, peer, &host, &preview, &route, framing, websocket, &rest,
    );
}

/// `POST /.ferris/preview-auth` with `ticket=…` (behaviours 12–13).
fn auth(client: &mut TcpStream, s: &Shared, host: &str, framing: Framing, rest: &[u8]) {
    let Framing::Length(n) = framing else {
        return refuse(client, 400, "A ticket form needs Content-Length.");
    };
    if n > MAX_AUTH_BODY {
        return refuse(client, 400, "The ticket form is too long.");
    }
    let mut body = Vec::new();
    let Ok(mut reader) = client.try_clone() else {
        return;
    };
    if copy_body(framing, rest, &mut reader, &mut body).is_err() {
        return refuse(client, 400, "Short ticket form.");
    }
    let ticket = String::from_utf8_lossy(&body)
        .split('&')
        .find_map(|kv| kv.strip_prefix("ticket=").map(str::to_string));
    match ticket.map(|t| s.keys.redeem(&t, host, now())) {
        Some(Ok((_, token))) => {
            let cookie = PreviewKeys::set_cookie(&token);
            let _ = answer(
                client,
                303,
                "",
                &[("Location", "/".into()), ("Set-Cookie", cookie)],
            );
        }
        _ => refuse(client, 401, "Open this preview from Ferris IDEA."),
    }
}

#[allow(clippy::too_many_arguments)]
fn forward(
    mut client: TcpStream,
    s: &Shared,
    head: &Head,
    peer: SocketAddr,
    host: &str,
    preview: &Preview,
    route: &Route,
    framing: Framing,
    websocket: bool,
    rest: &[u8],
) {
    let listed = connection_tokens(head);
    let mut out = Head {
        start: head.start.clone(),
        fields: Vec::new(),
    };
    for (n, v) in &head.fields {
        if dropped(n, &listed) {
            continue;
        }
        if n.eq_ignore_ascii_case("cookie") {
            let kept = strip_cookie(v);
            if !kept.is_empty() {
                out.fields.push((n.clone(), kept));
            }
            continue;
        }
        out.fields.push((n.clone(), v.clone()));
    }
    let for_ = match peer.ip() {
        std::net::IpAddr::V4(ip) => ip.to_string(),
        std::net::IpAddr::V6(ip) => format!("\"[{ip}]\""),
    };
    for (n, v) in [
        ("X-Forwarded-For", peer.ip().to_string()),
        ("X-Forwarded-Host", host.to_string()),
        ("X-Forwarded-Proto", "https".into()),
        ("X-Forwarded-Port", "443".into()),
        ("Forwarded", format!("for={for_};host={host};proto=https")),
    ] {
        out.fields.push((n.into(), v));
    }
    if websocket {
        out.fields.push(("Connection".into(), "Upgrade".into()));
        out.fields.push(("Upgrade".into(), "websocket".into()));
    } else {
        out.fields.push(("Connection".into(), "close".into()));
    }
    let Ok(mut upstream) = TcpStream::connect_timeout(&route.target, CONNECT_TIMEOUT) else {
        let text = format!("The application on port {} does not answer.", preview.port);
        return refuse(&mut client, 502, &text);
    };
    if framing != Framing::None && head.has_token("expect", "100-continue") {
        let _ = client.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let id = s.next.fetch_add(1, Ordering::SeqCst);
    if let Ok(c) = client.try_clone() {
        lock(&s.open).insert(id, (preview.clone(), c));
    }
    if let Err(Unanswered) = relay(&mut client, &mut upstream, &out, framing, rest, websocket) {
        let text = format!(
            "The application on port {} gave no valid answer.",
            preview.port
        );
        refuse(&mut client, 502, &text);
    }
    let _ = upstream.shutdown(Shutdown::Both);
    let _ = client.shutdown(Shutdown::Both);
    lock(&s.open).remove(&id);
}

/// The client got no response head yet.
struct Unanswered;

/// Sends the request and its body, then the response back; `Err` only while the client has had
/// no response head, so it can still be told.
fn relay(
    client: &mut TcpStream,
    upstream: &mut TcpStream,
    out: &Head,
    framing: Framing,
    rest: &[u8],
    websocket: bool,
) -> Result<(), Unanswered> {
    let sent = (|| -> io::Result<()> {
        upstream.write_all(&out.to_bytes())?;
        client.set_read_timeout(Some(BODY_IDLE))?;
        let mut reader = client.try_clone()?;
        copy_body(framing, rest, &mut reader, upstream)
    })();
    sent.map_err(|_| Unanswered)?;
    let mut pre = Vec::new();
    // Interim answers other than `101` (`103 Early Hints`) are left out.
    let (response, after) = loop {
        let (raw, after) =
            read_head(upstream, pre, MAX_HEAD, RESPONSE_TIMEOUT).map_err(|_| Unanswered)?;
        let response = parse_head(&raw).map_err(|_| Unanswered)?;
        let status = response.start.split(' ').nth(1).unwrap_or_default();
        if !response.start.starts_with("HTTP/1.") || status.len() != 3 {
            return Err(Unanswered);
        }
        if status.starts_with('1') && status != "101" {
            pre = after;
            continue;
        }
        break (response, after);
    };
    let _ = respond(client, upstream, &response, &after, websocket);
    Ok(())
}

/// Writes the response head without hop-by-hop fields and the proxy's cookie, then copies.
fn respond(
    client: &mut TcpStream,
    upstream: &mut TcpStream,
    response: &Head,
    after: &[u8],
    websocket: bool,
) -> io::Result<()> {
    let switching = websocket && response.start.split(' ').nth(1) == Some("101");
    let listed = connection_tokens(response);
    let mut back = Head {
        start: response.start.clone(),
        fields: Vec::new(),
    };
    for (n, v) in &response.fields {
        let own_cookie = n.eq_ignore_ascii_case("set-cookie")
            && v.trim_start().starts_with(&format!("{COOKIE}="));
        if own_cookie || hop_by_hop(n, &listed) {
            continue;
        }
        back.fields.push((n.clone(), v.clone()));
    }
    if switching {
        back.fields.push(("Connection".into(), "Upgrade".into()));
        back.fields.push(("Upgrade".into(), "websocket".into()));
    } else {
        back.fields.push(("Connection".into(), "close".into()));
    }
    client.set_read_timeout(None)?;
    upstream.set_read_timeout(None)?;
    client.write_all(&back.to_bytes())?;
    client.write_all(after)?;
    if switching {
        let (mut c2, mut u2) = (client.try_clone()?, upstream.try_clone()?);
        let up = std::thread::spawn(move || {
            let _ = io::copy(&mut c2, &mut u2);
            let _ = u2.shutdown(Shutdown::Write);
        });
        let _ = io::copy(upstream, client);
        let _ = client.shutdown(Shutdown::Write);
        let _ = up.join();
    } else {
        io::copy(upstream, client)?;
    }
    Ok(())
}
