//! The optional self-hosted relay (`SPEC-0324` v5 behaviours 7a–7h, `ADR-0040`): the relay itself,
//! the hop an endpoint opens to it, and the pipe through a joined pair of hops. Every hop is the
//! hybrid `XKpsk3` channel of `ADR-0025` §1b with the relay's key pinned and the endpoint's key on
//! the relay's allow list; inside the joined hops host and device run their own handshake end to
//! end, so the relay holds no session key and sees only ciphertext.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::channel::{Channel, Limits, Pipe};
use crate::keys::{KeyError, hex, unhex32};
use crate::listener::Timing;
use crate::noise::{
    Accept, Goal, HandshakeError, Identity, fingerprint, initiate, prologue, respond,
};

/// The default port of `ferris-idea-relay` (`SPEC-0324` behaviour 7b).
pub const DEFAULT_RELAY_PORT: u16 = 47200;
/// Waiting hops one host may keep at the relay (`SPEC-0324` behaviour 7h).
pub const MAX_WAITING: usize = 4;
/// Joined sessions per key (`SPEC-0324` behaviour 7h).
pub const MAX_JOINED: usize = 16;
/// The allow list's file name in the relay's state folder (`SPEC-0324` behaviour 7c).
pub const ALLOW_FILE: &str = "allow";

const LINE: usize = 80;

/// A relay and the key it must prove (`SPEC-0324` behaviour 7f).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayRoute {
    /// `host:port` of the relay.
    pub address: String,
    /// The relay's static public key.
    pub key: [u8; 32],
}

/// Why a hop to a relay failed.
#[derive(Debug, thiserror::Error)]
pub enum RelayError {
    /// The relay cannot be reached.
    #[error("cannot reach the relay {0}: {1}")]
    Connect(String, String),
    /// The relay did not prove the pinned key, or refused this endpoint's key.
    /// The relay refuses without a reason (`ADR-0025` §8: a refusal sends no byte), so both causes
    /// are named.
    #[error(
        "the relay {0} closed the connection: either its key is not the one given (a changed relay \
         key), or this machine's key is not on its allow list"
    )]
    Refused(String),
    /// Another handshake failure.
    #[error("the handshake with the relay {0} failed: {1}")]
    Handshake(String, String),
    /// The host has no waiting connection at the relay.
    #[error("the host is not connected to the relay {0}; start `serve --pair` with this relay")]
    NoHost(String),
    /// A limit of the relay.
    #[error("the relay {0} is at its limit for this key; try again later")]
    Busy(String),
    /// The hop ended.
    #[error("the connection to the relay {0} ended: {1}")]
    Ended(String, String),
}

/// A byte pipe through a pair of joined hops; the end-to-end handshake runs over it.
#[derive(Clone)]
pub struct RelayPipe {
    reader: Arc<Mutex<Box<dyn Read + Send>>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    closer: Arc<dyn Fn() + Send + Sync>,
}

impl RelayPipe {
    fn new(channel: Channel) -> Self {
        let t = channel.into_transport();
        Self {
            reader: Arc::new(Mutex::new(t.reader)),
            writer: Arc::new(Mutex::new(t.writer)),
            closer: t.closer,
        }
    }
}

impl Read for RelayPipe {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.reader
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .read(out)
    }
}

impl Write for RelayPipe {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.writer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .flush()
    }
}

impl Pipe for RelayPipe {
    fn duplicate(&self) -> io::Result<Box<dyn Pipe>> {
        Ok(Box::new(self.clone()))
    }

    fn shut(&self) {
        (self.closer)();
    }

    fn limit_reads(&self, _limit: Duration) -> io::Result<()> {
        Ok(())
    }

    fn watches_silence(&self) -> bool {
        true
    }
}

/// Opens a hop to the relay: TCP, the hybrid handshake pinning the relay's key, a channel.
fn hop(route: &RelayRoute, identity: &Identity, role: &str) -> Result<Channel, RelayError> {
    let address = &route.address;
    let connect = |e: String| RelayError::Connect(address.clone(), e);
    let target = address
        .to_socket_addrs()
        .map_err(|e| connect(e.to_string()))?
        .next()
        .ok_or_else(|| connect("no address".into()))?;
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(10))
        .map_err(|e| connect(e.to_string()))?;
    let limit = Some(crate::client::HANDSHAKE_LIMIT);
    let _ = stream.set_read_timeout(limit);
    let _ = stream.set_write_timeout(limit);
    let done = initiate(
        &mut stream,
        identity,
        Goal::Known(&route.key),
        &prologue("endpoint", "relay"),
        role,
    )
    .map_err(|e| match e {
        HandshakeError::Noise | HandshakeError::Closed => RelayError::Refused(address.clone()),
        other => RelayError::Handshake(address.clone(), other.to_string()),
    })?;
    let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
    Channel::new(stream, done.transport, Limits::default())
        .map_err(|e| RelayError::Ended(address.clone(), e.to_string()))
}

/// Sends the control line and reads the relay's answer. The relay checks the allow list after the
/// last handshake message and refuses by closing, so a hop that ends before any answer is refused.
fn ask(route: &RelayRoute, channel: &mut Channel, line: &str) -> Result<(), RelayError> {
    let refused = |_: io::Error| RelayError::Refused(route.address.clone());
    channel.write_line(line).map_err(refused)?;
    match channel.read_line(LINE).map_err(refused)?.as_str() {
        "go" => Ok(()),
        "none" => Err(RelayError::NoHost(route.address.clone())),
        "busy" => Err(RelayError::Busy(route.address.clone())),
        other => Err(RelayError::Ended(
            route.address.clone(),
            format!("unexpected answer {other:?}"),
        )),
    }
}

/// The device side: a pipe to the host with key `host` through the relay (`SPEC-0324` behaviour
/// 7d). The end-to-end handshake (`start_pairing_on`, `connect_known_on`) runs over it.
pub fn dial(
    route: &RelayRoute,
    identity: &Identity,
    host: &[u8; 32],
) -> Result<RelayPipe, RelayError> {
    let mut channel = hop(route, identity, "device")?;
    ask(route, &mut channel, &format!("to {}", hex(host)))?;
    Ok(RelayPipe::new(channel))
}

/// The host side: one waiting hop, returned once a device is joined to it (`SPEC-0324` behaviour
/// 7g). `on_hop` receives a function that ends the waiting hop.
pub fn host_wait(
    route: &RelayRoute,
    identity: &Identity,
    on_hop: &dyn Fn(Arc<dyn Fn() + Send + Sync>),
) -> Result<RelayPipe, RelayError> {
    let mut channel = hop(route, identity, "host")?;
    on_hop(channel.closer());
    ask(route, &mut channel, "wait")?;
    Ok(RelayPipe::new(channel))
}

/// The relay's public key as 64 hex digits, as users copy it (`SPEC-0324` behaviour 7b).
pub fn key_hex(identity: &Identity) -> String {
    hex(&identity.public)
}

/// Reads the allow list (`SPEC-0324` behaviour 7c): a missing file admits nobody; a file with too
/// open rights is an error.
pub fn read_allow_list(path: &Path) -> Result<HashSet<[u8; 32]>, KeyError> {
    #[cfg(unix)]
    let text = crate::keys::unix_files::read_checked(path, 0)?;
    #[cfg(not(unix))]
    let text: Option<String> = {
        let _ = path;
        None
    };
    let mut keys = HashSet::new();
    for line in text.unwrap_or_default().lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some(word) = line.split_whitespace().next() else {
            continue;
        };
        let key = unhex32(&word.to_ascii_lowercase()).ok_or_else(|| {
            KeyError(format!(
                "{}: not a 64-digit hex key: {word}",
                path.display()
            ))
        })?;
        keys.insert(key);
    }
    Ok(keys)
}

/// How the relay runs (`SPEC-0324` behaviour 7b).
pub struct RelayOptions {
    /// Address to bind.
    pub addr: SocketAddr,
    /// A non-loopback address was explicitly allowed.
    pub allow_network: bool,
    /// The allow list.
    pub allow: PathBuf,
    /// Handshake limit, rate limits and the period of the allow-list check.
    pub timing: Timing,
    /// Hop channel limits.
    pub limits: Limits,
    /// Sees, and may change, every byte the relay copies between joined hops. For the tests of
    /// SEC-12 only; `None` in the program.
    #[doc(hidden)]
    pub tap: Option<Arc<Tap>>,
}

type Closer = Arc<dyn Fn() + Send + Sync>;

/// What the test tap of [`RelayOptions`] is.
pub type Tap = dyn Fn(&mut [u8]) + Send + Sync;

struct Waiting {
    id: u64,
    channel: Channel,
}

#[derive(Default)]
struct State {
    waiting: HashMap<[u8; 32], Vec<Waiting>>,
    joined: HashMap<[u8; 32], usize>,
    live: HashMap<[u8; 32], Vec<(u64, Closer)>>,
    rates: HashMap<IpAddr, (Instant, u32, u32, Option<Instant>)>,
}

impl State {
    /// Whether `key` is at the limit of joined sessions.
    fn full(&self, key: &[u8; 32]) -> bool {
        self.joined.get(key).copied().unwrap_or(0) >= MAX_JOINED
    }
}

struct Relay {
    identity: Identity,
    options: RelayOptions,
    allowed: Mutex<HashSet<[u8; 32]>>,
    state: Mutex<State>,
    next: AtomicU64,
    stop: AtomicBool,
    log: Box<dyn Fn(&str) + Send + Sync>,
}

/// A running relay.
pub struct RunningRelay {
    relay: Arc<Relay>,
    /// The address it listens on.
    pub addr: SocketAddr,
}

impl RunningRelay {
    /// Stops accepting and closes every hop.
    pub fn stop(&self) {
        self.relay.stop.store(true, Ordering::SeqCst);
        let all: Vec<Closer> = {
            let mut s = self.relay.lock();
            s.waiting.clear();
            s.live
                .values()
                .flatten()
                .map(|(_, c)| Arc::clone(c))
                .collect()
        };
        all.iter().for_each(|c| c());
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
    }
}

/// Starts the relay; returns once it is bound. `log` gets one line per event, never content.
pub fn run_relay(
    options: RelayOptions,
    identity: Identity,
    log: Box<dyn Fn(&str) + Send + Sync>,
) -> Result<RunningRelay, crate::listener::ListenError> {
    use crate::listener::ListenError;
    if !options.addr.ip().is_loopback() && !options.allow_network {
        return Err(ListenError::NotLoopback(options.addr));
    }
    let allowed = read_allow_list(&options.allow)?;
    let listener = TcpListener::bind(options.addr)
        .map_err(|e| ListenError::Bind(options.addr, e.to_string()))?;
    let mut addr = listener
        .local_addr()
        .map_err(|e| ListenError::Bind(options.addr, e.to_string()))?;
    log(&format!(
        "ferris-idea-relay: listening on {addr}; relay key {} (fingerprint {}); {} allowed keys",
        hex(&identity.public),
        fingerprint(&identity.public),
        allowed.len()
    ));
    if allowed.is_empty() {
        log(&format!(
            "no endpoint can use the relay yet: add the public keys of host and device to {} \
             (64 hex digits per line, mode 0600)",
            options.allow.display()
        ));
    }
    if addr.ip().is_unspecified() {
        addr.set_ip(IpAddr::from([127, 0, 0, 1]));
    }
    let relay = Arc::new(Relay {
        identity,
        options,
        allowed: Mutex::new(allowed),
        state: Mutex::new(State::default()),
        next: AtomicU64::new(0),
        stop: AtomicBool::new(false),
        log,
    });
    {
        let relay = Arc::clone(&relay);
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                if relay.stop.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = conn else { continue };
                let Ok(peer) = stream.peer_addr() else {
                    continue;
                };
                if relay.admit(peer.ip()) {
                    let relay = Arc::clone(&relay);
                    std::thread::spawn(move || relay.handle(stream, peer.ip()));
                }
            }
        });
    }
    {
        let relay = Arc::clone(&relay);
        std::thread::spawn(move || relay.watch_allow_list());
    }
    Ok(RunningRelay { relay, addr })
}

impl Relay {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_allowed(&self, key: &[u8; 32]) -> bool {
        self.allowed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(key)
    }

    /// `ADR-0025` §8 per source address: 10 attempts a minute, back-off after failures.
    fn admit(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut s = self.lock();
        let r = s.rates.entry(ip).or_insert((now, 0, 0, None));
        if r.3.is_some_and(|u| u > now) {
            return false;
        }
        if now.duration_since(r.0) >= Duration::from_secs(60) {
            (r.0, r.1) = (now, 0);
        }
        r.1 += 1;
        r.1 <= self.options.timing.attempts_per_minute
    }

    fn record(&self, ip: IpAddr, ok: bool) {
        let t = self.options.timing;
        let mut s = self.lock();
        let Some(r) = s.rates.get_mut(&ip) else {
            return;
        };
        if ok {
            (r.2, r.3) = (0, None);
            return;
        }
        r.2 += 1;
        let wait = t
            .backoff
            .saturating_mul(1 << r.2.saturating_sub(1).min(16))
            .min(t.backoff_cap);
        r.3 = Some(Instant::now() + wait);
    }

    /// Re-reads the allow list once a period; a key taken off it loses its hops (behaviour 7c).
    fn watch_allow_list(&self) {
        while !self.stop.load(Ordering::SeqCst) {
            std::thread::sleep(self.options.timing.poll);
            let now = match read_allow_list(&self.options.allow) {
                Ok(keys) => keys,
                Err(e) => {
                    (self.log)(&format!("allow list unreadable, admitting nobody: {e}"));
                    HashSet::new()
                }
            };
            let gone: Vec<Closer> = {
                let mut s = self.lock();
                s.waiting.retain(|k, _| now.contains(k));
                s.live
                    .iter()
                    .filter(|(k, _)| !now.contains(*k))
                    .flat_map(|(_, v)| v.iter().map(|(_, c)| Arc::clone(c)))
                    .collect()
            };
            *self.allowed.lock().unwrap_or_else(|e| e.into_inner()) = now;
            gone.iter().for_each(|c| c());
        }
    }

    fn handle(self: Arc<Self>, mut stream: TcpStream, ip: IpAddr) {
        let limit = self.options.timing.handshake;
        let _ = stream.set_read_timeout(Some(limit));
        let _ = stream.set_write_timeout(Some(limit));
        let done = Arc::new(AtomicBool::new(false));
        if let Ok(guard) = stream.try_clone() {
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                let t0 = Instant::now();
                while t0.elapsed() < limit && !done.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                if !done.load(Ordering::SeqCst) {
                    let _ = guard.shutdown(std::net::Shutdown::Both);
                }
            });
        }
        let allowed = |k: &[u8; 32]| self.is_allowed(k);
        let accept = Accept {
            pairing: None,
            pinned: &allowed,
        };
        let outcome = respond(
            &mut stream,
            &self.identity,
            &accept,
            &prologue("endpoint", "relay"),
        );
        done.store(true, Ordering::SeqCst);
        let (finished, _) = match outcome {
            Ok(x) => x,
            Err(e) => {
                self.record(ip, false);
                (self.log)(&format!("refused a connection from {ip}: {e}"));
                let _ = stream.shutdown(std::net::Shutdown::Both);
                return;
            }
        };
        self.record(ip, true);
        let key = finished.peer;
        let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
        let Ok(mut channel) = Channel::new(stream, finished.transport, self.options.limits) else {
            return;
        };
        let Ok(line) = channel.read_line(LINE) else {
            return;
        };
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        if line == "wait" {
            let mut s = self.lock();
            let list = s.waiting.entry(key).or_default();
            if list.len() >= MAX_WAITING {
                drop(s);
                let _ = channel.write_line("busy");
                channel.close();
                return;
            }
            let closer = channel.closer();
            list.push(Waiting { id, channel });
            s.live.entry(key).or_default().push((id, closer));
            drop(s);
            (self.log)(&format!("host {} waits", fingerprint(&key)));
        } else if let Some(host) = line.strip_prefix("to ").and_then(unhex32) {
            self.join(key, host, id, channel);
        } else {
            channel.close();
        }
    }

    fn join(self: Arc<Self>, device: [u8; 32], host: [u8; 32], id: u64, mut channel: Channel) {
        let mut other = None;
        loop {
            let mut s = self.lock();
            if s.full(&device) || s.full(&host) {
                drop(s);
                let _ = channel.write_line("busy");
                channel.close();
                return;
            }
            let next = if self.is_allowed(&host) {
                s.waiting.get_mut(&host).and_then(Vec::pop)
            } else {
                None
            };
            drop(s);
            let Some(mut w) = next else { break };
            if w.channel.write_line("go").is_ok() {
                other = Some(w);
                break;
            }
            self.forget(&host, w.id);
        }
        let Some(w) = other else {
            let _ = channel.write_line("none");
            channel.close();
            return;
        };
        if channel.write_line("go").is_err() {
            w.channel.close();
            self.forget(&host, w.id);
            return;
        }
        {
            let mut s = self.lock();
            *s.joined.entry(device).or_default() += 1;
            *s.joined.entry(host).or_default() += 1;
            s.live
                .entry(device)
                .or_default()
                .push((id, channel.closer()));
        }
        (self.log)(&format!(
            "joined device {} with host {}",
            fingerprint(&device),
            fingerprint(&host)
        ));
        let a = channel.into_transport();
        let b = w.channel.into_transport();
        let close: Closer = {
            let (ca, cb) = (Arc::clone(&a.closer), Arc::clone(&b.closer));
            Arc::new(move || {
                ca();
                cb();
            })
        };
        let tap = self.options.tap.clone();
        let (c1, c2) = (Arc::clone(&close), Arc::clone(&close));
        let (tap1, tap2) = (tap.clone(), tap);
        let up = std::thread::spawn(move || copy(a.reader, b.writer, tap1.as_deref(), &*c1));
        copy(b.reader, a.writer, tap2.as_deref(), &*c2);
        let _ = up.join();
        let mut s = self.lock();
        for k in [device, host] {
            if let Some(n) = s.joined.get_mut(&k) {
                *n = n.saturating_sub(1);
            }
        }
        drop(s);
        self.forget(&device, id);
        self.forget(&host, w.id);
    }

    fn forget(&self, key: &[u8; 32], id: u64) {
        let mut s = self.lock();
        if let Some(v) = s.live.get_mut(key) {
            v.retain(|(i, _)| *i != id);
            if v.is_empty() {
                s.live.remove(key);
            }
        }
        if let Some(v) = s.waiting.get_mut(key) {
            v.retain(|w| w.id != id);
        }
    }
}

/// Copies bytes from one hop to the other until either ends, then ends both.
fn copy(
    mut from: Box<dyn Read + Send>,
    mut to: Box<dyn Write + Send>,
    tap: Option<&Tap>,
    close: &(dyn Fn() + Send + Sync),
) {
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if let Some(tap) = tap {
            tap(&mut buf[..n]);
        }
        if to.write_all(&buf[..n]).is_err() {
            break;
        }
    }
    close();
}
