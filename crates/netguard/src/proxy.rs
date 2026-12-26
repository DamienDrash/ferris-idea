//! The forwarding proxy in front of previews (`SPEC-0387` behaviours 12–21): it checks `Host`
//! against the published previews, authenticates every request, overwrites `X-Forwarded-*` and
//! `Forwarded`, forwards one request per connection with its body framed exactly, passes WebSocket
//! upgrades, and closes a preview's connections when it is removed. It listens nowhere: the server
//! hands over each connection its own TLS listener took ([`PreviewProxy::take`]), and a port is
//! reached by whatever its [`Route`] says ([`Dial`]).

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::auth::{COOKIE, PreviewKeys};
use crate::http1::{
    Framing, HEAD_TIMEOUT, Head, MAX_HEAD, Timed, copy_body, parse_head, read_head, request_framing,
};
use crate::preview::{Audience, Preview, PreviewDomain, Visibility, WorkspaceId};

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

/// A visitor's connection as the server took it, TLS removed.
pub trait Client: Read + Write + Send + Sync + Sized + 'static {
    /// Another handle of the same connection.
    fn other(&self) -> io::Result<Self>;
    /// Limits how long a read waits.
    fn limit(&self, left: Option<Duration>) -> io::Result<()>;
    /// Ends one or both directions.
    fn end(&self, how: Shutdown);
}

macro_rules! client {
    ($stream:ty) => {
        impl Client for $stream {
            fn other(&self) -> io::Result<Self> {
                self.try_clone()
            }
            fn limit(&self, left: Option<Duration>) -> io::Result<()> {
                self.set_read_timeout(left)
            }
            fn end(&self, how: Shutdown) {
                let _ = self.shutdown(how);
            }
        }
    };
}
client!(TcpStream);
#[cfg(unix)]
client!(std::os::unix::net::UnixStream);

struct Visitor<'a, C>(&'a mut C);

impl<C: Client> Read for Visitor<'_, C> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl<C: Client> Timed for Visitor<'_, C> {
    fn limit(&mut self, left: Option<Duration>) -> io::Result<()> {
        self.0.limit(left)
    }
}

/// Ends a connection from any thread.
pub type Ender = Arc<dyn Fn() + Send + Sync>;

/// A connection to the application.
pub struct Wire {
    /// What the application sends.
    pub reader: Box<dyn Read + Send>,
    /// What goes to it; dropping it says that nothing more comes.
    pub writer: Box<dyn Write + Send>,
    /// Ends it, also while a read or write waits.
    pub end: Ender,
}

/// Why there is no connection to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoWire {
    /// As many are open as the workspace may have.
    Busy,
    /// It does not answer.
    Silent,
    /// The person may not see it any more.
    Refused,
}

/// Connects to the one port of the one workspace it was made for; it limits its own time
/// ([`CONNECT_TIMEOUT`]).
pub type Dial = Arc<dyn Fn() -> Result<Wire, NoWire> + Send + Sync>;

/// A published port: how it is reached and who may see it.
#[derive(Clone)]
pub struct Route {
    /// Connects to it.
    pub dial: Dial,
    /// Who may see it.
    pub visibility: Visibility,
    /// Its owner and room.
    pub audience: Audience,
}

struct Shared {
    domain: PreviewDomain,
    keys: Arc<PreviewKeys>,
    routes: Mutex<HashMap<Preview, Route>>,
    open: Mutex<HashMap<u64, (Preview, Ender)>>,
    next: AtomicU64,
    connections: AtomicUsize,
}

/// The proxy; every connection it forwards ends when it is dropped.
pub struct PreviewProxy {
    shared: Arc<Shared>,
}

/// A connection's place among the [`MAX_CONNECTIONS`].
struct Place(Arc<Shared>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Ordering::SeqCst);
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl PreviewProxy {
    /// A proxy for the previews under `domain`, none published yet.
    pub fn new(domain: PreviewDomain, keys: Arc<PreviewKeys>) -> Self {
        Self {
            shared: Arc::new(Shared {
                domain,
                keys,
                routes: Mutex::default(),
                open: Mutex::default(),
                next: AtomicU64::new(0),
                connections: AtomicUsize::new(0),
            }),
        }
    }

    /// Serves the one request of `client`, whose other end is at `peer`, in a thread of its own.
    pub fn take(&self, mut client: impl Client, peer: SocketAddr) {
        let place = Place(Arc::clone(&self.shared));
        if self.shared.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            let _ = answer(&mut client, 503, "Too many connections.", &[]);
            return;
        }
        let _ = std::thread::Builder::new()
            .name("preview-proxy-conn".into())
            .spawn(move || serve(client, peer, &place.0));
    }

    /// Publishes a port or changes its route: that applies to the next request, and what is open
    /// under the old route is closed (behaviours 11, 15).
    pub fn publish(&self, preview: Preview, route: Route) {
        if lock(&self.shared.routes)
            .insert(preview.clone(), route)
            .is_some()
        {
            self.close(&preview);
        }
    }

    /// Removes a port and closes its open connections (behaviour 15).
    pub fn remove(&self, preview: &Preview) {
        lock(&self.shared.routes).remove(preview);
        self.close(preview);
    }

    /// The published ports of `workspace`.
    pub fn published(&self, workspace: &WorkspaceId) -> Vec<Preview> {
        let routes = lock(&self.shared.routes);
        let mut all: Vec<_> = routes
            .keys()
            .filter(|p| p.workspace == *workspace)
            .collect();
        all.sort_unstable();
        all.into_iter().cloned().collect()
    }

    fn close(&self, preview: &Preview) {
        let open: Vec<Ender> = lock(&self.shared.open)
            .values()
            .filter(|(p, _)| p == preview)
            .map(|(_, end)| Arc::clone(end))
            .collect();
        open.iter().for_each(|end| end());
    }
}

impl Drop for PreviewProxy {
    fn drop(&mut self) {
        lock(&self.shared.routes).clear();
        let open: Vec<Ender> = lock(&self.shared.open)
            .values()
            .map(|(_, end)| Arc::clone(end))
            .collect();
        open.iter().for_each(|end| end());
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A short answer that closes the connection; the page names no address.
fn answer(c: &mut impl Write, status: u16, text: &str, extra: &[(&str, String)]) -> io::Result<()> {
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
fn refuse(c: &mut impl Client, status: u16, text: &str) {
    if answer(c, status, text, &[]).is_ok() {
        c.end(Shutdown::Write);
        let _ = c.limit(Some(Duration::from_millis(500)));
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

fn serve(mut client: impl Client, peer: SocketAddr, s: &Shared) {
    let (raw, rest) = match read_head(
        &mut Visitor(&mut client),
        Vec::new(),
        MAX_HEAD,
        HEAD_TIMEOUT,
    ) {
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
fn auth(client: &mut impl Client, s: &Shared, host: &str, framing: Framing, rest: &[u8]) {
    let Framing::Length(n) = framing else {
        return refuse(client, 400, "A ticket form needs Content-Length.");
    };
    if n > MAX_AUTH_BODY {
        return refuse(client, 400, "The ticket form is too long.");
    }
    let mut body = Vec::new();
    let Ok(mut reader) = client.other() else {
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
    mut client: impl Client,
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
    let wire = match (route.dial)() {
        Ok(wire) => wire,
        Err(NoWire::Busy) => {
            return refuse(&mut client, 503, "Too many connections to this workspace.");
        }
        Err(NoWire::Refused) => {
            return refuse(&mut client, 403, "This preview is not shared with you.");
        }
        Err(NoWire::Silent) => {
            let text = format!("The application on port {} does not answer.", preview.port);
            return refuse(&mut client, 502, &text);
        }
    };
    let Ok(visitor) = client.other() else {
        return (wire.end)();
    };
    let ending = Arc::clone(&wire.end);
    let end: Ender = Arc::new(move || {
        visitor.end(Shutdown::Both);
        ending();
    });
    let id = s.next.fetch_add(1, Ordering::SeqCst);
    lock(&s.open).insert(id, (preview.clone(), Arc::clone(&end)));
    // The route may have gone or changed while the connection was made; then nobody closes this one.
    let now = lock(&s.routes).get(preview).cloned();
    let same = |r: Route| {
        Arc::ptr_eq(&r.dial, &route.dial)
            && (r.visibility, &r.audience) == (route.visibility, &route.audience)
    };
    if !now.is_some_and(same) {
        lock(&s.open).remove(&id);
        (wire.end)();
        return refuse(&mut client, 421, "No preview here.");
    }
    if framing != Framing::None && head.has_token("expect", "100-continue") {
        let _ = client.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    if let Err(Unanswered) = relay(&mut client, wire, &out, framing, rest, websocket) {
        let text = format!(
            "The application on port {} gave no valid answer.",
            preview.port
        );
        refuse(&mut client, 502, &text);
    }
    end();
    lock(&s.open).remove(&id);
}

/// The client got no response head yet.
struct Unanswered;

/// The reading side of a [`Wire`], which has no time limit of its own: when the first limit it is given
/// is over, the whole connection ends, however often something arrived meanwhile.
struct Answer {
    reader: Box<dyn Read + Send>,
    end: Ender,
    /// Dropped when the limit does not hold any more.
    waiting: Option<Sender<()>>,
}

impl Read for Answer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reader.read(buf)
    }
}

impl Timed for Answer {
    fn limit(&mut self, left: Option<Duration>) -> io::Result<()> {
        let Some(left) = left else {
            self.waiting = None;
            return Ok(());
        };
        if self.waiting.is_some() {
            return Ok(());
        }
        let (done, waiting) = channel();
        let end = Arc::clone(&self.end);
        std::thread::Builder::new()
            .name("preview-proxy-wait".into())
            .spawn(move || {
                if waiting.recv_timeout(left) == Err(RecvTimeoutError::Timeout) {
                    end();
                }
            })?;
        self.waiting = Some(done);
        Ok(())
    }
}

/// Sends the request and its body, then the response back; `Err` only while the client has had
/// no response head, so it can still be told.
fn relay(
    client: &mut impl Client,
    wire: Wire,
    out: &Head,
    framing: Framing,
    rest: &[u8],
    websocket: bool,
) -> Result<(), Unanswered> {
    let mut writer = wire.writer;
    let mut upstream = Answer {
        reader: wire.reader,
        end: wire.end,
        waiting: None,
    };
    let sent = (|| -> io::Result<()> {
        writer.write_all(&out.to_bytes())?;
        client.limit(Some(BODY_IDLE))?;
        let mut reader = client.other()?;
        copy_body(framing, rest, &mut reader, &mut writer)?;
        writer.flush()
    })();
    sent.map_err(|_| Unanswered)?;
    let mut pre = Vec::new();
    // Interim answers other than `101` (`103 Early Hints`) are left out.
    let (response, after) = loop {
        let (raw, after) =
            read_head(&mut upstream, pre, MAX_HEAD, RESPONSE_TIMEOUT).map_err(|_| Unanswered)?;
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
    let _ = upstream.limit(None);
    let _ = respond(client, upstream, writer, &response, &after, websocket);
    Ok(())
}

/// Writes the response head without hop-by-hop fields and the proxy's cookie, then copies.
fn respond(
    client: &mut impl Client,
    mut upstream: Answer,
    writer: Box<dyn Write + Send>,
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
    client.limit(None)?;
    client.write_all(&back.to_bytes())?;
    client.write_all(after)?;
    if switching {
        let (mut from, mut writer) = (client.other()?, writer);
        let up = std::thread::spawn(move || {
            let _ = pass(&mut from, &mut writer);
        });
        let _ = pass(&mut upstream, client);
        client.end(Shutdown::Both);
        (upstream.end)();
        let _ = up.join();
    } else {
        pass(&mut upstream, client)?;
    }
    Ok(())
}

/// Copies until `from` ends or `to` takes no more, each piece at once.
fn pass(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let mut buf = [0u8; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                to.write_all(&buf[..n])?;
                to.flush()?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}
