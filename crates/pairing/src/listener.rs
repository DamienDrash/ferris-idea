//! The listener of `ferris-idea serve --pair` (`SPEC-0321` behaviours 13–14, 17–19, 21): nothing but
//! the two hybrid handshakes, a pairing window for one device, rate limits per address, and
//! revocation that reaches live sessions within a second.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_session::{Grants, Peer, Right, WorkspaceSet};
use zeroize::Zeroizing;

use crate::channel::{Channel, Limits, Pipe};
use crate::client::{NOT_STORED, STORED};
use crate::code;
use crate::keys::{Device, KeyError, Store, WorkspaceGrant};
use crate::noise::{
    Finished, HandshakeError, Identity, Kind, fingerprint, pairing_key, prologue, respond_claiming,
    sas,
};
use crate::relay::{RelayRoute, host_wait};

/// The time and rate limits of `ADR-0025` §8, adjustable for tests.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// A handshake completes within this time (10 s).
    pub handshake: Duration,
    /// A pairing window lasts this long (5 minutes).
    pub pairing_window: Duration,
    /// Attempts per address and minute (10).
    pub attempts_per_minute: u32,
    /// First wait after a failure (1 s), doubling to `backoff_cap`.
    pub backoff: Duration,
    /// Longest wait after failures (5 minutes).
    pub backoff_cap: Duration,
    /// Revocation check period (250 ms).
    pub poll: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(10),
            pairing_window: Duration::from_secs(300),
            attempts_per_minute: 10,
            backoff: Duration::from_secs(1),
            backoff_cap: Duration::from_secs(300),
            poll: Duration::from_millis(250),
        }
    }
}

/// The user at the console of `serve --pair`.
pub trait Console: Send + Sync {
    /// Shows one line.
    fn show(&self, line: &str);
    /// Asks whether the digits match; `false` declines.
    fn confirm(&self, device: &str, fingerprint: &str, digits: &str) -> bool;
    /// The rights for the new device (`view` is always among them).
    fn rights(&self, device: &str, offered: &[Right]) -> Vec<Right>;
    /// The rights, or `None` when the user cancels: nothing is stored and the device is told
    /// `not-stored` (`SPEC-0376` behaviour 7). A console that cannot cancel answers [`Self::rights`].
    fn rights_or_cancel(&self, device: &str, offered: &[Right]) -> Option<Vec<Right>> {
        Some(self.rights(device, offered))
    }
    /// The workspaces the new device may open, from the ids of a set of several (`SPEC-0364`
    /// behaviour 13); none unless the user names them.
    fn workspaces(&self, _device: &str, _offered: &[String]) -> Vec<String> {
        Vec::new()
    }
    /// Shows a QR pairing link (`SPEC-0324` behaviour 3).
    fn pairing_link(&self, link: &str) {
        self.show(&format!("Pairing link: {link}"));
    }
    /// After a stop another program still holds `addr` (`SPEC-0376` behaviour 12a).
    fn address_held(&self, addr: SocketAddr) {
        self.show(&format!(
            "warning: another program still holds {addr}; Ferris IDEA answers nobody there, and \
             the address is free once that program ends"
        ));
    }
}

/// How the listener runs.
pub struct ListenOptions {
    /// Address to bind.
    pub addr: SocketAddr,
    /// A non-loopback address was explicitly allowed.
    pub allow_network: bool,
    /// Open a pairing window even though devices are paired.
    pub new_device: bool,
    /// Pair with a QR link and a 256-bit secret instead of the short code (`SPEC-0324`).
    pub qr: bool,
    /// Limits.
    pub timing: Timing,
    /// Channel limits.
    pub limits: Limits,
}

/// Why the listener could not start.
#[derive(Debug, thiserror::Error)]
pub enum ListenError {
    /// A non-loopback address without `--allow-network`.
    #[error(
        "{0} is not a loopback address; pass --allow-network as well to listen on the network. \
         The channel is encrypted and only paired devices can use it, but the host is then \
         reachable from other machines."
    )]
    NotLoopback(SocketAddr),
    /// The address cannot be bound.
    #[error("cannot listen on {0}: {1}")]
    Bind(SocketAddr, String),
    /// The key store refused.
    #[error(transparent)]
    Keys(#[from] KeyError),
}

type Closer = Arc<dyn Fn() + Send + Sync>;

/// Waiting hops the host keeps at a relay (`SPEC-0324` behaviour 7g).
const RELAY_WAITING: usize = 2;

/// Where a connection came from, for the rate limit: an address, or a relay as one source
/// (`SPEC-0324` behaviour 7g).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Ip(IpAddr),
    Relay,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ip(ip) => write!(f, "{ip}"),
            Self::Relay => f.write_str("the relay"),
        }
    }
}

struct Rate {
    start: Instant,
    count: u32,
    failures: u32,
    until: Option<Instant>,
}

struct PairingWindow {
    key: Zeroizing<[u8; 32]>,
    deadline: Instant,
    failures: u32,
    busy: bool,
}

struct Inner {
    backend: WorkspaceSet,
    store: Store,
    identity: Identity,
    console: Arc<dyn Console>,
    addr: SocketAddr,
    timing: Timing,
    limits: Limits,
    rates: Mutex<HashMap<Source, Rate>>,
    pairing: Mutex<Option<PairingWindow>>,
    live: Mutex<HashMap<String, Vec<(u64, Closer)>>>,
    /// The waiting hops at a relay, each slot ended when the listener stops.
    relay_hops: Mutex<Vec<Arc<Mutex<Option<Closer>>>>>,
    /// The attached relay and what happened there (`SPEC-0324` v7 behaviour 7i).
    relay: Mutex<Option<RelayStatus>>,
    next_conn: AtomicU64,
    stop: AtomicBool,
    /// Set once the accept loop has ended and its socket is closed, so a stop returns only when
    /// nothing listens on the address any more.
    accept_ended: (Mutex<bool>, Condvar),
}

/// How long a stop waits for the accept loop to close its socket, and for its last copy to go.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// The relay a listener is attached to, for its status (`SPEC-0324` v7 behaviour 7i). Holds no key,
/// code or device name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayStatus {
    /// `host:port` of the relay.
    pub address: String,
    /// The fingerprint of the relay's key.
    pub key_fingerprint: String,
    /// Hops waiting at the relay now.
    pub waiting: usize,
    /// Sessions joined through the relay since the attachment.
    pub joined: u64,
    /// The last failure of a hop, cleared by the next join.
    pub last_error: Option<String>,
}

/// A running listener.
pub struct Running {
    inner: Arc<Inner>,
    /// The address it listens on.
    pub addr: SocketAddr,
}

impl Running {
    /// Stops accepting.
    pub fn stop(&self) {
        self.inner.shut_down("stopped");
    }

    /// Stops accepting and ends every device session with `why` in the audit log, such as
    /// `window-closed` (`SPEC-0376` behaviour 12).
    pub fn stop_because(&self, why: &str) {
        self.inner.shut_down(why);
    }

    /// Whether the listener has ended (remote access was switched off).
    pub fn stopped(&self) -> bool {
        self.inner.stop.load(Ordering::SeqCst)
    }

    /// Whether a pairing window is open.
    pub fn pairing_open(&self) -> bool {
        let g = self.inner.pairing.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref().is_some_and(|p| p.deadline > Instant::now())
    }

    /// The attached relay's status, `None` without one (`SPEC-0324` v7 behaviour 7i).
    pub fn relay_status(&self) -> Option<RelayStatus> {
        let mut status = self
            .inner
            .relay
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()?;
        status.waiting = self
            .inner
            .relay_hops
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|slot| slot.lock().unwrap_or_else(|e| e.into_inner()).is_some())
            .count();
        Some(status)
    }

    /// Also accepts connections through the relay at `route` (`SPEC-0324` behaviour 7g): keeps two
    /// waiting hops there and opens a new one for each that is joined; after a failure it waits
    /// 1 s, doubling to 5 minutes. Nothing new listens. Joined connections go through the same
    /// handshakes, pairing window, rights and revocation as any other.
    pub fn attach_relay(&self, route: RelayRoute) {
        self.inner.console.show(&format!(
            "accepting paired devices through the relay {} as well",
            route.address
        ));
        *self.inner.relay.lock().unwrap_or_else(|e| e.into_inner()) = Some(RelayStatus {
            address: route.address.clone(),
            key_fingerprint: fingerprint(&route.key),
            waiting: 0,
            joined: 0,
            last_error: None,
        });
        for _ in 0..RELAY_WAITING {
            let slot = Arc::new(Mutex::new(None));
            self.inner
                .relay_hops
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Arc::clone(&slot));
            let (inner, route) = (Arc::clone(&self.inner), route.clone());
            std::thread::spawn(move || inner.relay_worker(&route, &slot));
        }
    }
}

fn is_loopback(a: &SocketAddr) -> bool {
    a.ip().is_loopback()
}

/// Starts the listener; returns once it is bound. The short code is only ever shown on `console`.
pub fn listen(
    options: ListenOptions,
    store: Store,
    backend: impl Into<WorkspaceSet>,
    console: Arc<dyn Console>,
) -> Result<Running, ListenError> {
    let backend = backend.into();
    if !is_loopback(&options.addr) && !options.allow_network {
        return Err(ListenError::NotLoopback(options.addr));
    }
    let identity = store.identity()?;
    let devices = store.devices()?;
    // An explicit start switches remote access on again (`SPEC-0324` behaviour 11).
    store.set_access_off(false)?;
    let listener = TcpListener::bind(options.addr)
        .map_err(|e| ListenError::Bind(options.addr, e.to_string()))?;
    let addr = listener
        .local_addr()
        .map_err(|e| ListenError::Bind(options.addr, e.to_string()))?;
    console.show(&format!(
        "ferris-idea serve: listening on {addr}; only paired devices can connect"
    ));
    if !is_loopback(&addr) {
        console.show("warning: this listener is reachable from other machines on the network");
    }
    console.show(&format!(
        "key fingerprint {} ({})",
        fingerprint(&identity.public),
        store.describe()
    ));
    let mut pairing = None;
    if devices.is_empty() || options.new_device {
        let random = || ListenError::Bind(addr, "no random source for a pairing code".to_owned());
        let minutes = options.timing.pairing_window.as_secs() / 60;
        let shown = if options.qr {
            let secret = code::secret().ok_or_else(random)?;
            let link = code::format_link(&addr.to_string(), &identity.public, &secret);
            console.show(&format!(
                "Pair a device within {minutes} minutes: scan the QR image or use this link once"
            ));
            console.pairing_link(&link);
            secret
        } else {
            let shown = code::generate().ok_or_else(random)?;
            console.show(&format!(
                "Pair a device within {minutes} minutes: enter address {addr} and code {shown} in the window"
            ));
            shown
        };
        pairing = Some(PairingWindow {
            key: pairing_key(&shown),
            deadline: Instant::now() + options.timing.pairing_window,
            failures: 0,
            busy: false,
        });
    }
    let inner = Arc::new(Inner {
        backend,
        store,
        identity,
        console,
        addr,
        timing: options.timing,
        limits: options.limits,
        rates: Mutex::new(HashMap::new()),
        pairing: Mutex::new(pairing),
        live: Mutex::new(HashMap::new()),
        relay_hops: Mutex::new(Vec::new()),
        relay: Mutex::new(None),
        next_conn: AtomicU64::new(0),
        stop: AtomicBool::new(false),
        accept_ended: (Mutex::new(false), Condvar::new()),
    });
    {
        let inner = Arc::clone(&inner);
        std::thread::spawn(move || accept_loop(listener, inner));
    }
    {
        let inner = Arc::clone(&inner);
        std::thread::spawn(move || revocation_loop(inner));
    }
    Ok(Running { inner, addr })
}

fn accept_loop(listener: TcpListener, inner: Arc<Inner>) {
    accept_until_stopped(&listener, &inner);
    turn_off(&listener);
    drop(listener);
    // The socket is closed now; a stop waiting for it goes on.
    let (ended, cv) = &inner.accept_ended;
    *ended.lock().unwrap_or_else(|e| e.into_inner()) = true;
    cv.notify_all();
}

/// Ends listening on the socket itself and not only on this descriptor. A process that is just
/// starting has a copy of every descriptor until its `exec`, whatever `FD_CLOEXEC` says, and a
/// closed listener goes on listening through that copy.
fn turn_off(listener: &TcpListener) {
    #[cfg(all(unix, not(target_vendor = "apple")))]
    {
        use std::os::fd::AsRawFd;
        let both = nix::sys::socket::Shutdown::Both;
        let _ = nix::sys::socket::shutdown(listener.as_raw_fd(), both);
    }
    // macOS refuses `shutdown` on a listening socket: there the stop waits for the last copy
    // (`refuses_connections`). Windows hands no socket to a child.
    #[cfg(not(all(unix, not(target_vendor = "apple"))))]
    let _ = listener;
}

/// Whether nothing listens on `addr` any more, asked until it is so or `CLOSE_WAIT` has passed.
/// A copy in a starting process goes with its `exec`, within milliseconds.
#[cfg(target_vendor = "apple")]
fn refuses_connections(addr: &SocketAddr) -> bool {
    use std::io::ErrorKind::{ConnectionReset, TimedOut};
    let end = Instant::now() + CLOSE_WAIT;
    loop {
        match TcpStream::connect_timeout(addr, Duration::from_millis(200)) {
            // Accepted into the copy's queue, or that queue is full.
            Ok(_) => {}
            Err(e) if matches!(e.kind(), TimedOut | ConnectionReset) => {}
            Err(_) => return true,
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// `turn_off` has ended every copy of the socket.
#[cfg(not(target_vendor = "apple"))]
fn refuses_connections(_: &SocketAddr) -> bool {
    true
}

fn accept_until_stopped(listener: &TcpListener, inner: &Arc<Inner>) {
    for conn in listener.incoming() {
        if inner.stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = conn else { continue };
        let Ok(peer) = stream.peer_addr() else {
            continue;
        };
        if !inner.admit(Source::Ip(peer.ip())) {
            // Refused without a byte (`SPEC-0321` behaviour 21).
            continue;
        }
        let inner = Arc::clone(inner);
        std::thread::spawn(move || {
            let limit = inner.timing.handshake;
            let _ = stream.set_write_timeout(Some(limit));
            inner.handle(stream, Source::Ip(peer.ip()), |s: &TcpStream| {
                let _ = s.set_write_timeout(Some(Duration::from_secs(60)));
            });
        });
    }
}

fn revocation_loop(inner: Arc<Inner>) {
    let mut announced = HashSet::new();
    while !inner.stop.load(Ordering::SeqCst) {
        std::thread::sleep(inner.timing.poll);
        if inner.store.access_off().unwrap_or(false) {
            inner.shut_down("access-off");
            return;
        }
        inner.apply_rights();
        let Ok(revoked) = inner.store.revoked() else {
            continue;
        };
        let live: Vec<(String, Vec<Closer>)> = {
            let map = inner.live.lock().unwrap_or_else(|e| e.into_inner());
            map.iter()
                .filter(|(fp, _)| revoked.contains(*fp))
                .map(|(fp, conns)| {
                    (
                        fp.clone(),
                        conns.iter().map(|(_, c)| Arc::clone(c)).collect(),
                    )
                })
                .collect()
        };
        for (fp, conns) in live {
            for close in conns {
                close();
            }
            inner.backend.end_sessions_of(&peer_name_prefix(&fp));
            if announced.insert(fp.clone()) {
                // Through the server's sealed audit log when it has one (`SPEC-0385` behaviour 52).
                inner
                    .backend
                    .audit_event("device.revoked", Some(&fp), "sessions_ended");
                inner
                    .backend
                    .post_notice("device", &format!("Device revoked: {fp}"), None);
            }
        }
    }
}

/// The workspaces a device may open, from its record (`SPEC-0364` behaviours 11, 12).
fn grants_of(device: &Device) -> Grants {
    match &device.workspaces {
        None => Grants::Legacy,
        Some(list) => Grants::Only(
            list.iter()
                .map(|g| {
                    let rights = Right::ALL
                        .iter()
                        .copied()
                        .filter(|r| g.rights.iter().any(|n| n == r.name()))
                        .collect();
                    (std::path::PathBuf::from(&g.folder), rights)
                })
                .collect(),
        ),
    }
}

fn peer_name_prefix(fp: &str) -> String {
    format!("device:{fp}")
}

impl Inner {
    /// Stops accepting and closes every session of a device (`SPEC-0324` behaviour 11).
    fn shut_down(&self, why: &str) {
        if self.stop.swap(true, Ordering::SeqCst) {
            return;
        }
        let conns: Vec<Closer> = {
            let map = self.live.lock().unwrap_or_else(|e| e.into_inner());
            map.values()
                .flat_map(|v| v.iter().map(|(_, c)| Arc::clone(c)))
                .collect()
        };
        conns.iter().for_each(|close| close());
        let hops: Vec<Closer> = self
            .relay_hops
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter_map(|slot| slot.lock().unwrap_or_else(|e| e.into_inner()).clone())
            .collect();
        hops.iter().for_each(|close| close());
        self.backend.end_sessions_why("device:", why);
        let _ = TcpStream::connect_timeout(&self.wake_address(), Duration::from_secs(1));
        // The accept loop closes the socket when it wakes; return only once it has, so that
        // nothing listens on the address after a stop (`SPEC-0376` behaviour 12).
        let (ended, cv) = &self.accept_ended;
        let guard = ended.lock().unwrap_or_else(|e| e.into_inner());
        let _ = cv.wait_timeout_while(guard, CLOSE_WAIT, |ended| !*ended);
        self.console.show(&format!("remote access closed: {why}"));
        if !refuses_connections(&self.wake_address()) {
            self.console.address_held(self.addr);
        }
    }

    /// One waiting hop at a relay, renewed until the listener stops (`SPEC-0324` behaviour 7g).
    fn relay_worker(self: Arc<Self>, route: &RelayRoute, slot: &Mutex<Option<Closer>>) {
        let mut wait = self.timing.backoff;
        while !self.stop.load(Ordering::SeqCst) {
            let keep = |c: Closer| *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
            let joined = host_wait(route, &self.identity, &keep);
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if self.stop.load(Ordering::SeqCst) {
                if let Ok(pipe) = joined {
                    pipe.shut();
                }
                return;
            }
            match joined {
                Ok(pipe) => {
                    wait = self.timing.backoff;
                    self.relay_event(None);
                    if !self.admit(Source::Relay) {
                        pipe.shut();
                        continue;
                    }
                    let inner = Arc::clone(&self);
                    std::thread::spawn(move || inner.handle(pipe, Source::Relay, |_| {}));
                }
                Err(e) => {
                    self.relay_event(Some(e.to_string()));
                    self.console
                        .show(&format!("relay: {e}; trying again in {} s", wait.as_secs()));
                    let until = Instant::now() + wait;
                    while Instant::now() < until && !self.stop.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    wait = wait.saturating_mul(2).min(self.timing.backoff_cap);
                }
            }
        }
    }

    /// A join (`None`) or a failure at the relay, for [`Running::relay_status`].
    fn relay_event(&self, failure: Option<String>) {
        if let Some(s) = self
            .relay
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            if failure.is_none() {
                s.joined += 1;
            }
            s.last_error = failure;
        }
    }

    /// An address that reaches the accept loop, also for a wildcard bind.
    fn wake_address(&self) -> SocketAddr {
        let mut a = self.addr;
        if a.ip().is_unspecified() {
            a.set_ip(IpAddr::from([127, 0, 0, 1]));
        }
        a
    }

    /// Applies a changed rights list to the live sessions (`SPEC-0324` behaviour 8).
    fn apply_rights(&self) {
        let Ok(devices) = self.store.devices() else {
            return;
        };
        for d in devices {
            let rights: Vec<Right> = Right::ALL
                .iter()
                .copied()
                .filter(|r| d.rights.iter().any(|n| n == r.name()))
                .collect();
            // An ended session closes its own connection; with several workspaces the device's
            // other connections stay, they belong to sessions of other workspaces (`SPEC-0364`).
            if self
                .backend
                .apply_device(&peer_name_prefix(&d.fingerprint), &rights, &grants_of(&d))
                && self.backend.workspaces().len() == 1
            {
                let closers: Vec<Closer> = self
                    .live
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(&d.fingerprint)
                    .map(|v| v.iter().map(|(_, c)| Arc::clone(c)).collect())
                    .unwrap_or_default();
                closers.iter().for_each(|close| close());
            }
        }
    }

    /// The grants a device paired now gets (`SPEC-0364` behaviour 13): the one workspace of a set
    /// of one, the named ones of a set of several.
    fn pairing_grants(&self, device: &str) -> Option<Vec<WorkspaceGrant>> {
        let all = self.backend.workspaces();
        // The grant does not narrow the device's rights; `--grant-workspace` can narrow it later.
        let every: Vec<String> = Right::ALL.iter().map(|r| r.name().to_owned()).collect();
        let grant = |root: &std::path::Path| WorkspaceGrant {
            folder: root.display().to_string(),
            rights: every.clone(),
        };
        if let [only] = all.as_slice() {
            return only.root.as_deref().map(|r| vec![grant(r)]);
        }
        let offered: Vec<String> = all.iter().map(|w| w.id.clone()).collect();
        let chosen = self.console.workspaces(device, &offered);
        let grants: Vec<WorkspaceGrant> = all
            .iter()
            .filter(|w| chosen.contains(&w.id))
            .filter_map(|w| w.root.as_deref().map(grant))
            .collect();
        let names: Vec<&str> = all
            .iter()
            .filter(|w| chosen.contains(&w.id))
            .map(|w| w.id.as_str())
            .collect();
        self.console.show(&if names.is_empty() {
            format!(
                "{device} may open no workspace yet; grant one with \
                 ferris-idea serve --grant-workspace <fingerprint> <folder> <rights>"
            )
        } else {
            format!("{device} may open the workspaces {}", names.join(", "))
        });
        Some(grants)
    }

    fn admit(&self, ip: Source) -> bool {
        let mut rates = self.rates.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let r = rates.entry(ip).or_insert(Rate {
            start: now,
            count: 0,
            failures: 0,
            until: None,
        });
        if r.until.is_some_and(|u| u > now) {
            return false;
        }
        if now.duration_since(r.start) >= Duration::from_secs(60) {
            r.start = now;
            r.count = 0;
        }
        r.count += 1;
        r.count <= self.timing.attempts_per_minute
    }

    fn record(&self, ip: Source, ok: bool) {
        let mut rates = self.rates.lock().unwrap_or_else(|e| e.into_inner());
        let Some(r) = rates.get_mut(&ip) else {
            return;
        };
        if ok {
            r.failures = 0;
            r.until = None;
            return;
        }
        r.failures += 1;
        let factor = 1u32 << r.failures.saturating_sub(1).min(16);
        let wait = self
            .timing
            .backoff
            .saturating_mul(factor)
            .min(self.timing.backoff_cap);
        r.until = Some(Instant::now() + wait);
    }

    /// Takes the pairing key if a window is open and free; marks it busy.
    fn claim_pairing(&self) -> Option<Zeroizing<[u8; 32]>> {
        let mut g = self.pairing.lock().unwrap_or_else(|e| e.into_inner());
        let window = g.as_mut()?;
        if window.deadline <= Instant::now() {
            *g = None;
            return None;
        }
        if window.busy {
            return None;
        }
        window.busy = true;
        Some(window.key.clone())
    }

    fn pairing_failed(&self) {
        let mut g = self.pairing.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(w) = g.as_mut() {
            w.busy = false;
            w.failures += 1;
            if w.failures >= 3 {
                *g = None;
                drop(g);
                self.console
                    .show("pairing window closed after three failed attempts");
            }
        }
    }

    fn release_pairing(&self) {
        let mut g = self.pairing.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(w) = g.as_mut() {
            w.busy = false;
        }
    }

    fn close_pairing(&self) {
        *self.pairing.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Runs the handshake over a TCP connection or a joined relay pipe, then the pairing or the
    /// session; `after` adjusts the pipe once the handshake is done.
    fn handle<P: Pipe>(self: Arc<Self>, mut stream: P, ip: Source, after: impl FnOnce(&P)) {
        let _ = stream.limit_reads(self.timing.handshake);
        // A stalled peer cannot hold the connection past the limit as a whole.
        let deadline_guard = stream.duplicate().ok();
        let done = Arc::new(AtomicBool::new(false));
        if let Some(guard) = deadline_guard {
            let (done, limit) = (Arc::clone(&done), self.timing.handshake);
            std::thread::spawn(move || {
                let t0 = Instant::now();
                while t0.elapsed() < limit {
                    if done.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if !done.load(Ordering::SeqCst) {
                    guard.shut();
                }
            });
        }
        // The pairing window is claimed only for a message 1 that could be a pairing, so a silent
        // connection or a paired device does not hold it (`SPEC-0321` behaviour 17).
        let claimed = AtomicBool::new(false);
        let claim = || {
            let key = self.claim_pairing();
            claimed.store(key.is_some(), Ordering::SeqCst);
            key
        };
        let store = &self.store;
        let pinned = |p: &[u8; 32]| matches!(store.device_for(p), Ok(Some(_)));
        let outcome = respond_claiming(
            &mut stream,
            &self.identity,
            &claim,
            &pinned,
            &prologue("window", "serve"),
        );
        done.store(true, Ordering::SeqCst);
        let claimed = claimed.load(Ordering::SeqCst);
        let (finished, kind) = match outcome {
            Ok(x) => x,
            Err(e) => {
                if claimed {
                    match e {
                        HandshakeError::Noise => self.pairing_failed(),
                        _ => self.release_pairing(),
                    }
                }
                self.record(ip, false);
                self.console
                    .show(&format!("refused a connection from {ip}: {e}"));
                stream.shut();
                return;
            }
        };
        // A later connection must not leave the pairing window claimed.
        if kind == Kind::Known && claimed {
            self.release_pairing();
        }
        self.record(ip, true);
        after(&stream);
        match kind {
            Kind::Pair => self.run_pairing(stream, finished),
            Kind::Known => self.run_session(stream, finished),
        }
    }

    fn run_pairing<P: Pipe>(&self, stream: P, done: Finished) {
        let fp = fingerprint(&done.peer);
        let digits = sas(&done.hash, &self.identity.public, &done.peer, &done.device);
        // The code has been used: from here on the pairing window closes however the
        // confirmation ends without storing (`SPEC-0321` v5 behaviour 17).
        let mut channel = match Channel::new(stream, done.transport, self.limits) {
            Ok(c) => c,
            Err(_) => {
                self.close_pairing();
                self.console
                    .show("the connection ended during pairing; nothing was stored");
                return;
            }
        };
        let confirmed = self.console.confirm(&done.device, &fp, &digits);
        if !confirmed {
            let _ = channel.write_line("no");
            channel.close();
            self.close_pairing();
            self.console.show("pairing declined; nothing was stored");
            return;
        }
        // The window may have declined and closed already: its `no` is still read when this
        // `ok` can no longer be sent.
        let sent = channel.write_line("ok");
        let reply = channel.read_line(32);
        self.close_pairing();
        match (reply, sent) {
            (Ok(reply), Ok(())) if reply == "ok" => {}
            (Ok(reply), _) if reply != "ok" => {
                channel.close();
                self.console
                    .show("the window declined the pairing; nothing was stored");
                return;
            }
            _ => {
                channel.close();
                self.console
                    .show("the connection ended during pairing; nothing was stored");
                return;
            }
        }
        let Some(rights) = self.console.rights_or_cancel(&done.device, &Right::ALL) else {
            let _ = channel.write_line(NOT_STORED);
            channel.close();
            self.console
                .show("pairing cancelled at the rights; nothing was stored");
            return;
        };
        let rights: Vec<String> = rights.iter().map(|r| r.name().to_owned()).collect();
        // The window pins this host only on `stored`, sent once the device and its rights are
        // durably stored, so a connection made right after pairing is accepted (`SPEC-0321`
        // behaviour 17).
        let workspaces = self.pairing_grants(&done.device);
        match self
            .store
            .add_device_with(&done.peer, &done.device, &rights, workspaces)
        {
            Ok(()) => {
                self.backend.audit_event(
                    "device.pair",
                    Some(&format!("{fp} {} rights {}", done.device, rights.join(","))),
                    "ok",
                );
                let told = channel.write_line(STORED).is_ok();
                channel.close();
                self.console.show(&format!(
                    "paired {} ({fp}) with rights: {}",
                    done.device,
                    rights.join(", ")
                ));
                if !told {
                    self.console.show(
                        "the window left before it was told that the device is stored; it has \
                         not pinned this host and must pair again",
                    );
                }
                self.backend.post_notice(
                    "device",
                    &format!("Device paired: {}", done.device),
                    None,
                );
            }
            Err(e) => {
                let _ = channel.write_line(NOT_STORED);
                channel.close();
                self.console.show(&format!("pairing failed: {e}"));
            }
        }
    }

    fn run_session<P: Pipe>(&self, stream: P, done: Finished) {
        let fp = fingerprint(&done.peer);
        let Ok(Some(device)) = self.store.device_for(&done.peer) else {
            return;
        };
        let rights: Vec<Right> = Right::ALL
            .iter()
            .copied()
            .filter(|r| device.rights.iter().any(|n| n == r.name()))
            .collect();
        let channel = match Channel::new(stream, done.transport, self.limits) {
            Ok(c) => c,
            Err(_) => return,
        };
        // Shown in the window's device list (SPEC-0376 behaviour 11); a failure only leaves it
        // out of date.
        let _ = self.store.mark_seen(&fp);
        let closer = channel.closer();
        let id = self.next_conn.fetch_add(1, Ordering::SeqCst);
        self.live
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(fp.clone())
            .or_default()
            .push((id, closer));
        let transport = channel.into_transport();
        let peer = Peer {
            name: format!("{}:{}", peer_name_prefix(&fp), device.name),
            rights,
        };
        self.backend
            .serve_device(transport, peer, grants_of(&device));
        let mut map = self.live.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(conns) = map.get_mut(&fp) {
            conns.retain(|(i, _)| *i != id);
            if conns.is_empty() {
                map.remove(&fp);
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// `SPEC-0376` behaviour 12, AK-4: a copy of the socket that another process kept (here a
    /// duplicate, which shares the socket in the same way) accepts nobody after the listener was
    /// turned off, and does not keep the address.
    #[cfg(not(target_vendor = "apple"))]
    #[test]
    fn a_leftover_copy_neither_accepts_nor_keeps_the_address() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let copy = listener.try_clone().unwrap();
        turn_off(&listener);
        drop(listener);
        assert!(TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err());
        assert!(copy.accept().is_err());
        assert!(TcpListener::bind(addr).is_ok());
    }

    /// `SPEC-0376` behaviour 12: macOS cannot turn a copy off, so a stop says that one is left
    /// instead of claiming that nothing listens.
    #[cfg(target_vendor = "apple")]
    #[test]
    fn a_leftover_copy_is_noticed() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let copy = listener.try_clone().unwrap();
        turn_off(&listener);
        drop(listener);
        assert!(!refuses_connections(&addr));
        drop(copy);
        assert!(refuses_connections(&addr));
    }
}
