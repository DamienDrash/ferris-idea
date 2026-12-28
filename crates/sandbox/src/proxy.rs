//! The allowlist proxy (`SPEC-0347` behaviour 9): an HTTP `CONNECT` proxy on `127.0.0.1` that
//! opens a tunnel only to a destination of the policy, never to a local or private address
//! reached through a name. The sandbox lets the process reach this port and nothing else.
//!
//! `SPEC-0387` behaviour 7: a cloud metadata address is never reached, not even through a rule that
//! names it; behaviour 2: the web IDE's egress gateway is the same proxy on the address of a
//! workspace's private network ([`AllowlistProxy::start_on`]).
//!
//! `SPEC-0347` v3.14 behaviour 10: on Linux the proxy listens on a Unix socket and on no port
//! ([`AllowlistProxy::start_on_socket`]); the sandbox's forwarder passes its loopback port on to it.

use std::io::{self, Read, Write};
use std::net::{
    IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::policy::HostRule;

/// Longest request head.
pub const MAX_HEAD: usize = 8 * 1024;
/// Time for the request head, and for connecting to the destination.
pub const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
/// Most tunnels open at once.
pub const MAX_TUNNELS: usize = 64;
/// The port of the sandbox's own loopback on which the Linux forwarder listens (`SPEC-0347` v3.14
/// behaviour 10). The network namespace is new, so nothing else can hold it.
pub const FORWARDER_PORT: u16 = 3128;
/// How the folder of a proxy's socket begins its name, and the socket in it.
#[cfg(unix)]
const FOLDER: &str = "fi-proxy-";
#[cfg(unix)]
const SOCKET: &str = "proxy.sock";
/// Most decisions kept for the summary; older ones are dropped.
const MAX_DECISIONS: usize = 1000;

/// Why a metadata address is refused (`SPEC-0387` behaviour 7); names nothing else.
pub const METADATA_REFUSED: &str =
    "a cloud metadata address is never reachable (SPEC-0387 behaviour 7)";

/// The cloud metadata addresses (`SPEC-0387` behaviour 7).
pub fn is_metadata(ip: IpAddr) -> bool {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    };
    match ip {
        IpAddr::V4(v4) => matches!(
            v4.octets(),
            [169, 254, 169, 254] | [169, 254, 170, 2] | [100, 100, 100, 200]
        ),
        IpAddr::V6(v6) => v6 == Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254),
    }
}

/// The names of cloud metadata services (`SPEC-0387` behaviour 7), lower case, with or without a
/// trailing dot.
pub fn is_metadata_name(host: &str) -> bool {
    let host = host.trim_end_matches('.');
    host.eq_ignore_ascii_case("metadata") || host.eq_ignore_ascii_case("metadata.google.internal")
}

/// What the proxy decides about a destination (`host:port` or `[v6]:port`) before it resolves a
/// name: the host and port it goes on with, or why it refuses.
pub fn check_target(target: &str, rules: &[HostRule]) -> Result<(String, u16), &'static str> {
    let (host, port) = split_target(target).ok_or("not host:port")?;
    // Before the rules: no rule reaches a metadata address (SPEC-0387 behaviour 7).
    if is_metadata_name(&host) || host.parse::<IpAddr>().is_ok_and(is_metadata) {
        return Err(METADATA_REFUSED);
    }
    if !rules.iter().any(|r| r.matches(&host, port)) {
        return Err("not in the allowlist");
    }
    Ok((host, port))
}

/// One decision of the proxy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decision {
    /// The destination as asked for (`host:port`), or the request line when it was no `CONNECT`.
    pub destination: String,
    /// Whether the tunnel was opened.
    pub allowed: bool,
    /// Why.
    pub reason: String,
}

struct Shared {
    rules: Vec<HostRule>,
    stop: AtomicBool,
    tunnels: AtomicUsize,
    decisions: Mutex<Vec<Decision>>,
}

impl Shared {
    fn record(&self, destination: &str, allowed: bool, reason: &str) {
        let mut d = self.decisions.lock().unwrap_or_else(|e| e.into_inner());
        if d.len() == MAX_DECISIONS {
            d.remove(0);
        }
        d.push(Decision {
            destination: destination.to_string(),
            allowed,
            reason: reason.to_string(),
        });
    }
}

/// A connection the proxy and the Linux forwarder carry: TCP or a Unix socket.
pub(crate) trait Stream: Read + Write + Send + Sized + 'static {
    /// Another handle of the same connection.
    fn another(&self) -> io::Result<Self>;
    /// Says that nothing more is written.
    fn end_writing(&self);
    /// The longest a read waits; `None` waits for ever.
    fn read_within(&self, limit: Option<Duration>) -> io::Result<()>;
}

macro_rules! stream {
    ($t:ty) => {
        impl Stream for $t {
            fn another(&self) -> io::Result<Self> {
                self.try_clone()
            }
            fn end_writing(&self) {
                let _ = self.shutdown(Shutdown::Write);
            }
            fn read_within(&self, limit: Option<Duration>) -> io::Result<()> {
                self.set_read_timeout(limit)
            }
        }
    };
}
stream!(TcpStream);
#[cfg(unix)]
stream!(std::os::unix::net::UnixStream);

/// A running proxy; it stops accepting when dropped.
pub struct AllowlistProxy {
    addr: SocketAddr,
    /// Its Unix socket, when it listens on one instead of `addr`.
    socket: Option<PathBuf>,
    shared: Arc<Shared>,
    accept: Option<JoinHandle<()>>,
}

impl AllowlistProxy {
    /// Starts the proxy on a free port of `127.0.0.1` for these host entries.
    pub fn start(rules: Vec<HostRule>) -> io::Result<Self> {
        Self::start_on(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), rules)
    }

    /// Starts the proxy on `addr` (port 0: a free one), the address a workspace's private network
    /// gives the egress gateway (`SPEC-0387` behaviour 2). An unspecified address (`0.0.0.0`,
    /// `::`) is refused: the gateway never listens on every interface.
    pub fn start_on(addr: SocketAddr, rules: Vec<HostRule>) -> io::Result<Self> {
        if addr.ip().is_unspecified() || addr.ip().is_multicast() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the proxy listens on one address, never on every interface",
            ));
        }
        let listener = TcpListener::bind(addr)?;
        let addr = listener.local_addr()?;
        Self::accept(addr, None, rules, move || listener.accept().map(|(c, _)| c))
    }

    /// Starts the proxy on a Unix socket of its own instead of a port (`SPEC-0347` v3.14 behaviour
    /// 10): in a new folder below the system's temporary folder that only the person can open and
    /// that goes with the proxy. Refused when that folder would lie in one of `write`, where the
    /// sandboxed process could replace it.
    #[cfg(unix)]
    pub fn start_on_socket(rules: Vec<HostRule>, write: &[PathBuf]) -> io::Result<Self> {
        let base = std::fs::canonicalize(std::env::temp_dir())?;
        if let Some(root) = write.iter().find(|w| base.starts_with(w)) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "the temporary folder {} lies in the write root {}, where the process could replace the proxy's socket",
                    base.display(),
                    root.display()
                ),
            ));
        }
        Self::start_in(&base, rules)
    }

    /// [`Self::start_on_socket`] in a new folder below `base`.
    #[cfg(unix)]
    fn start_in(base: &Path, rules: Vec<HostRule>) -> io::Result<Self> {
        let folder = new_folder(base)?;
        remove_left_over(base, &folder);
        let socket = folder.join(SOCKET);
        let started = std::os::unix::net::UnixListener::bind(&socket).and_then(|listener| {
            let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, FORWARDER_PORT));
            Self::accept(addr, Some(socket.clone()), rules, move || {
                listener.accept().map(|(c, _)| c)
            })
        });
        if started.is_err() {
            remove_socket(&socket);
        }
        started
    }

    /// The proxy over whatever `next` accepts.
    fn accept<C: Stream>(
        addr: SocketAddr,
        socket: Option<PathBuf>,
        rules: Vec<HostRule>,
        next: impl Fn() -> io::Result<C> + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            rules,
            stop: AtomicBool::new(false),
            tunnels: AtomicUsize::new(0),
            decisions: Mutex::new(Vec::new()),
        });
        let s = shared.clone();
        let accept = std::thread::Builder::new()
            .name("sandbox-proxy".into())
            .spawn(move || {
                loop {
                    let conn = next();
                    if s.stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(conn) = conn else { continue };
                    let s = s.clone();
                    let _ = std::thread::Builder::new()
                        .name("sandbox-proxy-conn".into())
                        .spawn(move || serve(conn, &s));
                }
            })?;
        Ok(Self {
            addr,
            socket,
            shared,
            accept: Some(accept),
        })
    }

    /// The port the process finds it on; with a Unix socket the forwarder's inside the sandbox.
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// The address of [`Self::port`].
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Its Unix socket, when it listens on one ([`Self::start_on_socket`]).
    pub fn socket(&self) -> Option<&Path> {
        self.socket.as_deref()
    }

    /// The decisions so far, oldest first.
    pub fn decisions(&self) -> Vec<Decision> {
        self.shared
            .decisions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The environment that points a process at the proxy.
    pub fn env(&self) -> Vec<(String, String)> {
        let url = format!("http://{}", self.addr);
        ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"]
            .iter()
            .flat_map(|k| [k.to_string(), k.to_ascii_lowercase()])
            .map(|k| (k, url.clone()))
            .collect()
    }
}

impl Drop for AllowlistProxy {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop. A socket somebody removed cannot be reached; the loop is then not
        // waited for, and nobody else can reach it either.
        let woken = match &self.socket {
            None => {
                let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
                true
            }
            #[cfg(unix)]
            Some(socket) => std::os::unix::net::UnixStream::connect(socket).is_ok(),
            #[cfg(not(unix))]
            Some(_) => false,
        };
        if let Some(t) = self.accept.take()
            && woken
        {
            let _ = t.join();
        }
        if let Some(socket) = &self.socket {
            remove_socket(socket);
        }
    }
}

/// A new folder below `base` that only the person can open; one that exists is never taken.
#[cfg(unix)]
fn new_folder(base: &Path) -> io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = base.join(format!("{FOLDER}{}-{n}", std::process::id()));
        match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
            Ok(()) => return Ok(folder),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 10_000 => {}
            Err(e) => return Err(e),
        }
    }
}

/// Removes the folders below `base` that a crash left (`SPEC-0347` v3.15 behaviour 10): only real
/// folders of the owner of `new`, older than a minute (a younger one may not listen yet), whose
/// socket is absent or answers nobody.
#[cfg(unix)]
fn remove_left_over(base: &Path, new: &Path) {
    use std::os::unix::fs::MetadataExt;
    let (Ok(owner), Ok(entries)) = (std::fs::symlink_metadata(new), std::fs::read_dir(base)) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry.metadata().is_ok_and(|m| {
            m.is_dir()
                && m.uid() == owner.uid()
                && m.modified()
                    .is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(60)))
        });
        if !old || !entry.file_name().to_string_lossy().starts_with(FOLDER) {
            continue;
        }
        let socket = entry.path().join(SOCKET);
        if std::os::unix::net::UnixStream::connect(&socket).is_err_and(|e| {
            matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            )
        }) {
            remove_socket(&socket);
        }
    }
}

/// Removes the proxy's socket and its folder, nothing else in it.
fn remove_socket(socket: &Path) {
    let _ = std::fs::remove_file(socket);
    if let Some(folder) = socket.parent() {
        let _ = std::fs::remove_dir(folder);
    }
}

/// Answers one client connection.
fn serve<C: Stream>(mut client: C, shared: &Shared) {
    let (head, rest) = match read_head(&mut client) {
        Ok(h) => h,
        Err(reason) => {
            shared.record("", false, &reason);
            let _ = client.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
            return;
        }
    };
    let line = head.lines().next().unwrap_or_default().to_string();
    let mut words = line.split_whitespace();
    let (method, target) = (
        words.next().unwrap_or_default(),
        words.next().unwrap_or_default(),
    );
    if method != "CONNECT" {
        shared.record(&line, false, "only CONNECT is served");
        let _ = client.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nConnection: close\r\n\r\n");
        return;
    }
    let refuse = |client: &mut C, reason: &str| {
        shared.record(target, false, reason);
        let _ = client.write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
    };
    let (host, port) = match check_target(target, &shared.rules) {
        Ok(t) => t,
        Err(reason) => return refuse(&mut client, reason),
    };
    let addrs: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        // An address is reached only because it is itself an entry (`HostRule::matches`).
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => match (host.as_str(), port).to_socket_addrs() {
            Ok(a) => a.collect(),
            Err(e) => return refuse(&mut client, &format!("cannot be resolved: {e}")),
        },
    };
    if addrs.iter().any(|a| is_metadata(a.ip())) {
        return refuse(&mut client, METADATA_REFUSED);
    }
    if host.parse::<IpAddr>().is_err()
        && let Some(local) = addrs.iter().find(|a| local_or_private(a.ip()))
    {
        return refuse(
            &mut client,
            &format!("resolves to the local or private address {}", local.ip()),
        );
    }
    if shared.tunnels.fetch_add(1, Ordering::SeqCst) >= MAX_TUNNELS {
        shared.tunnels.fetch_sub(1, Ordering::SeqCst);
        shared.record(target, false, "too many tunnels");
        let _ = client.write_all(b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n");
        return;
    }
    let upstream = addrs
        .iter()
        .find_map(|a| TcpStream::connect_timeout(a, HEAD_TIMEOUT).ok());
    let Some(mut upstream) = upstream else {
        shared.tunnels.fetch_sub(1, Ordering::SeqCst);
        shared.record(target, false, "cannot connect");
        let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n");
        return;
    };
    shared.record(target, true, "in the allowlist");
    let opened = client
        .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
        .and_then(|()| upstream.write_all(&rest))
        .and_then(|()| client.read_within(None));
    if opened.is_ok() {
        tunnel(client, upstream);
    }
    shared.tunnels.fetch_sub(1, Ordering::SeqCst);
}

/// Reads the request head within [`HEAD_TIMEOUT`] and [`MAX_HEAD`]; answers it and the bytes
/// that came after it.
fn read_head(client: &mut impl Stream) -> Result<(String, Vec<u8>), String> {
    let deadline = Instant::now() + HEAD_TIMEOUT;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..end]).into_owned();
            return Ok((head, buf[end + 4..].to_vec()));
        }
        if buf.len() > MAX_HEAD {
            return Err("request head too long".into());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("request head too slow".into());
        }
        client.read_within(Some(left)).map_err(|e| e.to_string())?;
        match client.read(&mut chunk) {
            Ok(0) => return Err("closed before the request head ended".into()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(format!("reading the request head: {e}")),
        }
    }
}

/// `host:port` or `[v6]:port`; the host in lower case without brackets.
fn split_target(target: &str) -> Option<(String, u16)> {
    let (host, port) = if let Some(rest) = target.strip_prefix('[') {
        let (h, p) = rest.split_once("]:")?;
        (h, p)
    } else {
        target.rsplit_once(':')?
    };
    let port: u16 = port.parse().ok().filter(|p| *p != 0)?;
    if host.is_empty() {
        return None;
    }
    Some((host.to_ascii_lowercase(), port))
}

/// Addresses a name must not lead to (behaviour 9).
pub fn local_or_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_local(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return v4_local(v4);
            }
            let first = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (first & 0xfe00) == 0xfc00
                || (first & 0xffc0) == 0xfe80
                || v6 == Ipv6Addr::LOCALHOST
        }
    }
}

fn v4_local(v4: Ipv4Addr) -> bool {
    let [a, b, ..] = v4.octets();
    v4.is_loopback()
        || v4.is_unspecified()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_multicast()
        || v4.is_broadcast()
        || a == 0
        || (a == 100 && (b & 0xc0) == 64)
}

/// Copies both ways until both directions have ended.
pub(crate) fn tunnel(client: impl Stream, upstream: impl Stream) {
    let (Ok(mut c2), Ok(mut u2)) = (client.another(), upstream.another()) else {
        return;
    };
    let (mut c1, mut u1) = (client, upstream);
    let up = std::thread::spawn(move || {
        let _ = io::copy(&mut c1, &mut u1);
        u1.end_writing();
    });
    let _ = io::copy(&mut u2, &mut c2);
    c2.end_writing();
    let _ = up.join();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_and_private_addresses() {
        for a in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "ff02::1",
        ] {
            assert!(local_or_private(a.parse().unwrap()), "{a}");
        }
        for a in ["93.184.216.34", "100.128.0.1", "2001:4860::8888", "8.8.8.8"] {
            assert!(!local_or_private(a.parse().unwrap()), "{a}");
        }
    }

    /// SPEC-0387 AK-1: the metadata addresses and names.
    #[test]
    fn metadata_addresses_and_names() {
        for a in [
            "169.254.169.254",
            "169.254.170.2",
            "100.100.100.200",
            "fd00:ec2::254",
            "::ffff:169.254.169.254",
        ] {
            assert!(is_metadata(a.parse().unwrap()), "{a}");
        }
        for a in [
            "169.254.169.253",
            "100.100.100.201",
            "fd00:ec2::253",
            "8.8.8.8",
        ] {
            assert!(!is_metadata(a.parse().unwrap()), "{a}");
        }
        for n in [
            "metadata",
            "Metadata.Google.Internal.",
            "metadata.google.internal",
        ] {
            assert!(is_metadata_name(n), "{n}");
        }
        assert!(!is_metadata_name("metadata.example.com"));
    }

    #[test]
    fn targets_are_split() {
        assert_eq!(
            split_target("Example.com:443"),
            Some(("example.com".into(), 443))
        );
        assert_eq!(split_target("[::1]:80"), Some(("::1".into(), 80)));
        assert_eq!(split_target("example.com"), None);
        assert_eq!(split_target("example.com:0"), None);
        assert_eq!(split_target(":80"), None);
    }

    /// SPEC-0347 v3.15 AK-26.
    #[cfg(unix)]
    #[test]
    fn the_folder_a_crash_left_goes_at_the_next_start() {
        use std::os::unix::net::UnixListener;
        let base = tempfile::tempdir().unwrap();
        let folder = |name: &str| {
            let path = base.path().join(name);
            std::fs::create_dir(&path).unwrap();
            path
        };
        let age = |path: &Path| {
            let before = std::time::SystemTime::now() - Duration::from_secs(120);
            std::fs::File::open(path)
                .and_then(|f| f.set_modified(before))
                .unwrap();
        };
        // Closing a listener leaves its socket in the file system, as a killed process does.
        let crashed = folder("fi-proxy-1-0");
        drop(UnixListener::bind(crashed.join(SOCKET)).unwrap());
        let empty = folder("fi-proxy-1-1");
        let living = folder("fi-proxy-1-2");
        let _listener = UnixListener::bind(living.join(SOCKET)).unwrap();
        let used = folder("fi-proxy-1-3");
        std::fs::write(used.join("notes.txt"), "x").unwrap();
        let other = folder("somebody-else");
        for path in [&crashed, &empty, &living, &used, &other] {
            age(path);
        }
        let new = folder("fi-proxy-1-4");
        // A link of the name leads to a folder that would go if it had the name itself.
        let target = folder("target");
        age(&target);
        let link = base.path().join("fi-proxy-1-5");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let proxy = AllowlistProxy::start_in(base.path(), Vec::new()).unwrap();
        assert!(!crashed.exists());
        assert!(!empty.exists());
        for kept in [
            &living.join(SOCKET),
            &used.join("notes.txt"),
            &other,
            &new,
            &target,
            &link,
        ] {
            assert!(kept.exists(), "{}", kept.display());
        }
        assert!(proxy.socket().unwrap().exists());
    }
}
