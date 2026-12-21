//! Network for connector plugins (`SPEC-0314`, ADR-0024): a plugin with the permission
//! `profile-network` may open TCP connections to the host and port of the connection the user
//! picked, and nowhere else, after a grant per plugin and host. Every connection is written to a
//! local audit log that never leaves the machine. v2: the connection's SSL mode decides whether a
//! connection without TLS is allowed; elsewhere the host makes the TLS itself (`SPEC-0314` v2
//! behaviour 10, `SPEC-0016` v4 behaviour 14). v3: `net_connect_starttls` switches a new
//! connection to TLS inside PostgreSQL, MySQL or TDS, with every byte before the TLS sent by the
//! host (`SPEC-0314` v3 behaviour 11, [`crate::starttls`]).

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::starttls::{self, TlsUpgrade, Wire};
use crate::{Manifest, Permission, Plugin, PluginError};

/// File in the plugins folder with the network grants.
pub const NETWORK_GRANTS: &str = "network-grants.json";
/// File in the plugins folder with the audit log of plugin connections.
pub const NETWORK_AUDIT: &str = "network-audit.jsonl";
/// Most connections one call may hold open.
pub const MAX_CONNECTIONS: usize = 4;
/// Most bytes one `net_recv` returns.
pub const MAX_RECV: usize = 1 << 20;
/// Time limit of a connection attempt.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Time limit of one read or write.
pub const IO_TIMEOUT: Duration = Duration::from_secs(30);

/// `net_*` answer: the call has no network access.
pub const NET_NO_ACCESS: i32 = -1;
/// `net_connect` answer: not the granted host and port.
pub const NET_REFUSED: i32 = -2;
/// `net_*` answer: resolving, connecting, reading or writing failed.
pub const NET_FAILED: i32 = -3;
/// `net_connect` answer: too many open connections.
pub const NET_TOO_MANY: i32 = -4;
/// `net_*` answer: a bad argument or handle.
pub const NET_BAD: i32 = -5;
/// `net_connect` answer: the connection's SSL mode needs TLS for this host; `net_connect_tls`
/// makes it (`SPEC-0314` v2 behaviour 10).
pub const NET_NEEDS_TLS: i32 = -6;
/// `net_connect_tls` answer: the TLS handshake failed, or the CA file could not be read.
pub const NET_TLS_FAILED: i32 = -7;
/// `net_connect_starttls` answer: the server refused TLS, or its answer to the protocol's request
/// was not the protocol's; the connection is closed (`SPEC-0314` v3 behaviour 11).
pub const NET_TLS_REFUSED: i32 = -8;

/// The SSL mode of the connection a plugin call serves, as profiles write it (`SPEC-0016`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NetMode {
    /// No TLS.
    Disable,
    /// TLS when possible; without it only on the loopback.
    Prefer,
    /// TLS without certificate checks.
    Require,
    /// TLS; the certificate's chain is checked, not the host name.
    VerifyCa,
    /// TLS; certificate chain and host name are checked. The default, the strictest.
    #[default]
    VerifyFull,
}

/// What the connection's SSL mode asks of a plugin's connections (`SPEC-0314` v2 behaviour 10).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetTls {
    /// The profile's SSL mode.
    pub mode: NetMode,
    /// The profile's CA file (PEM), which replaces the system's trusted roots.
    pub ca_file: Option<PathBuf>,
}

/// Whether `host` (as [`Target`] keeps it) is this machine's loopback: `localhost`, an address in
/// 127.0.0.0/8 or `::1` (`SPEC-0016` v3 behaviour 3).
pub fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

impl NetTls {
    /// Whether `net_connect`, without TLS, may reach `target`: `disable` on any host, `prefer` on
    /// the loopback, nothing else.
    pub fn allows_plain(&self, target: &Target) -> bool {
        match self.mode {
            NetMode::Disable => true,
            NetMode::Prefer => is_loopback(&target.host),
            NetMode::Require | NetMode::VerifyCa | NetMode::VerifyFull => false,
        }
    }

    /// The TLS settings of `net_connect_tls`: TLS 1.2 at least, the mode's checks, the CA file
    /// instead of the system's roots.
    fn connector(&self) -> Result<native_tls::TlsConnector, String> {
        let mut builder = native_tls::TlsConnector::builder();
        builder.min_protocol_version(Some(native_tls::Protocol::Tlsv12));
        match self.mode {
            NetMode::VerifyFull => {}
            NetMode::VerifyCa => {
                builder.danger_accept_invalid_hostnames(true);
            }
            NetMode::Disable | NetMode::Prefer | NetMode::Require => {
                builder
                    .danger_accept_invalid_certs(true)
                    .danger_accept_invalid_hostnames(true);
            }
        }
        if let Some(file) = &self.ca_file {
            let shown = file.display();
            let text = std::fs::read_to_string(file).map_err(|e| format!("{shown}: {e}"))?;
            let mut found = false;
            for block in text
                .split_inclusive("-----END CERTIFICATE-----")
                .filter(|b| b.contains("-----BEGIN CERTIFICATE-----"))
            {
                let cert = native_tls::Certificate::from_pem(block.trim().as_bytes())
                    .map_err(|e| format!("{shown}: {e}"))?;
                builder.add_root_certificate(cert);
                found = true;
            }
            if !found {
                return Err(format!("{shown}: no PEM certificate found"));
            }
            builder.disable_built_in_roots(true);
        }
        builder.build().map_err(|e| e.to_string())
    }
}

/// A host and port, the host lowercased, without a trailing dot or IPv6 brackets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Target {
    /// Host name or address.
    pub host: String,
    /// TCP port.
    pub port: u16,
}

impl Target {
    /// The target `host`:`port`, normalised.
    pub fn new(host: &str, port: u16) -> Self {
        let host = host.trim();
        let host = host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(host);
        Self {
            host: host.trim_end_matches('.').to_ascii_lowercase(),
            port,
        }
    }

    /// Reads `host:port` or `[v6]:port`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (host, port) = if let Some(rest) = text.strip_prefix('[') {
            let (host, port) = rest.split_once("]:")?;
            (host, port)
        } else {
            let (host, port) = text.rsplit_once(':')?;
            if host.contains(':') {
                return None;
            }
            (host, port)
        };
        let port: u16 = port.parse().ok()?;
        if host.is_empty() || port == 0 || host.chars().any(|c| c.is_control() || c == ' ') {
            return None;
        }
        Some(Self::new(host, port))
    }

    /// `host:port`, IPv6 addresses in brackets.
    pub fn label(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Who a grant is for: the person at the window or agents over MCP (ADR-0023 rule 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Holder {
    /// The user in the Ferris IDEA window.
    User,
    /// Agents over MCP.
    Agent,
}

impl Holder {
    /// "you" or "agents", as Settings › Plugins says it.
    pub fn label(self) -> &'static str {
        match self {
            Holder::User => "you",
            Holder::Agent => "agents",
        }
    }
}

/// One network grant (`SPEC-0314` behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkGrant {
    /// Plugin file stem.
    pub plugin: String,
    /// Host as in the profile, normalised.
    pub host: String,
    /// Port.
    pub port: u16,
    /// For whom.
    pub holder: Holder,
    /// When, RFC 3339 UTC.
    pub granted: String,
}

impl NetworkGrant {
    /// The granted target.
    pub fn target(&self) -> Target {
        Target::new(&self.host, self.port)
    }
}

/// Every network grant in `dir`.
pub fn network_grants(dir: &Path) -> Vec<NetworkGrant> {
    std::fs::read_to_string(dir.join(NETWORK_GRANTS))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_grants(dir: &Path, grants: &[NetworkGrant]) -> Result<(), PluginError> {
    let io = |e: std::io::Error| PluginError::Io(NETWORK_GRANTS.into(), e.to_string());
    std::fs::create_dir_all(dir).map_err(io)?;
    let text = serde_json::to_string_pretty(grants)
        .map_err(|e| PluginError::Io(NETWORK_GRANTS.into(), e.to_string()))?;
    let part = dir.join(format!("{NETWORK_GRANTS}.part"));
    std::fs::write(&part, text).map_err(io)?;
    std::fs::rename(&part, dir.join(NETWORK_GRANTS)).map_err(io)
}

/// Whether `holder` may let plugin `plugin` of `dir` connect to `target`.
pub fn network_granted(dir: &Path, plugin: &str, target: &Target, holder: Holder) -> bool {
    network_grants(dir)
        .iter()
        .any(|g| g.plugin == plugin && g.holder == holder && &g.target() == target)
}

/// Grants `holder` network access of plugin `plugin` to `target`; an older grant of the same
/// plugin, target and holder is replaced.
pub fn grant_network(
    dir: &Path,
    plugin: &str,
    target: &Target,
    holder: Holder,
) -> Result<NetworkGrant, PluginError> {
    let mut all = network_grants(dir);
    all.retain(|g| !(g.plugin == plugin && g.holder == holder && &g.target() == target));
    let grant = NetworkGrant {
        plugin: plugin.to_owned(),
        host: target.host.clone(),
        port: target.port,
        holder,
        granted: now_rfc3339(),
    };
    all.push(grant.clone());
    save_grants(dir, &all)?;
    Ok(grant)
}

/// Removes the grants of plugin `plugin`, only those for `target` and `holder` when given. How
/// many were removed.
pub fn revoke_network(
    dir: &Path,
    plugin: &str,
    target: Option<&Target>,
    holder: Option<Holder>,
) -> Result<usize, PluginError> {
    let mut all = network_grants(dir);
    let before = all.len();
    all.retain(|g| {
        !(g.plugin == plugin
            && target.is_none_or(|t| &g.target() == t)
            && holder.is_none_or(|h| g.holder == h))
    });
    let removed = before - all.len();
    if removed > 0 {
        save_grants(dir, &all)?;
    }
    Ok(removed)
}

/// What one call may reach (`SPEC-0314` behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetAccess {
    /// Plugin file stem, as the audit names it.
    pub plugin: String,
    /// The only host and port.
    pub target: Target,
    /// Whose grant this call uses.
    pub holder: Holder,
    /// Audit file; none writes no audit (never used by Ferris IDEA itself).
    pub audit: Option<PathBuf>,
    /// What the connection's SSL mode allows (`SPEC-0314` v2 behaviour 10).
    pub tls: NetTls,
    /// The protocols whose TLS request the host may make; the host takes them from the plugin's
    /// manifest when the call starts (`SPEC-0314` v3 behaviour 11).
    pub upgrades: Vec<TlsUpgrade>,
}

/// One line of the audit log (`SPEC-0314` behaviour 9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    /// RFC 3339 UTC.
    pub time: String,
    /// Plugin file stem.
    pub plugin: String,
    /// Whose grant.
    pub holder: Holder,
    /// What the plugin asked for (`host:port`).
    pub target: String,
    /// The address connected to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// `opened`, `refused`, `failed` or `closed`.
    pub outcome: String,
    /// Bytes sent (on `closed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<u64>,
    /// Bytes received (on `closed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received: Option<u64>,
    /// Whether the host made TLS for the connection (on `opened` and `closed`, `SPEC-0314` v2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<bool>,
    /// Why a connection was refused for want of TLS or its TLS failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The protocol whose TLS request the host made (`net_connect_starttls`, `SPEC-0314` v3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade: Option<TlsUpgrade>,
}

/// The last `limit` audit records of `dir`, oldest first; only plugin `plugin`'s when given.
pub fn audit_records(dir: &Path, plugin: Option<&str>, limit: usize) -> Vec<AuditRecord> {
    let text = std::fs::read_to_string(dir.join(NETWORK_AUDIT)).unwrap_or_default();
    let all: Vec<AuditRecord> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<AuditRecord>(l).ok())
        .filter(|r| plugin.is_none_or(|p| r.plugin == p))
        .collect();
    let skip = all.len().saturating_sub(limit);
    all.into_iter().skip(skip).collect()
}

fn append(file: &Path, record: &AuditRecord) {
    let Ok(line) = serde_json::to_string(record) else {
        return;
    };
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// A plugin's socket: plain, or inside TLS the host made.
enum Stream {
    Plain(TcpStream),
    Tls(Box<native_tls::TlsStream<Wire>>),
}

impl Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Stream::Plain(s) => s.read(buf),
            Stream::Tls(s) => s.read(buf),
        }
    }

    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        match self {
            Stream::Plain(s) => s.write_all(bytes).and_then(|()| s.flush()),
            Stream::Tls(s) => s.write_all(bytes).and_then(|()| s.flush()),
        }
    }

    fn shutdown(&mut self) {
        match self {
            Stream::Plain(s) => {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
            Stream::Tls(s) => {
                let _ = s.shutdown();
                let _ = s.get_ref().tcp().shutdown(std::net::Shutdown::Both);
            }
        }
    }

    fn tls(&self) -> bool {
        matches!(self, Stream::Tls(_))
    }
}

struct Connection {
    stream: Stream,
    address: SocketAddr,
    target: String,
    sent: u64,
    received: u64,
    /// What the server said before the TLS, which `net_recv` returns first.
    preamble: Vec<u8>,
    upgrade: Option<TlsUpgrade>,
}

/// How `net_connect*` opens a connection.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Plain,
    Tls,
    Upgrade(TlsUpgrade),
}

/// What one audit line says besides plugin, holder and time.
#[derive(Default, Clone, Copy)]
struct Entry<'a> {
    address: Option<SocketAddr>,
    bytes: Option<(u64, u64)>,
    tls: Option<bool>,
    error: Option<&'a str>,
    upgrade: Option<TlsUpgrade>,
}

/// The sockets of one call; whatever is still open closes (and is logged) when the call ends.
#[derive(Default)]
pub(crate) struct Sockets {
    access: Option<NetAccess>,
    open: Vec<Option<Connection>>,
}

impl Sockets {
    pub(crate) fn new(access: Option<NetAccess>) -> Self {
        Self {
            access,
            open: Vec::new(),
        }
    }

    fn log(&self, target: &str, outcome: &str, entry: Entry<'_>) {
        let Some(access) = &self.access else {
            return;
        };
        let Some(file) = &access.audit else {
            return;
        };
        append(
            file,
            &AuditRecord {
                time: now_rfc3339(),
                plugin: access.plugin.clone(),
                holder: access.holder,
                target: target.to_owned(),
                address: entry.address.map(|a| a.to_string()),
                outcome: outcome.to_owned(),
                sent: entry.bytes.map(|b| b.0),
                received: entry.bytes.map(|b| b.1),
                tls: entry.tls,
                error: entry.error.map(str::to_owned),
                upgrade: entry.upgrade,
            },
        );
    }

    /// `net_connect` (`SPEC-0314` behaviour 3): no TLS, where the connection's SSL mode allows it.
    pub(crate) fn connect(&mut self, text: &str) -> i32 {
        self.open_to(text, How::Plain)
    }

    /// `net_connect_tls` (`SPEC-0314` v2 behaviours 3 and 10): TLS the host makes.
    pub(crate) fn connect_tls(&mut self, text: &str) -> i32 {
        self.open_to(text, How::Tls)
    }

    /// `net_connect_starttls` (`SPEC-0314` v3 behaviour 11): the protocol's request for TLS sent
    /// by the host, then TLS the host makes; only for a protocol the manifest declares.
    pub(crate) fn connect_starttls(&mut self, text: &str, protocol: i32) -> i32 {
        let Some(access) = &self.access else {
            return NET_NO_ACCESS;
        };
        match TlsUpgrade::from_code(protocol) {
            Some(p) if access.upgrades.contains(&p) => self.open_to(text, How::Upgrade(p)),
            _ => {
                let shown: String = text.chars().take(300).collect();
                let error = format!("protocol {protocol} is not declared in `tls_upgrade`");
                let entry = Entry {
                    error: Some(&error),
                    ..Entry::default()
                };
                self.log(&shown, "refused", entry);
                NET_BAD
            }
        }
    }

    fn open_to(&mut self, text: &str, how: How) -> i32 {
        let Some(access) = self.access.clone() else {
            return NET_NO_ACCESS;
        };
        let upgrade = match how {
            How::Upgrade(p) => Some(p),
            How::Plain | How::Tls => None,
        };
        let tls = how != How::Plain;
        let refused = Entry {
            upgrade,
            ..Entry::default()
        };
        let shown: String = text.chars().take(300).collect();
        let Some(asked) = Target::parse(text) else {
            self.log(&shown, "refused", refused);
            return NET_BAD;
        };
        if asked != access.target {
            // Nothing is resolved for a target that is not the profile's.
            self.log(&asked.label(), "refused", refused);
            return NET_REFUSED;
        }
        if !tls && !access.tls.allows_plain(&access.target) {
            // Nor for a connection without TLS the mode does not allow (behaviour 10).
            let error = Some("needs TLS");
            self.log(
                &asked.label(),
                "refused",
                Entry {
                    error,
                    ..Entry::default()
                },
            );
            return NET_NEEDS_TLS;
        }
        if self.open.iter().flatten().count() >= MAX_CONNECTIONS {
            self.log(&asked.label(), "refused", refused);
            return NET_TOO_MANY;
        }
        let connector = if tls {
            match access.tls.connector() {
                Ok(c) => Some(c),
                Err(e) => {
                    let error = Some(e.as_str());
                    self.log(
                        &asked.label(),
                        "failed",
                        Entry {
                            error,
                            upgrade,
                            ..Entry::default()
                        },
                    );
                    return NET_TLS_FAILED;
                }
            }
        } else {
            None
        };
        let addresses: Vec<SocketAddr> = (access.target.host.as_str(), access.target.port)
            .to_socket_addrs()
            .map(Iterator::collect)
            .unwrap_or_default();
        for address in addresses {
            if let Ok(mut stream) = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
                let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
                let _ = stream.set_nodelay(true);
                let failed = |sockets: &Self, error: &str, code: i32| {
                    let entry = Entry {
                        address: Some(address),
                        tls: Some(true),
                        error: Some(error),
                        upgrade,
                        ..Entry::default()
                    };
                    sockets.log(&asked.label(), "failed", entry);
                    code
                };
                // Before the TLS only the host's own request travels (behaviour 11).
                let mut preamble = Vec::new();
                if let Some(protocol) = upgrade {
                    let said = starttls::negotiate(protocol, &mut stream);
                    if !matches!(said, Ok(Ok(_))) {
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                    }
                    match said {
                        Ok(Ok(said)) => preamble = said,
                        Ok(Err(refusal)) => return failed(self, &refusal, NET_TLS_REFUSED),
                        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                            let error = format!("{}: it closed the connection", starttls::REFUSED);
                            return failed(self, &error, NET_TLS_REFUSED);
                        }
                        Err(e) => return failed(self, &e.to_string(), NET_FAILED),
                    }
                }
                let stream = match &connector {
                    None => Stream::Plain(stream),
                    Some(c) => {
                        let wire = match upgrade {
                            Some(p) => Wire::for_upgrade(stream, p),
                            None => Wire::plain(stream),
                        };
                        let made = c
                            .connect(&access.target.host, wire)
                            .map_err(|e| match e {
                                native_tls::HandshakeError::Failure(e) => e.to_string(),
                                native_tls::HandshakeError::WouldBlock(_) => {
                                    "the TLS handshake did not finish".into()
                                }
                            })
                            .and_then(|mut s| {
                                s.get_mut()
                                    .handshake_done()
                                    .map(|()| s)
                                    .map_err(|e| e.to_string())
                            });
                        match made {
                            Ok(s) => Stream::Tls(Box::new(s)),
                            Err(error) => return failed(self, &error, NET_TLS_FAILED),
                        }
                    }
                };
                let entry = Entry {
                    address: Some(address),
                    tls: Some(stream.tls()),
                    upgrade,
                    ..Entry::default()
                };
                self.log(&asked.label(), "opened", entry);
                let conn = Connection {
                    stream,
                    address,
                    target: asked.label(),
                    sent: 0,
                    received: 0,
                    preamble,
                    upgrade,
                };
                let slot = self.open.iter().position(Option::is_none);
                let handle = match slot {
                    Some(i) => {
                        self.open[i] = Some(conn);
                        i
                    }
                    None => {
                        self.open.push(Some(conn));
                        self.open.len() - 1
                    }
                };
                return i32::try_from(handle).unwrap_or(NET_BAD);
            }
        }
        self.log(&asked.label(), "failed", refused);
        NET_FAILED
    }

    fn conn(&mut self, handle: i32) -> Option<&mut Connection> {
        let i = usize::try_from(handle).ok()?;
        self.open.get_mut(i)?.as_mut()
    }

    /// `net_send`.
    pub(crate) fn send(&mut self, handle: i32, bytes: &[u8]) -> i32 {
        let Some(c) = self.conn(handle) else {
            return NET_BAD;
        };
        match c.stream.write_all(bytes) {
            Ok(()) => {
                c.sent += bytes.len() as u64;
                i32::try_from(bytes.len()).unwrap_or(NET_BAD)
            }
            Err(_) => NET_FAILED,
        }
    }

    /// `net_recv`: up to `max` bytes, empty when the server closed.
    pub(crate) fn recv(&mut self, handle: i32, max: i32) -> Result<Vec<u8>, i32> {
        let Ok(max) = usize::try_from(max) else {
            return Err(NET_BAD);
        };
        let Some(c) = self.conn(handle) else {
            return Err(NET_BAD);
        };
        if !c.preamble.is_empty() {
            let n = max.min(MAX_RECV).min(c.preamble.len());
            let first: Vec<u8> = c.preamble.drain(..n).collect();
            c.received += n as u64;
            return Ok(first);
        }
        let mut buf = vec![0; max.min(MAX_RECV)];
        match c.stream.read(&mut buf) {
            Ok(n) => {
                buf.truncate(n);
                c.received += n as u64;
                Ok(buf)
            }
            Err(_) => Err(NET_FAILED),
        }
    }

    /// `net_close`.
    pub(crate) fn close(&mut self, handle: i32) -> i32 {
        let Some(i) = usize::try_from(handle).ok() else {
            return NET_BAD;
        };
        let Some(c) = self.open.get_mut(i).and_then(Option::take) else {
            return NET_BAD;
        };
        let mut c = c;
        c.stream.shutdown();
        let entry = Entry {
            address: Some(c.address),
            bytes: Some((c.sent, c.received)),
            tls: Some(c.stream.tls()),
            error: None,
            upgrade: c.upgrade,
        };
        self.log(&c.target, "closed", entry);
        0
    }
}

impl Drop for Sockets {
    fn drop(&mut self) {
        for i in 0..self.open.len() {
            if self.open[i].is_some() {
                let _ = self.close(i32::try_from(i).unwrap_or(i32::MAX));
            }
        }
    }
}

/// The warning before a plugin's first connection (`SPEC-0314` behaviour 6), for the window
/// and, as data, for agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetworkWarning {
    /// Plugin name from its manifest (the file stem when it does not load).
    pub plugin: String,
    /// Plugin file stem.
    pub file: String,
    /// Version from the manifest.
    pub version: String,
    /// Author from the manifest, or "unknown author".
    pub author: String,
    /// Connector display name.
    pub connector: String,
    /// `beta`, `user` or `imported`.
    pub status: String,
    /// Target host, if a connection is picked.
    pub host: Option<String>,
    /// Target port, if a connection is picked.
    pub port: Option<u16>,
    /// Always false: Ferris IDEA does not review plugin code.
    pub reviewed: bool,
    /// Always true: the plugin receives the connection's user and password.
    pub receives_credentials: bool,
    /// Dialog title.
    pub title: String,
    /// The lines under the title.
    pub lines: Vec<String>,
    /// Title and lines as one text.
    pub text: String,
    /// The protocols whose TLS request the host makes for it (`SPEC-0314` v3 behaviour 6).
    pub tls_upgrade: Vec<TlsUpgrade>,
}

/// The line of a manifest's `tls_upgrade` in Settings › Plugins, if it declares any
/// (`SPEC-0314` v3 behaviour 7).
pub fn tls_upgrade_line(manifest: &Manifest) -> Option<String> {
    (!manifest.tls_upgrade.is_empty()).then(|| {
        format!(
            "TLS upgrade: {} (request sent by Ferris IDEA)",
            starttls::upgrade_labels(&manifest.tls_upgrade)
        )
    })
}

/// What the status of a plugin connector means, for the warning.
pub fn status_meaning(status: &str) -> String {
    match status {
        "beta" => "Beta: built into Ferris IDEA, but not tested against a real server".into(),
        "user" => {
            "User: a definition from your connectors folder; Ferris IDEA makes no statement about it"
                .into()
        }
        "imported" => {
            "Imported: brought in from a file or link; Ferris IDEA makes no statement about it".into()
        }
        "supported" => "Supported: tested by Ferris IDEA against a real server".into(),
        other => other.to_owned(),
    }
}

/// Builds the warning for plugin `file` (its `manifest` if it loads), connector `connector` with
/// `status` (`beta`, `user`, `imported`) and the connection's `target`, if known.
pub fn network_warning(
    manifest: Option<&Manifest>,
    file: &str,
    connector: &str,
    status: &str,
    target: Option<&Target>,
) -> NetworkWarning {
    let plugin = manifest.map_or_else(|| file.to_owned(), |m| m.name.clone());
    let version = manifest.map(|m| m.version.clone()).unwrap_or_default();
    let author = manifest
        .map(|m| m.author.trim().to_owned())
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| "unknown author".into());
    let title = format!("Allow network access for plugin “{plugin}”?");
    let who = if version.is_empty() {
        format!("Plugin “{plugin}” by {author}")
    } else {
        format!("Plugin “{plugin}” {version} by {author}")
    };
    let place = target.map_or_else(
        || "the host and port of the connection you pick".to_owned(),
        Target::label,
    );
    let tls_upgrade = manifest.map(|m| m.tls_upgrade.clone()).unwrap_or_default();
    let mut lines = vec![
        format!("{who} wants to connect to {place}."),
        format!(
            "It gets network access to {} only, and receives the connection's user name and password.",
            if target.is_some() {
                "this host and port"
            } else {
                "that host and port"
            }
        ),
        format!("Its connector “{connector}” is {}.", status_meaning(status)),
        "Ferris IDEA does not review the code of plugins. Allow it only if you trust the author."
            .into(),
    ];
    if !tls_upgrade.is_empty() {
        lines.push(format!(
            "It switches its connections to TLS with the {} request; Ferris IDEA sends that request and makes the TLS.",
            starttls::upgrade_labels(&tls_upgrade)
        ));
    }
    let text = std::iter::once(title.clone())
        .chain(lines.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n");
    NetworkWarning {
        plugin,
        file: file.to_owned(),
        version,
        author,
        connector: connector.to_owned(),
        status: status.to_owned(),
        host: target.map(|t| t.host.clone()),
        port: target.map(|t| t.port),
        reviewed: false,
        receives_credentials: true,
        title,
        lines,
        text,
        tls_upgrade,
    }
}

/// What a `connector` action gets (`SPEC-0314` behaviour 4).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct ConnectorRequest {
    /// `test`.
    pub op: String,
    /// Profile host.
    pub host: String,
    /// Profile port.
    pub port: u16,
    /// Database, if any.
    pub database: Option<String>,
    /// User, if any.
    pub user: Option<String>,
    /// Password, if stored or typed.
    pub password: Option<String>,
    /// The profile's SSL mode (`SPEC-0314` v2 behaviour 4); the host keeps the plugin to it.
    pub ssl: NetMode,
    /// Whether `net_connect`, without TLS, is allowed for this connection; the host sets it.
    pub plain: bool,
    /// The profile's CA file; read by the host, never shown to the plugin.
    #[serde(skip)]
    pub ca_file: Option<PathBuf>,
}

/// What a `connector` action answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorAnswer {
    /// Whether it worked.
    pub ok: bool,
    /// What the user reads on success.
    #[serde(default)]
    pub note: Option<String>,
    /// Why not.
    #[serde(default)]
    pub error: Option<String>,
}

impl Plugin {
    /// The plugin's first `connector` action, if any.
    pub fn connector_action(&self) -> Option<&crate::ActionInfo> {
        self.manifest
            .actions
            .iter()
            .find(|a| a.kind == crate::ActionKind::Connector)
    }

    /// Runs the `connector` action with `request` and network access only to `access.target`
    /// (`SPEC-0314` behaviour 4). The caller has checked the grants.
    pub fn run_connector(
        &self,
        request: &ConnectorRequest,
        access: NetAccess,
    ) -> Result<ConnectorAnswer, PluginError> {
        let name = self.manifest.name.clone();
        if !self
            .manifest
            .permissions
            .contains(&Permission::ProfileNetwork)
        {
            return Err(PluginError::Failed(
                name,
                "it does not ask for `profile-network`".into(),
            ));
        }
        let Some(action) = self.connector_action() else {
            return Err(PluginError::Failed(
                name,
                "it has no connector action".into(),
            ));
        };
        let (request, access) = prepared(request, access);
        let input = serde_json::to_string(&request)
            .map_err(|e| PluginError::Failed(name.clone(), e.to_string()))?;
        let output = self.run_in(
            &action.id.clone(),
            &input,
            crate::FUEL,
            crate::Access {
                network: Some(access),
                ..crate::Access::default()
            },
        )?;
        serde_json::from_str(&output)
            .map_err(|e| PluginError::Failed(name, format!("its answer: {e}")))
    }
}

/// The request as the plugin reads it and the access the host keeps it to: the granted target,
/// the connection's SSL mode and CA file with the grant, and whether a connection without TLS is
/// allowed (`SPEC-0314` v2 behaviours 4 and 10).
fn prepared(request: &ConnectorRequest, mut access: NetAccess) -> (ConnectorRequest, NetAccess) {
    let mut request = request.clone();
    request.host.clone_from(&access.target.host);
    request.port = access.target.port;
    access.tls = NetTls {
        mode: request.ssl,
        ca_file: request.ca_file.clone(),
    };
    request.plain = access.tls.allows_plain(&access.target);
    (request, access)
}

/// Where a connection through a plugin stands before it is made (`SPEC-0314` behaviours 5–8).
#[derive(Debug)]
pub enum Readiness {
    /// The module is not installed or enabled, or does not load.
    Missing(String),
    /// The plugin does not ask for `profile-network` or has no connector action, or the user has
    /// not granted the permission.
    NotPermitted(String, NetworkWarning),
    /// A grant for this holder and target is missing.
    NeedsGrant(NetworkWarning),
    /// Everything is in place.
    Ready(Box<Plugin>, NetAccess, NetworkWarning),
}

/// Checks plugin `module` of `dir` for a connection of `holder` to `target`; `extra` counts as a
/// grant (an agent's "allow once" in this MCP session).
pub fn readiness(
    dir: &Path,
    module: &str,
    connector: &str,
    status: &str,
    target: &Target,
    holder: Holder,
    extra: bool,
) -> Readiness {
    let path = dir.join(format!("{module}.wasm"));
    let plugin = match Plugin::load(&path) {
        Ok(p) => p,
        Err(e) => {
            return Readiness::Missing(if path.exists() {
                e.to_string()
            } else {
                format!("plugin `{module}` is not installed or not enabled")
            });
        }
    };
    let warning = network_warning(
        Some(&plugin.manifest),
        module,
        connector,
        status,
        Some(target),
    );
    if !plugin
        .manifest
        .permissions
        .contains(&Permission::ProfileNetwork)
        || plugin.connector_action().is_none()
    {
        return Readiness::NotPermitted(
            format!(
                "plugin `{module}` has no connector action with the permission `profile-network`"
            ),
            warning,
        );
    }
    if !crate::granted(dir, module, Permission::ProfileNetwork) {
        return Readiness::NotPermitted(
            format!(
                "the permission `profile-network` of plugin `{module}` is not granted (Settings › Plugins)"
            ),
            warning,
        );
    }
    if !extra && !network_granted(dir, module, target, holder) {
        return Readiness::NeedsGrant(warning);
    }
    let access = NetAccess {
        plugin: module.to_owned(),
        target: target.clone(),
        holder,
        audit: Some(dir.join(NETWORK_AUDIT)),
        // The strictest until `run_connector` takes the connection's mode.
        tls: NetTls::default(),
        upgrades: Vec::new(),
    };
    Readiness::Ready(Box::new(plugin), access, warning)
}

/// Now as RFC 3339 UTC, to the second.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    rfc3339(secs)
}

/// `secs` since the Unix epoch as RFC 3339 UTC.
fn rfc3339(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rest = secs % 86_400;
    // Civil date from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ferris-idea-net-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn targets_parse_and_normalise() {
        assert_eq!(
            Target::parse("DB.Example.com.:5432"),
            Some(Target::new("db.example.com", 5432))
        );
        assert_eq!(
            Target::parse("[::1]:26257"),
            Some(Target::new("::1", 26257))
        );
        assert_eq!(Target::new("[::1]", 1).label(), "[::1]:1");
        assert_eq!(Target::parse("::1:80"), None);
        assert_eq!(Target::parse("host:0"), None);
        assert_eq!(Target::parse("host"), None);
        assert_eq!(Target::parse("a b:1"), None);
        assert_ne!(Target::new("localhost", 1), Target::new("127.0.0.1", 1));
    }

    #[test]
    fn dates_are_rfc3339() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_793_884_581), "2026-11-05T13:16:21Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn grants_per_plugin_host_and_holder_are_revocable() {
        // SPEC-0314 AK-1.
        let dir = temp("grants");
        let db = Target::new("db.example.com", 5432);
        let other = Target::new("db.example.com", 5433);
        assert!(!network_granted(&dir, "mydb", &db, Holder::User));
        grant_network(&dir, "mydb", &db, Holder::User).unwrap();
        assert!(network_granted(&dir, "mydb", &db, Holder::User));
        assert!(network_granted(
            &dir,
            "mydb",
            &Target::new("DB.example.com.", 5432),
            Holder::User
        ));
        // A user's grant is not an agent's, another port is another grant, another plugin too.
        assert!(!network_granted(&dir, "mydb", &db, Holder::Agent));
        assert!(!network_granted(&dir, "mydb", &other, Holder::User));
        assert!(!network_granted(&dir, "otherdb", &db, Holder::User));
        // Granting again replaces, never duplicates.
        grant_network(&dir, "mydb", &db, Holder::User).unwrap();
        grant_network(&dir, "mydb", &db, Holder::Agent).unwrap();
        grant_network(&dir, "mydb", &other, Holder::User).unwrap();
        grant_network(&dir, "otherdb", &db, Holder::User).unwrap();
        assert_eq!(network_grants(&dir).len(), 4);
        assert!(
            network_grants(&dir)
                .iter()
                .all(|g| g.granted.ends_with('Z'))
        );
        // Revoking one target for one holder.
        assert_eq!(
            revoke_network(&dir, "mydb", Some(&db), Some(Holder::Agent)).unwrap(),
            1
        );
        assert!(!network_granted(&dir, "mydb", &db, Holder::Agent));
        assert!(network_granted(&dir, "mydb", &db, Holder::User));
        // Revoking a plugin takes all of its grants and leaves the others.
        assert_eq!(revoke_network(&dir, "mydb", None, None).unwrap(), 2);
        assert_eq!(network_grants(&dir).len(), 1);
        assert_eq!(network_grants(&dir)[0].plugin, "otherdb");
        // Withdrawing the permission and uninstalling remove grants too.
        crate::set_granted(&dir, "otherdb", Permission::ProfileNetwork, true).unwrap();
        crate::set_granted(&dir, "otherdb", Permission::ProfileNetwork, false).unwrap();
        assert!(network_grants(&dir).is_empty());
        grant_network(&dir, "gone", &db, Holder::Agent).unwrap();
        std::fs::write(dir.join("gone.wasm"), b"x").unwrap();
        crate::uninstall(&dir, "gone").unwrap();
        assert!(network_grants(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A connector plugin whose action connects to the target given as its input, sends `ping`
    /// and answers what came back, or `E<n>` for error `-n`.
    fn probe() -> Vec<u8> {
        probe_through("net_connect")
    }

    /// [`probe`] connecting through the host function `connect`.
    fn probe_through(connect: &str) -> Vec<u8> {
        let manifest = r#"{"name":"Net probe","version":"1.0","author":"Ferris IDEA tests","permissions":["profile-network"],"actions":[{"id":"connect","title":"Connect","kind":"connector"}]}"#;
        let wat = format!(
            r#"(module
  (import "ferris-idea" "{connect}" (func $connect (param i32 i32) (result i32)))
  (import "ferris-idea" "net_send" (func $send (param i32 i32 i32) (result i32)))
  (import "ferris-idea" "net_recv" (func $recv (param i32 i32) (result i64)))
  (import "ferris-idea" "net_close" (func $close (param i32) (result i32)))
  (memory (export "memory") 1)
  (global $next (mut i32) (i32.const 1024))
  (data (i32.const 0) "{data}")
  (data (i32.const 600) "ping")
  (func (export "ferris_idea_alloc") (param $n i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $next))
    (global.set $next (i32.add (global.get $next) (local.get $n)))
    (local.get $p))
  (func (export "ferris_idea_manifest") (result i64) (i64.const {len}))
  (func (export "ferris_idea_run") (param i32 i32 i32 i32) (result i64)
    (local $h i32) (local $r i64)
    (local.set $h (call $connect (local.get 2) (local.get 3)))
    (if (i32.lt_s (local.get $h) (i32.const 0))
      (then
        (i32.store8 (i32.const 700) (i32.const 69))
        (i32.store8 (i32.const 701) (i32.sub (i32.const 48) (local.get $h)))
        (return (i64.or (i64.shl (i64.const 700) (i64.const 32)) (i64.const 2)))))
    (drop (call $send (local.get $h) (i32.const 600) (i32.const 4)))
    (local.set $r (call $recv (local.get $h) (i32.const 64)))
    (drop (call $close (local.get $h)))
    (local.get $r)))"#,
            data = manifest.replace('"', "\\\""),
            len = manifest.len()
        );
        wat::parse_str(wat).unwrap()
    }

    /// A server on 127.0.0.1 that answers `pong` to one connection; its port.
    fn pong_server() -> (u16, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0; 4];
            s.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"ping");
            s.write_all(b"pong").unwrap();
        });
        (port, t)
    }

    #[test]
    fn a_plugin_reaches_only_the_profiles_host_and_port() {
        // SPEC-0314 AK-2.
        let dir = temp("reach");
        let plugin = Plugin::from_bytes(&dir.join("netprobe.wasm"), &probe()).unwrap();
        assert_eq!(plugin.manifest.author, "Ferris IDEA tests");
        let (port, server) = pong_server();
        let target = Target::new("127.0.0.1", port);
        let access = |holder| crate::Access {
            network: Some(NetAccess {
                plugin: "netprobe".into(),
                target: target.clone(),
                holder,
                audit: Some(dir.join(NETWORK_AUDIT)),
                tls: NetTls {
                    mode: NetMode::Prefer,
                    ca_file: None,
                },
                upgrades: Vec::new(),
            }),
            ..crate::Access::default()
        };
        let run = |input: &str, a: crate::Access| {
            plugin.run_in("connect", input, crate::FUEL, a).unwrap()
        };
        // Without network access for the call nothing connects.
        assert_eq!(run(&target.label(), crate::Access::default()), "E1");
        // Another port on the same host, the same host by another name, another host.
        let other_port = format!("127.0.0.1:{}", if port == 65535 { 1 } else { port + 1 });
        assert_eq!(run(&other_port, access(Holder::User)), "E2");
        assert_eq!(
            run(&format!("localhost:{port}"), access(Holder::User)),
            "E2"
        );
        assert_eq!(run("example.com:80", access(Holder::User)), "E2");
        assert_eq!(run("not a target", access(Holder::User)), "E5");
        // The profile's own host and port.
        assert_eq!(
            run(&format!("127.0.0.1:{port}"), access(Holder::Agent)),
            "pong"
        );
        server.join().unwrap();
        let log = audit_records(&dir, Some("netprobe"), 100);
        let outcomes: Vec<&str> = log.iter().map(|r| r.outcome.as_str()).collect();
        assert_eq!(
            outcomes,
            [
                "refused", "refused", "refused", "refused", "opened", "closed"
            ]
        );
        assert_eq!(log[1].target, format!("localhost:{port}"));
        assert!(log[0..4].iter().all(|r| r.address.is_none()));
        let closed = &log[5];
        assert_eq!((closed.sent, closed.received), (Some(4), Some(4)));
        assert_eq!(closed.holder, Holder::Agent);
        assert_eq!(
            closed.address.as_deref(),
            Some(format!("127.0.0.1:{port}").as_str())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn readiness_needs_permission_and_a_grant_of_the_holder() {
        let dir = temp("ready");
        let target = Target::new("127.0.0.1", 9);
        let check =
            |holder, extra| readiness(&dir, "netprobe", "Probe", "user", &target, holder, extra);
        assert!(matches!(check(Holder::User, false), Readiness::Missing(_)));
        std::fs::write(dir.join("netprobe.wasm"), probe()).unwrap();
        assert!(matches!(
            check(Holder::User, false),
            Readiness::NotPermitted(..)
        ));
        crate::set_granted(&dir, "netprobe", Permission::ProfileNetwork, true).unwrap();
        let Readiness::NeedsGrant(w) = check(Holder::User, false) else {
            panic!("a grant is needed first");
        };
        assert_eq!(
            (w.plugin.as_str(), w.author.as_str()),
            ("Net probe", "Ferris IDEA tests")
        );
        assert_eq!((w.host.as_deref(), w.port), (Some("127.0.0.1"), Some(9)));
        grant_network(&dir, "netprobe", &target, Holder::User).unwrap();
        assert!(matches!(check(Holder::User, false), Readiness::Ready(..)));
        // The user's grant does not carry over to agents; an agent's "allow once" does.
        assert!(matches!(
            check(Holder::Agent, false),
            Readiness::NeedsGrant(_)
        ));
        assert!(matches!(check(Holder::Agent, true), Readiness::Ready(..)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_warning_names_plugin_author_target_status_and_no_review() {
        let manifest: Manifest = serde_json::from_str(
            r#"{"name":"Acme DB","version":"1.2.0","author":"Acme Labs","actions":[]}"#,
        )
        .unwrap();
        let w = network_warning(
            Some(&manifest),
            "acmedb",
            "AcmeDB",
            "imported",
            Some(&Target::new("db.acme.test", 7000)),
        );
        assert_eq!(w.title, "Allow network access for plugin “Acme DB”?");
        assert!(w.lines[0].contains("“Acme DB” 1.2.0 by Acme Labs"), "{w:?}");
        assert!(w.lines[0].contains("db.acme.test:7000"));
        assert!(w.lines[1].contains("this host and port only"));
        assert!(w.lines[2].contains("Imported"));
        assert!(
            w.text
                .contains("Ferris IDEA does not review the code of plugins")
        );
        assert!(!w.reviewed && w.receives_credentials);
        let none = network_warning(None, "x", "X", "user", None);
        assert_eq!(none.author, "unknown author");
        assert!(none.lines[0].contains("the host and port of the connection you pick"));
        assert!(none.host.is_none() && none.port.is_none());
    }

    /// The access of a probe call to `target` under `mode` with `ca_file`.
    fn access_with(
        dir: &Path,
        target: &Target,
        mode: NetMode,
        ca_file: Option<PathBuf>,
    ) -> crate::Access {
        crate::Access {
            network: Some(NetAccess {
                plugin: "netprobe".into(),
                target: target.clone(),
                holder: Holder::User,
                audit: Some(dir.join(NETWORK_AUDIT)),
                tls: NetTls { mode, ca_file },
                upgrades: Vec::new(),
            }),
            ..crate::Access::default()
        }
    }

    /// SPEC-0314 v2 AK-6, SPEC-0016 v4 AK-15: a connection without TLS only where the
    /// connection's SSL mode allows plain text; elsewhere `-6` before anything is resolved.
    #[test]
    fn plain_connections_follow_the_ssl_mode() {
        let dir = temp("plain");
        let plugin = Plugin::from_bytes(&dir.join("netprobe.wasm"), &probe()).unwrap();
        let run = |target: &Target, mode| {
            plugin
                .run_in(
                    "connect",
                    &target.label(),
                    crate::FUEL,
                    access_with(&dir, target, mode, None),
                )
                .unwrap()
        };
        let local = Target::new("127.0.0.1", 9);
        for mode in [NetMode::Require, NetMode::VerifyCa, NetMode::VerifyFull] {
            assert_eq!(run(&local, mode), "E6", "{mode:?}");
        }
        let remote = Target::new("db.example.invalid", 5432);
        assert_eq!(run(&remote, NetMode::Prefer), "E6");
        let log = audit_records(&dir, Some("netprobe"), 100);
        assert_eq!(log.len(), 4);
        assert!(log.iter().all(|r| r.outcome == "refused"
            && r.error.as_deref() == Some("needs TLS")
            && r.address.is_none()));
        // `prefer` on the loopback and `disable` on any host may go without TLS.
        let (port, server) = pong_server();
        assert_eq!(
            run(&Target::new("127.0.0.1", port), NetMode::Prefer),
            "pong"
        );
        server.join().unwrap();
        let (port, server) = pong_server();
        assert_eq!(
            run(&Target::new("127.0.0.1", port), NetMode::Disable),
            "pong"
        );
        server.join().unwrap();
        let opened: Vec<_> = audit_records(&dir, Some("netprobe"), 100)
            .into_iter()
            .filter(|r| r.outcome == "opened")
            .collect();
        assert_eq!(opened.len(), 2);
        assert!(opened.iter().all(|r| r.tls == Some(false)));
        let off = |mode| NetTls {
            mode,
            ca_file: None,
        };
        assert!(off(NetMode::Disable).allows_plain(&remote));
        assert!(!off(NetMode::Prefer).allows_plain(&remote));
        for host in ["localhost", "127.0.0.1", "127.8.9.10", "::1"] {
            assert!(
                off(NetMode::Prefer).allows_plain(&Target::new(host, 1)),
                "{host}"
            );
        }
        for host in [
            "0.0.0.0",
            "::ffff:127.0.0.1",
            "localhost.example",
            "10.0.0.5",
        ] {
            assert!(
                !off(NetMode::Prefer).allows_plain(&Target::new(host, 1)),
                "{host}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A test certificate authority and a server certificate for `localhost` it signed, valid
    /// from today for less than a year (macOS refuses server certificates valid for longer).
    struct TestPki {
        ca_pem: String,
        chain: Vec<rustls::pki_types::CertificateDer<'static>>,
        key: Vec<u8>,
    }

    fn test_pki(name: &str) -> TestPki {
        let today = now_rfc3339();
        let year: i32 = today[..4].parse().unwrap();
        let month: u8 = today[5..7].parse().unwrap();
        let day: u8 = today[8..10].parse().unwrap();
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        ca.distinguished_name.push(rcgen::DnType::CommonName, name);
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::CrlSign,
        ];
        let ca_cert = ca.self_signed(&ca_key).unwrap();
        let issuer = rcgen::Issuer::from_params(&ca, &ca_key);
        let key = rcgen::KeyPair::generate().unwrap();
        let mut leaf = rcgen::CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
        leaf.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
        leaf.not_before = rcgen::date_time_ymd(year, month, day);
        leaf.not_after = rcgen::date_time_ymd(year + 1, month, 1);
        let leaf = leaf.signed_by(&key, &issuer).unwrap();
        TestPki {
            ca_pem: ca_cert.pem(),
            chain: vec![leaf.der().clone(), ca_cert.der().clone()],
            key: key.serialize_der(),
        }
    }

    /// A TLS server on 127.0.0.1 with `pki`'s certificate that answers `pong` to `ping` on each of
    /// `count` connections; a connection whose handshake fails is counted too.
    fn tls_server(pki: &TestPki, count: usize) -> (u16, std::thread::JoinHandle<()>) {
        // Test server only; ring's provider is deprecated in rustls 0.23.48 for lacking
        // post-quantum groups, which these tests do not exercise.
        #[allow(deprecated)]
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(pki.key.clone().into());
        let config = std::sync::Arc::new(
            rustls::ServerConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(pki.chain.clone(), key)
                .unwrap(),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            for _ in 0..count {
                let Ok((tcp, _)) = listener.accept() else {
                    return;
                };
                let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                let mut s = rustls::StreamOwned::new(conn, tcp);
                let mut buf = [0; 4];
                if s.read_exact(&mut buf).is_ok() && &buf == b"ping" {
                    let _ = s.write_all(b"pong");
                    let _ = s.flush();
                }
            }
        });
        (port, t)
    }

    /// A server on 127.0.0.1 without TLS that answers anything with `pong` once.
    fn plain_server() -> (u16, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0; 512];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"pong");
            }
        });
        (port, t)
    }

    /// SPEC-0314 v2 AK-6, SPEC-0016 v4 AK-15: `net_connect_tls` makes TLS in every mode, with the
    /// mode's checks and the CA file instead of the system's roots; a failed handshake is `-7`
    /// and logged with its reason.
    #[test]
    fn tls_made_by_the_host_checks_as_the_mode_says() {
        let dir = temp("tls");
        let plugin = Plugin::from_bytes(
            &dir.join("netprobe.wasm"),
            &probe_through("net_connect_tls"),
        )
        .unwrap();
        let ours = test_pki("Ferris IDEA plugin test CA");
        let ca = dir.join("ca.pem");
        std::fs::write(&ca, &ours.ca_pem).unwrap();
        let other = dir.join("other-ca.pem");
        std::fs::write(&other, test_pki("Another CA").ca_pem).unwrap();
        let empty = dir.join("empty.pem");
        std::fs::write(&empty, "no certificate\n").unwrap();
        let run = |target: &Target, mode, ca_file: Option<&Path>| {
            plugin
                .run_in(
                    "connect",
                    &target.label(),
                    crate::FUEL,
                    access_with(&dir, target, mode, ca_file.map(Path::to_path_buf)),
                )
                .unwrap()
        };
        // `require`: encrypted, the certificate not checked.
        let (port, server) = tls_server(&ours, 1);
        assert_eq!(
            run(&Target::new("127.0.0.1", port), NetMode::Require, None),
            "pong"
        );
        server.join().unwrap();
        // `verify-full` with the CA file that signed the certificate, for its host name.
        let (port, server) = tls_server(&ours, 3);
        let named = Target::new("localhost", port);
        assert_eq!(run(&named, NetMode::VerifyFull, Some(&ca)), "pong");
        // Without it the system's roots do not know the test CA; another CA file neither.
        assert_eq!(run(&named, NetMode::VerifyFull, None), "E7");
        assert_eq!(run(&named, NetMode::VerifyFull, Some(&other)), "E7");
        server.join().unwrap();
        // A CA file without certificates fails before anything is resolved.
        assert_eq!(run(&named, NetMode::VerifyFull, Some(&empty)), "E7");
        // A server without TLS.
        let (port, server) = plain_server();
        assert_eq!(
            run(&Target::new("127.0.0.1", port), NetMode::Require, None),
            "E7"
        );
        server.join().unwrap();
        let log = audit_records(&dir, Some("netprobe"), 100);
        let outcomes: Vec<&str> = log.iter().map(|r| r.outcome.as_str()).collect();
        assert_eq!(
            outcomes,
            [
                "opened", "closed", "opened", "closed", "failed", "failed", "failed", "failed"
            ]
        );
        assert!(log[..4].iter().all(|r| r.tls == Some(true)));
        assert!(
            log[4..]
                .iter()
                .all(|r| r.error.as_deref().is_some_and(|e| !e.is_empty()))
        );
        assert!(
            log[6]
                .error
                .as_deref()
                .unwrap()
                .contains("no PEM certificate")
        );
        assert!(log[6].address.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0314 v2 AK-6: the plugin's input names the SSL mode and whether it may go without
    /// TLS, never the CA file; the host keeps the mode and the file with the grant.
    #[test]
    fn the_request_names_the_mode() {
        let request = ConnectorRequest {
            op: "test".into(),
            host: "ignored".into(),
            ssl: NetMode::Prefer,
            ca_file: Some(PathBuf::from("/home/u/ca.pem")),
            ..ConnectorRequest::default()
        };
        let access = |host: &str| NetAccess {
            plugin: "netprobe".into(),
            target: Target::new(host, 5432),
            holder: Holder::User,
            audit: None,
            tls: NetTls::default(),
            upgrades: Vec::new(),
        };
        let (local, kept) = prepared(&request, access("127.0.0.1"));
        assert!(local.plain);
        assert_eq!(local.host, "127.0.0.1");
        assert_eq!(kept.tls.mode, NetMode::Prefer);
        assert_eq!(kept.tls.ca_file, Some(PathBuf::from("/home/u/ca.pem")));
        let (remote, _) = prepared(&request, access("db.example.com"));
        assert!(!remote.plain);
        let json = serde_json::to_value(&remote).unwrap();
        assert_eq!(json["ssl"], "prefer");
        assert_eq!(json["plain"], false);
        assert!(json.get("ca_file").is_none(), "{json}");
        assert_eq!(NetTls::default().mode, NetMode::VerifyFull);
    }

    // SPEC-0314 v3 behaviour 11, AK-7: TLS switched on inside the protocol.

    /// What a probe sends inside the TLS: a stand-in for a password.
    const PROBE_SECRET: &[u8] = b"ping:s3cret-pa55word";
    const SECRET_PART: &[u8] = b"s3cret-pa55word";

    /// A connector plugin declaring `declared` in `tls_upgrade` whose action calls
    /// `net_connect_starttls` with `code` on the target of its input, sends [`PROBE_SECRET`] and
    /// answers what came back, or `E<n>`. With `preamble` it reads the server's first words before
    /// it sends, and answers them too when `Some(true)`.
    fn probe_starttls(declared: &str, code: i32, preamble: Option<bool>) -> Vec<u8> {
        let manifest = format!(
            r#"{{"name":"Upgrade probe","version":"1.0","author":"Ferris IDEA tests","permissions":["profile-network"],"tls_upgrade":["{declared}"],"actions":[{{"id":"connect","title":"Connect","kind":"connector"}}]}}"#
        );
        let read = "(local.set $p (call $recv (local.get $h) (i32.const 4096)))";
        let (first, answer) = match preamble {
            // The two answers lie next to each other in memory: one text.
            Some(true) => (
                read,
                "(i64.add (local.get $p) (i64.and (local.get $r) (i64.const 0xffffffff)))",
            ),
            Some(false) => (read, "(local.get $r)"),
            None => ("", "(local.get $r)"),
        };
        let wat = format!(
            r#"(module
  (import "ferris-idea" "net_connect_starttls" (func $connect (param i32 i32 i32) (result i32)))
  (import "ferris-idea" "net_send" (func $send (param i32 i32 i32) (result i32)))
  (import "ferris-idea" "net_recv" (func $recv (param i32 i32) (result i64)))
  (import "ferris-idea" "net_close" (func $close (param i32) (result i32)))
  (memory (export "memory") 1)
  (global $next (mut i32) (i32.const 1024))
  (data (i32.const 0) "{data}")
  (data (i32.const 600) "{secret}")
  (func (export "ferris_idea_alloc") (param $n i32) (result i32)
    (local $q i32)
    (local.set $q (global.get $next))
    (global.set $next (i32.add (global.get $next) (local.get $n)))
    (local.get $q))
  (func (export "ferris_idea_manifest") (result i64) (i64.const {len}))
  (func (export "ferris_idea_run") (param i32 i32 i32 i32) (result i64)
    (local $h i32) (local $r i64) (local $p i64)
    (local.set $h (call $connect (local.get 2) (local.get 3) (i32.const {code})))
    (if (i32.lt_s (local.get $h) (i32.const 0))
      (then
        (i32.store8 (i32.const 700) (i32.const 69))
        (i32.store8 (i32.const 701) (i32.sub (i32.const 48) (local.get $h)))
        (return (i64.or (i64.shl (i64.const 700) (i64.const 32)) (i64.const 2)))))
    {first}
    (drop (call $send (local.get $h) (i32.const 600) (i32.const {secret_len})))
    (local.set $r (call $recv (local.get $h) (i32.const 64)))
    (drop (call $close (local.get $h)))
    {answer}))"#,
            data = manifest.replace('"', "\\\""),
            len = manifest.len(),
            secret = std::str::from_utf8(PROBE_SECRET).unwrap(),
            secret_len = PROBE_SECRET.len(),
        );
        wat::parse_str(wat).unwrap()
    }

    /// Every byte a stand-in received: before its TLS, on the wire in all, and inside the TLS.
    #[derive(Default)]
    struct Seen {
        before: Vec<u8>,
        wire: Vec<u8>,
        plain: Vec<u8>,
    }

    /// The stand-in's socket, recording what it reads.
    struct Tap {
        tcp: std::net::TcpStream,
        wire: Vec<u8>,
    }

    impl Read for Tap {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.tcp.read(buf)?;
            self.wire.extend_from_slice(&buf[..n]);
            Ok(n)
        }
    }

    impl Write for Tap {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.tcp.write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.tcp.flush()
        }
    }

    impl Tap {
        fn grab(&mut self, n: usize) -> Vec<u8> {
            let mut buf = vec![0; n];
            let _ = self.read_exact(&mut buf);
            buf
        }

        /// Reads until the client closes.
        fn drain(&mut self) {
            let mut buf = [0; 512];
            while matches!(self.read(&mut buf), Ok(n) if n > 0) {}
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Answer {
        /// Agrees to TLS.
        Tls,
        /// Refuses TLS.
        Refuse,
        /// PostgreSQL only: `S`, then plain bytes before the TLS.
        Inject,
    }

    /// A MySQL greeting (all bytes ASCII, so a probe can answer it as text), with or without
    /// `CLIENT_SSL`.
    fn mysql_greeting(ssl: bool) -> Vec<u8> {
        let mut p = vec![10];
        p.extend_from_slice(b"8.4.0-standin\0");
        p.extend_from_slice(&[7, 0, 0, 0]);
        p.extend_from_slice(b"abcdefgh\0");
        p.extend_from_slice(&[0x0d, if ssl { 0x0a } else { 0x02 }]);
        p.extend_from_slice(&[45, 2, 0, 0x08, 0x00, 21]);
        p.extend_from_slice(&[0; 10]);
        p.extend_from_slice(b"ijklmnopqrst\0caching_sha2_password\0");
        let mut packet = vec![u8::try_from(p.len()).unwrap(), 0, 0, 0];
        packet.extend_from_slice(&p);
        packet
    }

    /// A TDS PRELOGIN answer with encryption `encryption` (all bytes ASCII).
    fn tds_answer(encryption: u8) -> Vec<u8> {
        let payload = [
            0x00, 0, 11, 0, 6, 0x01, 0, 17, 0, 1, 0xff, 16, 0, 4, 0, 0, 0, encryption,
        ];
        let mut packet = vec![0x04, 0x01, 0, 26, 0, 0, 1, 0];
        packet.extend_from_slice(&payload);
        packet
    }

    /// The TLS handshake of a TDS stand-in: inside PRELOGIN packets both ways.
    fn tds_handshake(conn: &mut rustls::ServerConnection, tap: &mut Tap) -> std::io::Result<()> {
        let send = |conn: &mut rustls::ServerConnection, tap: &mut Tap| {
            let mut out = Vec::new();
            while conn.wants_write() {
                conn.write_tls(&mut out)?;
            }
            let mut packet = vec![0x12, 0x01, 0, 0, 0, 0, 1, 0];
            packet[2..4].copy_from_slice(&u16::try_from(out.len() + 8).unwrap().to_be_bytes());
            packet.extend_from_slice(&out);
            tap.write_all(&packet)
        };
        while conn.is_handshaking() {
            if conn.wants_write() {
                send(conn, tap)?;
            } else {
                let mut header = [0; 8];
                tap.read_exact(&mut header)?;
                assert_eq!(header[0], 0x12, "the handshake travels in PRELOGIN packets");
                let len = usize::from(u16::from_be_bytes([header[2], header[3]]));
                let mut payload = vec![0; len - 8];
                tap.read_exact(&mut payload)?;
                let mut rest = &payload[..];
                while !rest.is_empty() {
                    conn.read_tls(&mut rest)?;
                    conn.process_new_packets().map_err(std::io::Error::other)?;
                }
            }
        }
        // TLS 1.2: the server's last flight is still part of the handshake.
        if conn.wants_write() {
            send(conn, tap)?;
        }
        Ok(())
    }

    /// A stand-in server for `protocol` on 127.0.0.1 with `pki`'s certificate, for one connection;
    /// with TLS it reads [`PROBE_SECRET`] and answers `pong`.
    fn stand_in(
        pki: &TestPki,
        protocol: TlsUpgrade,
        answer: Answer,
    ) -> (u16, std::thread::JoinHandle<Seen>) {
        // Test server only; ring's provider is deprecated in rustls 0.23.48 for lacking
        // post-quantum groups, which these tests do not exercise.
        #[allow(deprecated)]
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(pki.key.clone().into());
        let mut config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(pki.chain.clone(), key)
            .unwrap();
        config.send_tls13_tickets = 0;
        let config = std::sync::Arc::new(config);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let Ok((tcp, _)) = listener.accept() else {
                return Seen::default();
            };
            let _ = tcp.set_read_timeout(Some(Duration::from_secs(20)));
            let mut tap = Tap {
                tcp,
                wire: Vec::new(),
            };
            let refuse = answer == Answer::Refuse;
            let before = match protocol {
                TlsUpgrade::Postgresql => {
                    let before = tap.grab(8);
                    let said: &[u8] = match answer {
                        Answer::Tls => b"S",
                        Answer::Refuse => b"N",
                        Answer::Inject => b"Sinjected plain text",
                    };
                    let _ = tap.write_all(said);
                    before
                }
                TlsUpgrade::Mysql => {
                    let _ = tap.write_all(&mysql_greeting(!refuse));
                    if refuse { Vec::new() } else { tap.grab(36) }
                }
                TlsUpgrade::Tds => {
                    let before = tap.grab(47);
                    let _ = tap.write_all(&tds_answer(if refuse { 0x02 } else { 0x01 }));
                    before
                }
            };
            let mut seen = Seen {
                before,
                ..Seen::default()
            };
            if refuse {
                tap.drain();
                seen.wire = tap.wire;
                return seen;
            }
            let mut conn = rustls::ServerConnection::new(config).unwrap();
            if protocol == TlsUpgrade::Tds && tds_handshake(&mut conn, &mut tap).is_err() {
                seen.wire = tap.wire;
                return seen;
            }
            let mut tls = rustls::StreamOwned::new(conn, tap);
            let mut plain = vec![0; PROBE_SECRET.len()];
            if tls.read_exact(&mut plain).is_ok() {
                seen.plain = plain;
                let _ = tls.write_all(b"pong");
                let _ = tls.flush();
            }
            let mut tap = tls.sock;
            tap.drain();
            seen.wire = tap.wire;
            seen
        });
        (port, t)
    }

    /// What the host sends MySQL's stand-in before the TLS: the greeting's flags masked by the
    /// host's, 16 MiB, the server's character set.
    fn expected_mysql_request() -> Vec<u8> {
        let mut r = vec![32, 0, 0, 1, 0x0d, 0x0a, 0x08, 0x00, 0, 0, 0, 1, 45];
        r.extend_from_slice(&[0; 23]);
        r
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    /// The PKI of the upgrade tests and its CA file in `dir`.
    fn upgrade_pki(dir: &Path) -> (TestPki, PathBuf) {
        let pki = test_pki("Ferris IDEA upgrade test CA");
        let ca = dir.join("ca.pem");
        std::fs::write(&ca, &pki.ca_pem).unwrap();
        (pki, ca)
    }

    /// Runs `plugin` against `target` under `mode` with `ca`.
    fn run_probe(
        plugin: &Plugin,
        dir: &Path,
        target: &Target,
        mode: NetMode,
        ca: Option<&Path>,
    ) -> String {
        plugin
            .run_in(
                "connect",
                &target.label(),
                crate::FUEL,
                access_with(dir, target, mode, ca.map(Path::to_path_buf)),
            )
            .unwrap()
    }

    /// AK-7: each protocol's upgrade reaches `pong` inside TLS with `verify-full`; the stand-in got
    /// only the host's request before the TLS and the secret nowhere in plain text; the server's
    /// first words come first from `net_recv`; the audit names the upgrade.
    #[test]
    fn starttls_sends_only_the_hosts_request_before_the_tls() {
        let dir = temp("starttls");
        let (pki, ca) = upgrade_pki(&dir);
        let greeting = String::from_utf8(mysql_greeting(true)).unwrap();
        let cases = [
            (
                "postgresql",
                1,
                TlsUpgrade::Postgresql,
                None,
                starttls::PG_SSL_REQUEST.to_vec(),
            ),
            (
                "mysql",
                2,
                TlsUpgrade::Mysql,
                Some(greeting),
                expected_mysql_request(),
            ),
            (
                "tds",
                3,
                TlsUpgrade::Tds,
                // Its answer is no text (0xff ends the options); the probe only skips it, so
                // `pong` shows that it came first.
                Some(String::new()),
                starttls::tds_prelogin(),
            ),
        ];
        for (name, code, protocol, first, request) in cases {
            let preamble = first.as_ref().map(|f| !f.is_empty());
            let first = first.unwrap_or_default();
            let plugin = Plugin::from_bytes(
                &dir.join("netprobe.wasm"),
                &probe_starttls(name, code, preamble),
            )
            .unwrap();
            assert_eq!(plugin.manifest.tls_upgrade, [protocol]);
            let (port, server) = stand_in(&pki, protocol, Answer::Tls);
            let target = Target::new("localhost", port);
            let answer = run_probe(&plugin, &dir, &target, NetMode::VerifyFull, Some(&ca));
            assert_eq!(answer, format!("{first}pong"), "{name}");
            let seen = server.join().unwrap();
            assert_eq!(
                seen.before, request,
                "{name}: only the host's request before the TLS"
            );
            assert_eq!(seen.plain, PROBE_SECRET, "{name}");
            assert!(seen.wire.starts_with(&request), "{name}");
            assert!(
                !contains(&seen.wire, SECRET_PART),
                "{name}: the secret went in plain text"
            );
            // The first byte after the request is TLS (a handshake record), for TDS inside a
            // PRELOGIN packet.
            let next = &seen.wire[request.len()..];
            match protocol {
                TlsUpgrade::Tds => assert_eq!((next[0], next[8]), (0x12, 0x16), "{name}"),
                _ => assert_eq!(next[0], 0x16, "{name}"),
            }
        }
        let log = audit_records(&dir, Some("netprobe"), 100);
        let outcomes: Vec<&str> = log.iter().map(|r| r.outcome.as_str()).collect();
        assert_eq!(
            outcomes,
            ["opened", "closed", "opened", "closed", "opened", "closed"]
        );
        assert!(log.iter().all(|r| r.tls == Some(true)));
        let upgrades: Vec<_> = log.iter().map(|r| r.upgrade).collect();
        assert_eq!(
            upgrades,
            [
                Some(TlsUpgrade::Postgresql),
                Some(TlsUpgrade::Postgresql),
                Some(TlsUpgrade::Mysql),
                Some(TlsUpgrade::Mysql),
                Some(TlsUpgrade::Tds),
                Some(TlsUpgrade::Tds)
            ]
        );
        let json = serde_json::to_value(&log[0]).unwrap();
        assert_eq!(json["upgrade"], "postgresql");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AK-7: a server that refuses TLS gets `-8` and nothing after the request, never plain text;
    /// a certificate for another name is `-7`, as are plain bytes after PostgreSQL's `S`.
    #[test]
    fn starttls_never_falls_back_to_plain_text() {
        let dir = temp("starttls-refused");
        let (pki, ca) = upgrade_pki(&dir);
        for (name, code, protocol, request) in [
            (
                "postgresql",
                1,
                TlsUpgrade::Postgresql,
                starttls::PG_SSL_REQUEST.to_vec(),
            ),
            ("mysql", 2, TlsUpgrade::Mysql, Vec::new()),
            ("tds", 3, TlsUpgrade::Tds, starttls::tds_prelogin()),
        ] {
            let plugin = Plugin::from_bytes(
                &dir.join("netprobe.wasm"),
                &probe_starttls(name, code, None),
            )
            .unwrap();
            let (port, server) = stand_in(&pki, protocol, Answer::Refuse);
            let target = Target::new("localhost", port);
            // Even `disable`, where plain text is allowed, gets no plain connection from a
            // refused upgrade.
            assert_eq!(
                run_probe(&plugin, &dir, &target, NetMode::Disable, None),
                "E8",
                "{name}"
            );
            let seen = server.join().unwrap();
            assert_eq!(seen.wire, request, "{name}: nothing after the request");
        }
        let log = audit_records(&dir, Some("netprobe"), 100);
        assert_eq!(log.len(), 3);
        assert!(log.iter().all(|r| {
            r.outcome == "failed"
                && r.upgrade.is_some()
                && r.error
                    .as_deref()
                    .is_some_and(|e| e.starts_with("the server refused TLS"))
        }));
        assert!(
            log[1].error.as_deref().unwrap().contains("CLIENT_SSL"),
            "{log:?}"
        );
        assert!(log[2].error.as_deref().unwrap().contains("ENCRYPT_NOT_SUP"));

        let plugin = Plugin::from_bytes(
            &dir.join("netprobe.wasm"),
            &probe_starttls("postgresql", 1, None),
        )
        .unwrap();
        // The certificate is for `localhost`: the address fails `verify-full`, passes `verify-ca`.
        let (port, server) = stand_in(&pki, TlsUpgrade::Postgresql, Answer::Tls);
        let address = Target::new("127.0.0.1", port);
        assert_eq!(
            run_probe(&plugin, &dir, &address, NetMode::VerifyFull, Some(&ca)),
            "E7"
        );
        assert!(!contains(&server.join().unwrap().wire, SECRET_PART));
        let (port, server) = stand_in(&pki, TlsUpgrade::Postgresql, Answer::Tls);
        let address = Target::new("127.0.0.1", port);
        assert_eq!(
            run_probe(&plugin, &dir, &address, NetMode::VerifyCa, Some(&ca)),
            "pong"
        );
        server.join().unwrap();
        // Plain bytes after `S` break the handshake instead of reaching the plugin.
        let (port, server) = stand_in(&pki, TlsUpgrade::Postgresql, Answer::Inject);
        let target = Target::new("localhost", port);
        assert_eq!(
            run_probe(&plugin, &dir, &target, NetMode::Require, None),
            "E7"
        );
        assert!(!contains(&server.join().unwrap().wire, SECRET_PART));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AK-7: a protocol the manifest does not declare is `-5` and connects nowhere.
    #[test]
    fn starttls_needs_the_declared_protocol() {
        let dir = temp("starttls-undeclared");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let target = Target::new("127.0.0.1", listener.local_addr().unwrap().port());
        for code in [1, 3, 0, 9] {
            let plugin = Plugin::from_bytes(
                &dir.join("netprobe.wasm"),
                &probe_starttls("mysql", code, None),
            )
            .unwrap();
            assert_eq!(
                run_probe(&plugin, &dir, &target, NetMode::Disable, None),
                "E5"
            );
        }
        assert!(listener.accept().is_err(), "nothing connected");
        let log = audit_records(&dir, Some("netprobe"), 100);
        assert_eq!(log.len(), 4);
        assert!(log.iter().all(|r| {
            r.outcome == "refused"
                && r.address.is_none()
                && r.error
                    .as_deref()
                    .is_some_and(|e| e.contains("tls_upgrade"))
        }));
        // Without network access for the call, nothing at all.
        let plugin = Plugin::from_bytes(
            &dir.join("netprobe.wasm"),
            &probe_starttls("mysql", 2, None),
        )
        .unwrap();
        let answer = plugin
            .run_in(
                "connect",
                &target.label(),
                crate::FUEL,
                crate::Access::default(),
            )
            .unwrap();
        assert_eq!(answer, "E1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AK-7: `tls_upgrade` loads only with known protocols and `profile-network`; the warning, its
    /// object and Settings › Plugins name the protocols.
    #[test]
    fn tls_upgrade_is_declared_and_shown() {
        let dir = temp("tls-upgrade-manifest");
        let unknown = probe_starttls("oracle", 1, None);
        assert!(Plugin::from_bytes(&dir.join("x.wasm"), &unknown).is_err());
        let manifest: Manifest = serde_json::from_str(
            r#"{"name":"Acme PG","version":"2.0","author":"Acme","tls_upgrade":["postgresql","tds"],"actions":[]}"#,
        )
        .unwrap();
        let refused = crate::extensions::check_manifest(&manifest).unwrap_err();
        assert!(refused.contains("tls_upgrade needs the permission profile-network"));
        let w = network_warning(Some(&manifest), "acmepg", "Acme PG", "user", None);
        assert_eq!(w.tls_upgrade, [TlsUpgrade::Postgresql, TlsUpgrade::Tds]);
        assert_eq!(
            w.lines.last().unwrap(),
            "It switches its connections to TLS with the PostgreSQL or SQL Server (TDS) request; Ferris IDEA sends that request and makes the TLS."
        );
        assert!(w.text.ends_with("makes the TLS."));
        let json = serde_json::to_value(&w).unwrap();
        assert_eq!(
            json["tls_upgrade"],
            serde_json::json!(["postgresql", "tds"])
        );
        assert_eq!(
            tls_upgrade_line(&manifest).as_deref(),
            Some("TLS upgrade: PostgreSQL or SQL Server (TDS) (request sent by Ferris IDEA)")
        );
        // Without it nothing changes.
        let plain: Manifest = serde_json::from_str(r#"{"name":"P","actions":[]}"#).unwrap();
        assert!(tls_upgrade_line(&plain).is_none());
        let w = network_warning(Some(&plain), "p", "P", "user", None);
        assert_eq!(w.lines.len(), 4);
        assert!(w.tls_upgrade.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
