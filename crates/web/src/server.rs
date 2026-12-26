//! The listener (`SPEC-0325`): TLS first, then the request head with host and origin checks, then
//! the credential, then the session protocol's bytes in WebSocket binary messages. `SPEC-0325` v4:
//! the credential buys a ticket at `POST /ticket` and only an upgrade with a ticket switches.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_identity::sessions::SessionRef;
use ferris_idea_session::{Grants, Peer, Right, SignIn, Transport, WorkspaceSet};
use futures_util::{SinkExt, StreamExt};
use ring::digest;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use zeroize::Zeroizing;

use crate::assets;
use crate::http::{self, Head, HeadError};
use crate::oidc;
use crate::passkey::{self, Answer};
use crate::release::Release;
use crate::ticket::{self, Tickets};
use crate::tls::{normalize_authority, normalize_origin};

/// A refusal says the same for every reason (behaviour 11).
const REFUSED: &str = "not authenticated";

/// The longest message; a session frame is at most 1 MiB, so this leaves room for overhead.
pub const MAX_MESSAGE: usize = 2 << 20;

/// Limits of the endpoint (behaviours 7, 11, 14, 15). Tests shorten the times.
#[derive(Debug, Clone)]
pub struct Limits {
    /// TLS handshake plus request head.
    pub head: Duration,
    /// For the body of `POST /ticket` (v4).
    pub credential: Duration,
    /// Failures per address in `window` before it is blocked.
    pub failures: u32,
    /// The failure window.
    pub window: Duration,
    /// How long an address stays blocked.
    pub block: Duration,
    /// Connections that are not yet authenticated.
    pub unauthenticated: usize,
    /// Authenticated connections.
    pub authenticated: usize,
    /// Between pings.
    pub ping: Duration,
    /// Silence that ends a connection.
    pub silence: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            head: Duration::from_secs(10),
            credential: Duration::from_secs(10),
            failures: 20,
            window: Duration::from_secs(60),
            block: Duration::from_secs(60),
            unauthenticated: 32,
            authenticated: 64,
            ping: Duration::from_secs(30),
            silence: Duration::from_secs(90),
        }
    }
}

/// What the listener needs.
pub struct WebConfig {
    /// Address to bind.
    pub addr: SocketAddr,
    /// `--allow-network`.
    pub allow_network: bool,
    /// `--wss-origin` values, already normalized with [`normalize_origin`].
    pub origins: Vec<String>,
    /// From `load_server_config`: the only way to make a listener.
    pub tls: Arc<rustls::ServerConfig>,
    /// `--wss-rights`: the rights of the owner credential.
    pub owner_rights: Vec<Right>,
    /// Signed-in people, whose session cookie buys a ticket (`SPEC-0385` behaviour 23); `None`
    /// where the server has no identity.
    pub signed_in: Option<crate::signed_in::SignedIn>,
    /// Limits.
    pub limits: Limits,
}

/// Why the listener did not start.
#[derive(Debug, thiserror::Error)]
pub enum WebError {
    /// A non-loopback address without `--allow-network` (behaviour 2).
    #[error("--listen {0} is not a loopback address; add --allow-network to listen on the network")]
    NetworkNotAllowed(SocketAddr),
    /// A network listener needs named origins (behaviour 2).
    #[error("a listener on the network needs at least one --wss-origin https://name[:port]")]
    NoOrigin,
    /// The backend has no fixed folder (behaviour 1).
    #[error("--wss needs a folder: a connection is bound to one project")]
    NoFolder,
    /// Binding or starting failed.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// No randomness.
    #[error("no random numbers")]
    Random,
}

#[derive(Default)]
struct Failures {
    map: HashMap<IpAddr, Entry>,
}

#[derive(Clone, Copy)]
struct Entry {
    count: u32,
    since: Instant,
    blocked_until: Option<Instant>,
}

struct Inner {
    backend: WorkspaceSet,
    allowed: Vec<String>,
    strict: bool,
    owner_hash: [u8; 32],
    owner_rights: Vec<Right>,
    signed_in: Option<crate::signed_in::SignedIn>,
    limits: Limits,
    failures: Mutex<Failures>,
    pre_auth: Arc<Semaphore>,
    live: Arc<Semaphore>,
    acceptor: TlsAcceptor,
    #[cfg(unix)]
    previews: Option<crate::previews::Previews>,
    documents: Option<Documents>,
    tickets: Mutex<Tickets<Admitted>>,
    stop: Notify,
}

/// What a credential admitted, held by its ticket until the upgrade.
struct Admitted {
    peer: Peer,
    grants: Grants,
    kind: &'static str,
    /// The session of a signed-in person; the connection ends with it.
    session: Option<SessionRef>,
}

/// A running endpoint.
pub struct Running {
    addr: SocketAddr,
    secret: Mutex<Option<Zeroizing<String>>>,
    inner: Arc<Inner>,
    stopped: Arc<AtomicBool>,
    runtime: Mutex<Option<tokio::runtime::Runtime>>,
}

impl Running {
    /// The address actually bound.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The owner credential, once (behaviour 12).
    pub fn take_owner_secret(&self) -> Option<String> {
        self.secret
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .map(|s| s.as_str().to_owned())
    }

    /// Stops accepting.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.inner.stop.notify_waiters();
        if let Some(rt) = self
            .runtime
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            rt.shutdown_background();
        }
    }

    /// Whether [`Running::stop`] was called.
    pub fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The authorities a loopback listener answers to.
fn loopback_authorities(port: u16) -> Vec<String> {
    vec![
        format!("localhost:{port}"),
        format!("127.0.0.1:{port}"),
        format!("[::1]:{port}"),
    ]
}

/// Starts the endpoint (behaviours 1–3). Every workspace must have a fixed folder; a set of
/// several is served behind the one endpoint (`SPEC-0364` v2 behaviour 18).
pub fn listen(config: WebConfig, backend: impl Into<WorkspaceSet>) -> Result<Running, WebError> {
    start(
        config,
        backend.into(),
        #[cfg(unix)]
        None,
        None,
    )
}

/// JSON that anybody may read, by its path: the documents of the server's OIDC issuer (`SPEC-0387`
/// behaviour 24). `None` for any other path.
pub type Documents = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// [`listen`] with `previews` as [`listen_with_previews`] takes them, and `documents`.
pub fn listen_beside(
    config: WebConfig,
    backend: impl Into<WorkspaceSet>,
    #[cfg(unix)] previews: Option<crate::previews::Previews>,
    documents: Option<Documents>,
) -> Result<Running, WebError> {
    start(
        config,
        backend.into(),
        #[cfg(unix)]
        previews,
        documents,
    )
}

/// [`listen`] that also takes the connections to preview hosts, on the same address and port
/// (`SPEC-0387` behaviour 42).
#[cfg(unix)]
pub fn listen_with_previews(
    config: WebConfig,
    backend: impl Into<WorkspaceSet>,
    previews: crate::previews::Previews,
) -> Result<Running, WebError> {
    start(config, backend.into(), Some(previews), None)
}

fn start(
    config: WebConfig,
    backend: WorkspaceSet,
    #[cfg(unix)] previews: Option<crate::previews::Previews>,
    documents: Option<Documents>,
) -> Result<Running, WebError> {
    if backend.workspaces().iter().any(|w| w.root.is_none()) {
        return Err(WebError::NoFolder);
    }
    if !config.addr.ip().is_loopback() {
        if !config.allow_network {
            return Err(WebError::NetworkNotAllowed(config.addr));
        }
        if config.origins.is_empty() {
            return Err(WebError::NoOrigin);
        }
    }
    let mut secret = Zeroizing::new([0u8; 32]);
    SystemRandom::new()
        .fill(secret.as_mut())
        .map_err(|_| WebError::Random)?;
    let secret = Zeroizing::new(ferris_idea_session::hello::hex(secret.as_ref()));
    let owner_hash = hash(&secret);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("web-endpoint")
        .enable_all()
        .build()?;
    let listener = runtime.block_on(TcpListener::bind(config.addr))?;
    let addr = listener.local_addr()?;
    let strict = !addr.ip().is_loopback();
    let mut allowed = config.origins;
    if addr.ip().is_loopback() {
        allowed.extend(loopback_authorities(addr.port()));
    }
    let limits = config.limits;
    #[cfg(unix)]
    let tls = previews
        .as_ref()
        .map_or_else(|| config.tls.clone(), |p| Arc::new(p.beside(&config.tls)));
    #[cfg(not(unix))]
    let tls = config.tls;
    let inner = Arc::new(Inner {
        backend,
        allowed,
        strict,
        owner_hash,
        owner_rights: config.owner_rights,
        signed_in: config.signed_in,
        failures: Mutex::new(Failures::default()),
        pre_auth: Arc::new(Semaphore::new(limits.unauthenticated)),
        live: Arc::new(Semaphore::new(limits.authenticated)),
        acceptor: TlsAcceptor::from(tls),
        #[cfg(unix)]
        previews,
        documents,
        tickets: Mutex::new(Tickets::new(ticket::LIFETIME)),
        stop: Notify::new(),
        limits,
    });
    runtime.spawn(accept_loop(listener, Arc::clone(&inner)));
    Ok(Running {
        addr,
        secret: Mutex::new(Some(secret)),
        inner,
        stopped: Arc::new(AtomicBool::new(false)),
        runtime: Mutex::new(Some(runtime)),
    })
}

fn hash(text: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(digest::digest(&digest::SHA256, text.as_bytes()).as_ref());
    out
}

async fn accept_loop(listener: TcpListener, inner: Arc<Inner>) {
    loop {
        tokio::select! {
            _ = inner.stop.notified() => return,
            accepted = listener.accept() => {
                let Ok((stream, peer)) = accepted else { continue };
                if inner.is_blocked(peer.ip()) {
                    continue;
                }
                let Ok(permit) = Arc::clone(&inner.pre_auth).try_acquire_owned() else {
                    continue;
                };
                tokio::spawn(handle(stream, peer, Arc::clone(&inner), permit));
            }
        }
    }
}

impl Inner {
    /// Where the page at `path` may send forms: the web client to preview hosts, if there are any.
    fn forms(&self, path: &str) -> Option<String> {
        #[cfg(unix)]
        return self
            .previews
            .as_ref()
            .filter(|_| path == "/")
            .map(crate::previews::Previews::forms);
        #[cfg(not(unix))]
        {
            let _ = path;
            None
        }
    }

    fn is_blocked(&self, ip: IpAddr) -> bool {
        let mut failures = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = failures.map.get_mut(&ip) else {
            return false;
        };
        match entry.blocked_until {
            Some(until) if Instant::now() < until => true,
            Some(_) => {
                failures.map.remove(&ip);
                false
            }
            None => false,
        }
    }

    fn record_failure(&self, ip: IpAddr) {
        let now = Instant::now();
        let mut failures = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        // The map cannot grow without bound: stale entries go first.
        if failures.map.len() >= 4096 {
            let (window, block) = (self.limits.window, self.limits.block);
            failures.map.retain(|_, e| {
                now.duration_since(e.since) < window + block
                    || e.blocked_until.is_some_and(|u| now < u)
            });
        }
        let entry = failures.map.entry(ip).or_insert(Entry {
            count: 0,
            since: now,
            blocked_until: None,
        });
        if now.duration_since(entry.since) >= self.limits.window {
            *entry = Entry {
                count: 0,
                since: now,
                blocked_until: None,
            };
        }
        entry.count += 1;
        if entry.count >= self.limits.failures {
            entry.blocked_until = Some(now + self.limits.block);
        }
    }

    fn lock_tickets(&self) -> std::sync::MutexGuard<'_, Tickets<Admitted>> {
        self.tickets.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn audit(&self, peer: IpAddr, outcome: &str) {
        self.backend
            .audit_event("web.connect", Some(&peer.to_string()), outcome);
    }

    /// Checks the two headers that keep other pages out (behaviours 8, 9). Returns a status.
    fn check_host(&self, head: &Head) -> Result<(), &'static str> {
        let host = head
            .header("host")
            .and_then(normalize_authority)
            .ok_or("421 Misdirected Request")?;
        if self.allowed.contains(&host) {
            Ok(())
        } else {
            Err("421 Misdirected Request")
        }
    }

    fn check_origin(&self, head: &Head) -> bool {
        head.header("origin")
            .and_then(|o| normalize_origin(o).ok())
            .is_some_and(|o| self.allowed.contains(&o))
    }

    /// What a credential admits (behaviours 12, 13): the owner every workspace of the set, a
    /// guest only the workspace whose room made its link (`SPEC-0364` v2 behaviour 18).
    fn identify(&self, credential: &str) -> Option<Admitted> {
        if hash(credential) == self.owner_hash {
            return Some(Admitted {
                peer: Peer {
                    name: "web:owner".into(),
                    rights: self.owner_rights.clone(),
                },
                grants: Grants::All,
                kind: "owner",
                session: None,
            });
        }
        if let Some(root) = self.backend.anonymous_link_root(credential) {
            let mut random = [0u8; 8];
            SystemRandom::new().fill(&mut random).ok()?;
            return Some(Admitted {
                peer: Peer {
                    name: format!("web-guest:{}", ferris_idea_session::hello::hex(&random)),
                    rights: vec![Right::View],
                },
                grants: Grants::Only(vec![(root, vec![Right::View])]),
                kind: "guest",
                session: None,
            });
        }
        None
    }

    /// A passkey route (`SPEC-0385` behaviour 52) for the checked JSON `body`; 404 where the
    /// server has no identity. A refusal counts as a failure of the address, like a credential's.
    fn passkey_answer(&self, head: &Head, body: &[u8], ip: IpAddr) -> Vec<u8> {
        let strict = self.strict;
        let door = self.signed_in.as_ref();
        let Some((door, routes)) = door.and_then(|d| Some((d, d.passkeys.as_ref()?))) else {
            return http::response(
                "404 Not Found",
                "text/plain; charset=utf-8",
                b"refused",
                strict,
            );
        };
        let cookie = head
            .header("cookie")
            .and_then(crate::signed_in::session_cookie);
        // A session the people store no longer carries starts and completes no registration
        // (behaviours 13, 17, 22), also when no live connection looks at the store.
        (door.review)();
        let answer = routes.answer(&head.path, body, cookie, &ip.to_string(), unix_now());
        self.http_answer(answer, ip, passkey::action(&head.path))
    }

    /// The HTTP answer of a sign-in route; a refusal counts as a failure of the address and gets
    /// an audit record of `action` with its reason.
    fn http_answer(&self, answer: Answer, ip: IpAddr, action: &str) -> Vec<u8> {
        let strict = self.strict;
        match answer {
            Answer::Json(v) => http::response(
                "200 OK",
                "application/json",
                v.to_string().as_bytes(),
                strict,
            ),
            Answer::Cookie(v, set) => http::response_with(
                "200 OK",
                "application/json",
                &[("Set-Cookie", set.as_str())],
                v.to_string().as_bytes(),
                strict,
            ),
            Answer::Refused(reason) => {
                self.record_failure(ip);
                self.refused(action, &reason, ip);
                not_authenticated(strict)
            }
            Answer::Unrecorded => {
                self.audit(ip, "audit_unwritable");
                http::response(
                    "503 Service Unavailable",
                    "text/plain; charset=utf-8",
                    b"refused",
                    strict,
                )
            }
            Answer::TooMany(first) => {
                if first {
                    let reason = "too many sign-in starts in a minute";
                    self.refused(action, reason, ip);
                }
                http::response(
                    "429 Too Many Requests",
                    "text/plain; charset=utf-8",
                    b"refused",
                    strict,
                )
            }
        }
    }

    /// Records why an attempt to sign in or to use a session was refused.
    fn refused(&self, action: &str, reason: &str, ip: IpAddr) {
        if let Some(door) = &self.signed_in {
            door.refused(action, reason, &ip.to_string());
        }
    }

    fn providers(&self) -> Option<&oidc::Providers> {
        self.signed_in.as_ref()?.oidc.as_deref()
    }

    /// `POST /auth/status`: the providers a person can sign in with, and whether the browser's
    /// session cookie is live. Asking is no sign-in attempt and no use of the session.
    fn status_answer(&self, head: &Head) -> Vec<u8> {
        let signed_in = head
            .header("cookie")
            .and_then(crate::signed_in::session_cookie)
            .zip(self.signed_in.as_ref())
            .is_some_and(|(c, door)| door.keeps(&SessionRef::of(c), false, unix_now()));
        let ids = self.providers().map_or_else(Vec::new, |p| p.ids());
        let body = json!({"providers": ids, "signed_in": signed_in}).to_string();
        http::response("200 OK", "application/json", body.as_bytes(), self.strict)
    }

    /// `POST /auth/oidc/start` (`SPEC-0385` behaviour 5); 502 when the provider gives no usable
    /// discovery document, with the reason on the server's standard error only.
    async fn oidc_start(&self, body: &[u8], ip: IpAddr) -> Vec<u8> {
        let text = "text/plain; charset=utf-8";
        let Some(providers) = self.providers() else {
            return http::response("404 Not Found", text, b"refused", self.strict);
        };
        match providers.start(body, &ip.to_string(), unix_now()).await {
            Ok(answer) => self.http_answer(answer, ip, oidc::ACTION),
            Err(reason) => {
                eprintln!("ferris-idea serve: no sign-in: {reason}");
                self.audit(ip, "oidc_unavailable");
                http::response("502 Bad Gateway", text, b"refused", self.strict)
            }
        }
    }

    /// `GET /auth/oidc/callback` (`SPEC-0385` behaviours 6 to 9): the session cookie and the way
    /// back to the page, or a page that says nobody was signed in.
    async fn oidc_callback(&self, head: &Head, query: &str, ip: IpAddr) -> Vec<u8> {
        let page = "text/html; charset=utf-8";
        let Some(providers) = self.providers() else {
            return http::response("404 Not Found", page, b"not found", self.strict);
        };
        let gone = oidc::binding_gone();
        let done = providers
            .callback(query, head.header("cookie"), &ip.to_string(), unix_now())
            .await;
        match done {
            Ok(cookie) => {
                let fields = [
                    ("Location", "/"),
                    ("Set-Cookie", cookie.as_str()),
                    ("Set-Cookie", gone.as_str()),
                ];
                http::response_with("303 See Other", page, &fields, b"", self.strict)
            }
            Err(refusal) => {
                self.record_failure(ip);
                self.refused(oidc::ACTION, &refusal.reason, ip);
                let body = oidc::refusal_page(refusal.code.as_deref());
                let fields = [("Set-Cookie", gone.as_str())];
                http::response_with(
                    "401 Unauthorized",
                    page,
                    &fields,
                    body.as_bytes(),
                    self.strict,
                )
            }
        }
    }

    /// What the session cookie of `head` admits (`SPEC-0385` behaviour 23): its person, with the
    /// rights the step-up of behaviour 24 leaves, to every workspace of the set.
    fn admit_session(&self, head: &Head, ip: IpAddr) -> Option<Admitted> {
        let door = self.signed_in.as_ref()?;
        let cookie = head
            .header("cookie")
            .and_then(crate::signed_in::session_cookie)?;
        let (name, rights, session) = door
            .admit(cookie, unix_now())
            .inspect_err(|reason| door.refused("session", reason, &ip.to_string()))
            .ok()?;
        Some(Admitted {
            peer: Peer { name, rights },
            grants: Grants::All,
            kind: "person",
            session: Some(session),
        })
    }

    /// Whether the session behind an admission is live still; the owner and guests have none.
    fn session_lives(&self, admitted: &Admitted, used: bool) -> bool {
        admitted
            .session
            .as_ref()
            .is_none_or(|session| self.keeps(session, used))
    }

    fn keeps(&self, session: &SessionRef, used: bool) -> bool {
        self.signed_in
            .as_ref()
            .is_some_and(|door| door.keeps(session, used, unix_now()))
    }
}

pub(crate) fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

async fn handle(
    stream: TcpStream,
    peer: SocketAddr,
    inner: Arc<Inner>,
    permit: OwnedSemaphorePermit,
) {
    let _ = stream.set_nodelay(true);
    let limits = inner.limits.clone();
    let tls = match tokio::time::timeout(limits.head, inner.acceptor.accept(stream)).await {
        Ok(Ok(tls)) => tls,
        _ => return,
    };
    // The proxy limits its own connections; one that waits there keeps nobody from signing in here.
    #[cfg(unix)]
    if let Some(previews) = &inner.previews
        && previews.holds(tls.get_ref().1.server_name())
    {
        drop(permit);
        let _ = previews.pass(tls, peer).await;
        return;
    }
    let mut tls = tls;
    let (head, rest) =
        match tokio::time::timeout(limits.head, http::read_request_head(&mut tls)).await {
            Ok(Ok(read)) => read,
            Ok(Err(HeadError::TooLarge)) => {
                let _ = refuse(
                    &mut tls,
                    "431 Request Header Fields Too Large",
                    inner.strict,
                )
                .await;
                return;
            }
            Ok(Err(_)) | Err(_) => return,
        };
    if head.method != "GET" && head.method != "POST" {
        let _ = refuse(&mut tls, "405 Method Not Allowed", inner.strict).await;
        return;
    }
    if let Err(status) = inner.check_host(&head) {
        let _ = refuse(&mut tls, status, inner.strict).await;
        return;
    }
    if head.method == "POST" {
        let answer = ticket_answer(&inner, &head, rest, &mut tls, peer.ip()).await;
        let _ = tls.write_all(&answer).await;
        let _ = tls.shutdown().await;
        return;
    }
    // A GET carries no body.
    if !rest.is_empty() {
        return;
    }
    if !head.is_upgrade() {
        let callback = head
            .path
            .split_once('?')
            .filter(|(path, _)| *path == oidc::CALLBACK);
        let bytes = match (callback, assets::lookup(&head.path)) {
            (Some((_, query)), _) => inner.oidc_callback(&head, query, peer.ip()).await,
            (None, Some(a)) => http::response_for(
                "200 OK",
                a.content_type,
                &[("ETag", &a.etag)],
                &a.body,
                inner.strict,
                inner.forms(&head.path).as_deref(),
            ),
            (None, None) => match inner.documents.as_ref().and_then(|d| d(&head.path)) {
                Some(json) => {
                    http::response("200 OK", "application/json", json.as_bytes(), inner.strict)
                }
                None => http::response(
                    "404 Not Found",
                    "text/plain; charset=utf-8",
                    b"not found",
                    inner.strict,
                ),
            },
        };
        let _ = tls.write_all(&bytes).await;
        let _ = tls.shutdown().await;
        return;
    }
    if !inner.check_origin(&head) {
        inner.audit(peer.ip(), "origin_refused");
        let _ = refuse(&mut tls, "403 Forbidden", inner.strict).await;
        return;
    }
    if head.path != "/" {
        let _ = refuse(&mut tls, "404 Not Found", inner.strict).await;
        return;
    }
    let key = match (
        head.header("sec-websocket-version"),
        head.header("sec-websocket-key"),
    ) {
        (Some("13"), Some(key)) => key.to_owned(),
        _ => {
            let _ = refuse(&mut tls, "426 Upgrade Required", inner.strict).await;
            return;
        }
    };
    // Nobody reaches the WebSocket layer without a ticket (v4 behaviour 11).
    let admitted = head
        .header("sec-websocket-protocol")
        .and_then(ticket::from_protocols)
        .and_then(|t| inner.lock_tickets().redeem(t, peer.ip()))
        // A ticket bought before a sign-out is worth nothing after it.
        .filter(|admitted| inner.session_lives(admitted, false));
    let Some(admitted) = admitted else {
        inner.record_failure(peer.ip());
        inner.audit(peer.ip(), "ticket_refused");
        let _ = refuse(&mut tls, "401 Unauthorized", inner.strict).await;
        return;
    };
    let Ok(live) = Arc::clone(&inner.live).try_acquire_owned() else {
        let _ = refuse(&mut tls, "503 Service Unavailable", inner.strict).await;
        return;
    };
    let accept = derive_accept_key(key.as_bytes());
    if tls
        .write_all(&http::switching(&accept, ticket::SUBPROTOCOL, inner.strict))
        .await
        .is_err()
    {
        return;
    }
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(MAX_MESSAGE);
    config.max_frame_size = Some(MAX_MESSAGE);
    let mut ws = WebSocketStream::from_raw_socket(tls, Role::Server, Some(config)).await;
    if ws
        .send(Message::text(
            json!({"ok": true, "as": admitted.kind}).to_string(),
        ))
        .await
        .is_err()
    {
        return;
    }
    inner.audit(peer.ip(), "accepted");
    drop(permit);
    let runtime = tokio::runtime::Handle::current();
    let (transport, link, pump) = bridge_linked(ws, limits.ping, limits.silence, &runtime);
    // The room gives Runner to this sign-in, never to the account (`SPEC-0323` behaviour 102).
    let door = inner.signed_in.as_ref();
    let sign_in = admitted.session.clone().zip(door).map(|(session, door)| {
        let (id, sessions) = (session.id().to_owned(), Arc::clone(&door.sessions));
        let release = door.passkeys.clone().map(|passkeys| {
            let (inner, ip) = (Arc::clone(&inner), peer.ip());
            Arc::new(Release {
                door: door.clone(),
                passkeys,
                session: session.clone(),
                address: ip.to_string(),
                failed: move || inner.record_failure(ip),
            })
        });
        // Asked often, so without a look at the people store: the live connections take that.
        let sign_in = SignIn::new(&id, move || sessions.keeps(&session, false, unix_now()));
        match release {
            Some(release) => sign_in.with_release(release),
            None => sign_in,
        }
    });
    if let Some(session) = admitted.session {
        let (inner, ip) = (Arc::clone(&inner), peer.ip());
        tokio::spawn(async move {
            if end_with_session(|used| inner.keeps(&session, used), &link, pump).await {
                inner.audit(ip, "session_ended");
            }
        });
    }
    let backend = inner.backend.clone();
    std::thread::spawn(move || {
        match sign_in {
            Some(s) => backend.serve_person(transport, admitted.peer, s, admitted.grants),
            None => backend.serve_device(transport, admitted.peer, admitted.grants),
        }
        drop(live);
    });
}

/// `POST /ticket` (v4 behaviours 7, 9, 11): the origin first, then a bounded JSON body, then the
/// credential. The passkey routes of `SPEC-0385` take the same checks. Returns the whole answer.
async fn ticket_answer<S: AsyncRead + Unpin>(
    inner: &Inner,
    head: &Head,
    rest: Vec<u8>,
    tls: &mut S,
    ip: IpAddr,
) -> Vec<u8> {
    let strict = inner.strict;
    let plain =
        |status: &str| http::response(status, "text/plain; charset=utf-8", b"refused", strict);
    let known = ["/ticket", oidc::START, oidc::STATUS].contains(&head.path.as_str());
    if !known && !passkey::is_route(&head.path) {
        return plain("404 Not Found");
    }
    if !inner.check_origin(head) {
        let reason = "the request comes from another origin";
        match head.path.as_str() {
            path if passkey::is_route(path) => inner.refused(passkey::action(path), reason, ip),
            oidc::START => inner.refused(oidc::ACTION, reason, ip),
            _ => inner.audit(ip, "origin_refused"),
        }
        return plain("403 Forbidden");
    }
    if head.header("transfer-encoding").is_some() {
        return plain("400 Bad Request");
    }
    let json_type = head.header("content-type").is_some_and(|t| {
        t.split(';')
            .next()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("application/json"))
    });
    if !json_type {
        return plain("415 Unsupported Media Type");
    }
    let Some(length) = head
        .header("content-length")
        .and_then(|l| l.parse::<usize>().ok())
    else {
        return plain("411 Length Required");
    };
    if length > http::MAX_BODY {
        return plain("413 Content Too Large");
    }
    let body =
        match tokio::time::timeout(inner.limits.credential, http::read_body(tls, rest, length))
            .await
        {
            Ok(Ok(body)) => Zeroizing::new(body),
            Ok(Err(HeadError::TooLarge)) => return plain("413 Content Too Large"),
            _ => {
                inner.record_failure(ip);
                inner.audit(ip, "no_credential");
                return not_authenticated(strict);
            }
        };
    match head.path.as_str() {
        "/ticket" => {}
        oidc::STATUS => return inner.status_answer(head),
        oidc::START => return inner.oidc_start(&body, ip).await,
        _ => return inner.passkey_answer(head, &body, ip),
    }
    let credential = serde_json::from_slice::<Value>(&body).ok().and_then(|v| {
        v["credential"]
            .as_str()
            .map(|s| Zeroizing::new(s.to_owned()))
    });
    // A credential in the body, or else the session cookie of a signed-in person.
    let admitted = match credential.as_deref() {
        Some(c) => inner.identify(c),
        None => inner.admit_session(head, ip),
    };
    let Some(admitted) = admitted else {
        inner.record_failure(ip);
        inner.audit(ip, "credential_refused");
        return not_authenticated(strict);
    };
    let kind = admitted.kind;
    match inner.lock_tickets().issue(admitted, ip) {
        Ok(ticket) => {
            let ticket = Zeroizing::new(json!({"ticket": ticket, "as": kind}).to_string());
            inner.audit(ip, "ticket_issued");
            http::response("200 OK", "application/json", ticket.as_bytes(), strict)
        }
        Err(_) => plain("503 Service Unavailable"),
    }
}

/// The one refusal of a credential: always the same body (behaviour 11).
fn not_authenticated(strict: bool) -> Vec<u8> {
    let body = json!({"error": REFUSED}).to_string();
    http::response(
        "401 Unauthorized",
        "application/json",
        body.as_bytes(),
        strict,
    )
}

async fn refuse<S: AsyncWrite + Unpin>(tls: &mut S, status: &str, strict: bool) -> io::Result<()> {
    let bytes = http::response(status, "text/plain; charset=utf-8", b"refused", strict);
    tls.write_all(&bytes).await?;
    tls.shutdown().await
}

/// Puts a WebSocket under a [`Transport`] of the session protocol (behaviour 15): binary messages
/// are the bytes in both directions, message boundaries mean nothing, text closes the connection.
pub fn bridge<S>(
    ws: WebSocketStream<S>,
    ping: Duration,
    silence: Duration,
    runtime: tokio::runtime::Handle,
) -> Transport
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    bridge_linked(ws, ping, silence, &runtime).0
}

/// How often a connection asks whether its session is live (`SPEC-0385` behaviour 22 allows one
/// second to the end, the close included).
const SESSION_CHECK: Duration = Duration::from_millis(250);

/// How long the close of a connection whose session ended may take before it is cut.
const SESSION_CLOSE: Duration = Duration::from_millis(250);

/// Ends the connection of `link` when its session does (`SPEC-0385` behaviours 17, 21, 22): signed
/// out, ended with its person or passkey, or past a limit. `keeps` answers whether the session is
/// live and hears whether the page sent anything since the last call. Answers whether the session
/// ended the connection, rather than the connection itself.
async fn end_with_session(
    keeps: impl Fn(bool) -> bool,
    link: &Link,
    mut pump: tokio::task::JoinHandle<()>,
) -> bool {
    loop {
        tokio::select! {
            _ = &mut pump => return false,
            () = tokio::time::sleep(SESSION_CHECK) => {}
        }
        if !keeps(link.used.swap(false, Ordering::SeqCst)) {
            break;
        }
    }
    link.ended.store(true, Ordering::SeqCst);
    link.stop.notify_one();
    // A page that does not read, or a backend that does not, must not hold the connection open.
    if tokio::time::timeout(SESSION_CLOSE, &mut pump)
        .await
        .is_err()
    {
        pump.abort();
    }
    true
}

/// The text message a page sends, at most every ten seconds, after input of the person.
const ACTIVE: &str = "active";

/// What a pump shares with its transport and with [`end_with_session`].
#[derive(Default)]
struct Link {
    stop: Notify,
    /// The page said since the last look that the person did something.
    used: AtomicBool,
    /// The session is over: nothing received is handed on, nothing waiting goes out.
    ended: AtomicBool,
}

fn bridge_linked<S>(
    ws: WebSocketStream<S>,
    ping: Duration,
    silence: Duration,
    runtime: &tokio::runtime::Handle,
) -> (Transport, Arc<Link>, tokio::task::JoinHandle<()>)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (incoming_tx, incoming_rx) = mpsc::channel::<Vec<u8>>(64);
    let (outgoing_tx, outgoing_rx) = mpsc::channel::<Vec<u8>>(64);
    let link = Arc::new(Link::default());
    let pump = runtime.spawn(pump(
        ws,
        incoming_tx,
        outgoing_rx,
        Arc::clone(&link),
        ping,
        silence,
    ));
    let closing = Arc::clone(&link);
    let transport = Transport {
        reader: Box::new(ChannelReader {
            rx: incoming_rx,
            link: Arc::clone(&link),
            pending: Vec::new(),
            at: 0,
        }),
        writer: Box::new(ChannelWriter { tx: outgoing_tx }),
        closer: Arc::new(move || closing.stop.notify_one()),
    };
    (transport, link, pump)
}

async fn pump<S>(
    mut ws: WebSocketStream<S>,
    incoming: mpsc::Sender<Vec<u8>>,
    mut outgoing: mpsc::Receiver<Vec<u8>>,
    link: Arc<Link>,
    ping: Duration,
    silence: Duration,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut ticks = tokio::time::interval(ping);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ticks.tick().await;
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            () = link.stop.notified() => {
                // What was written before the close still goes out: a refused hello's answer
                // (`SPEC-0364` behaviour 6) is written and the connection closed right after.
                while !link.ended.load(Ordering::SeqCst)
                    && let Ok(bytes) = outgoing.try_recv()
                {
                    if ws.send(Message::binary(bytes)).await.is_err() {
                        break;
                    }
                }
                break;
            }
            _ = ticks.tick() => {
                if heard.elapsed() > silence {
                    break;
                }
                if ws.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            bytes = outgoing.recv() => {
                let Some(bytes) = bytes else { break };
                if ws.send(Message::binary(bytes)).await.is_err() {
                    break;
                }
            }
            message = ws.next() => {
                heard = Instant::now();
                match message {
                    // What the page says after input of the person, and only this, is use of the
                    // session (`SPEC-0385` behaviour 21): its calls and acknowledgements also run
                    // while nobody is there.
                    Some(Ok(Message::Text(text))) if text.as_str() == ACTIVE => {
                        link.used.store(true, Ordering::SeqCst);
                    }
                    Some(Ok(Message::Binary(bytes))) => {
                        if incoming.send(bytes.to_vec()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                    _ => break,
                }
            }
        }
    }
    drop(incoming);
    let _ = ws.close(None).await;
}

struct ChannelReader {
    rx: mpsc::Receiver<Vec<u8>>,
    link: Arc<Link>,
    pending: Vec<u8>,
    at: usize,
}

impl Read for ChannelReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.pending.len() {
            match self.rx.blocking_recv() {
                Some(bytes) => {
                    self.pending = bytes;
                    self.at = 0;
                }
                None => return Ok(0),
            }
        }
        if self.link.ended.load(Ordering::SeqCst) {
            return Ok(0);
        }
        let n = buf.len().min(self.pending.len() - self.at);
        buf[..n].copy_from_slice(&self.pending[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

struct ChannelWriter {
    tx: mpsc::Sender<Vec<u8>>,
}

impl Write for ChannelWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tx
            .blocking_send(buf.to_vec())
            .map(|()| buf.len())
            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0385` behaviour 22: a page that reads nothing cannot hold its connection past the end
    /// of its session, and what it sent before the end is not handed on after it.
    #[test]
    fn an_ended_session_cuts_a_connection_that_reads_nothing() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let (server, client) = tokio::io::duplex(256);
        let (server, mut client) = rt.block_on(async {
            (
                WebSocketStream::from_raw_socket(server, Role::Server, None).await,
                WebSocketStream::from_raw_socket(client, Role::Client, None).await,
            )
        });
        let minute = Duration::from_secs(60);
        let (mut transport, link, pump) = bridge_linked(server, minute, minute, rt.handle());
        rt.block_on(client.send(Message::binary(b"late".to_vec())))
            .unwrap();
        // More than the page's side of the pipe holds: the pump is stuck in its first send.
        for _ in 0..32 {
            transport.writer.write_all(&[0; 1024]).unwrap();
        }
        let live = Arc::new(AtomicBool::new(true));
        let looks = Arc::clone(&live);
        let watched = Arc::clone(&link);
        let watch = rt.spawn(async move {
            end_with_session(|_| looks.load(Ordering::SeqCst), &watched, pump).await
        });
        std::thread::sleep(2 * SESSION_CHECK);
        assert!(!watch.is_finished(), "a live session is left alone");
        live.store(false, Ordering::SeqCst);
        let ended = Instant::now();
        assert!(rt.block_on(watch).unwrap());
        // The writer fails once the pump is gone, and the reader answers the end of the stream.
        while transport.writer.write_all(&[0; 1024]).is_ok() {}
        let mut buf = [0; 16];
        assert_eq!(transport.reader.read(&mut buf).unwrap(), 0);
        assert!(
            ended.elapsed() < Duration::from_secs(1),
            "{:?}",
            ended.elapsed()
        );
    }
}
