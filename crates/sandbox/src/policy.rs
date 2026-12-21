//! The sandbox policy and its validation (`SPEC-0347` behaviours 1–4): the folders a process may
//! read, the folders it may write, the hosts it may reach. Only a [`ValidPolicy`] can be launched.

use std::fmt;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Most roots (read and write together) a policy may have.
pub const MAX_ROOTS: usize = 32;
/// Most host entries a policy may have.
pub const MAX_HOSTS: usize = 64;

/// A policy as given: paths and host entries as text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// Folders or files the process may read.
    #[serde(default)]
    pub read: Vec<PathBuf>,
    /// Folders or files the process may read and change.
    #[serde(default)]
    pub write: Vec<PathBuf>,
    /// Destinations the process may reach (behaviour 3).
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Whether the process may listen for TCP connections on loopback and connect to them
    /// (behaviour 9a, v3.4). Off unless the person writes it; never set by a tool call.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub listen_loopback: bool,
    /// Whether the process may use the person's login keychain through `/usr/bin/security`
    /// (behaviour 9b, v3.7, macOS only). Off unless the person writes it; never set by a tool
    /// call.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keychain: bool,
    /// The one Unix socket the process may bind and connect to, by its literal path below a write
    /// root (behaviour 9c, v3.10; the Claude Agent's own bridge socket). On macOS every other
    /// Unix socket stays closed; on Linux the write roots already decide which socket files can be
    /// made and reached. Never set by a tool call or a configuration file of the person: only the
    /// launch of the Claude Agent sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unix_socket: Option<PathBuf>,
    /// The one Unix socket of the agent host the process may connect to, and only connect to
    /// (behaviour 9d, v3.11; the owner's decision of 2026-12-16 for SPEC-0349's start link): an
    /// existing socket outside every read and write root, so the process can neither bind nor
    /// replace nor remove it. Separate from `unix_socket`. Never set by a tool call or a
    /// configuration file of the person: only the agent host sets it when it starts an agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_socket: Option<PathBuf>,
}

/// Longest path of a Unix socket, in bytes: `sun_path` holds 104 on macOS (108 on Linux), with
/// the closing NUL.
pub const MAX_SOCKET_PATH: usize = 103;

/// One problem of a policy: the entry it is about and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// The entry as given.
    pub entry: String,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.entry, self.message)
    }
}

/// What a host entry names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostName {
    /// Exactly this name (lower case, no trailing dot).
    Exact(String),
    /// Any name ending in `.` followed by this domain, not the domain itself.
    Suffix(String),
    /// Exactly this address.
    Ip(IpAddr),
}

/// A validated host entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRule {
    /// The name, domain or address.
    pub name: HostName,
    /// The port.
    pub port: u16,
}

impl HostRule {
    /// Whether a destination given as `host` (lower case, without brackets) and `port` matches.
    /// A name rule never matches an address and an address rule never matches a name.
    pub fn matches(&self, host: &str, port: u16) -> bool {
        if port != self.port {
            return false;
        }
        let host = host.trim_end_matches('.');
        match (&self.name, host.parse::<IpAddr>()) {
            (HostName::Ip(ip), Ok(dest)) => *ip == dest,
            (HostName::Ip(_), Err(_)) | (_, Ok(_)) => false,
            (HostName::Exact(name), Err(_)) => host.eq_ignore_ascii_case(name),
            (HostName::Suffix(domain), Err(_)) => {
                let host = host.to_ascii_lowercase();
                host.len() > domain.len() + 1
                    && host.ends_with(domain.as_str())
                    && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
            }
        }
    }
}

impl fmt::Display for HostRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            HostName::Exact(n) => write!(f, "{n}:{}", self.port),
            HostName::Suffix(d) => write!(f, "*.{d}:{}", self.port),
            HostName::Ip(IpAddr::V4(ip)) => write!(f, "{ip}:{}", self.port),
            HostName::Ip(IpAddr::V6(ip)) => write!(f, "[{ip}]:{}", self.port),
        }
    }
}

/// A policy that passed validation: real paths, no duplicates, parsed hosts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidPolicy {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
    hosts: Vec<HostRule>,
    listen_loopback: bool,
    /// The keychain folder (`<home>/Library/Keychains`, real path) with `keychain`.
    keychain: Option<PathBuf>,
    /// The one Unix socket (folder resolved, below a write root) with `unix_socket`.
    unix_socket: Option<PathBuf>,
    /// The host's socket (resolved, outside every root) with `connect_socket`.
    connect_socket: Option<PathBuf>,
}

impl ValidPolicy {
    /// The read roots (real paths), without those that are also write roots.
    pub fn read(&self) -> &[PathBuf] {
        &self.read
    }

    /// The write roots (real paths).
    pub fn write(&self) -> &[PathBuf] {
        &self.write
    }

    /// The host entries.
    pub fn hosts(&self) -> &[HostRule] {
        &self.hosts
    }

    /// Whether the process may listen on loopback (behaviour 9a).
    pub fn listen_loopback(&self) -> bool {
        self.listen_loopback
    }

    /// The folder of the person's login keychain, when the process may use it (behaviour 9b).
    pub fn keychain(&self) -> Option<&Path> {
        self.keychain.as_deref()
    }

    /// The one Unix socket the process may bind and connect to (behaviour 9c).
    pub fn unix_socket(&self) -> Option<&Path> {
        self.unix_socket.as_deref()
    }

    /// The one socket of the host the process may only connect to (behaviour 9d).
    pub fn connect_socket(&self) -> Option<&Path> {
        self.connect_socket.as_deref()
    }

    /// The policy in its given form with the resolved values, as the Linux launcher reads it.
    pub fn to_policy(&self) -> Policy {
        Policy {
            read: self.read.clone(),
            write: self.write.clone(),
            hosts: self.hosts.iter().map(ToString::to_string).collect(),
            listen_loopback: self.listen_loopback,
            keychain: self.keychain.is_some(),
            unix_socket: self.unix_socket.clone(),
            connect_socket: self.connect_socket.clone(),
        }
    }
}

impl Policy {
    /// Validates the policy (behaviours 2–4). `home` is the user's home folder; a root that is
    /// it or above it is refused. Every problem is answered at once.
    pub fn validate(&self, home: Option<&Path>) -> Result<ValidPolicy, Vec<Problem>> {
        let mut problems = Vec::new();
        if self.read.len() + self.write.len() > MAX_ROOTS {
            problems.push(Problem {
                entry: format!("{} roots", self.read.len() + self.write.len()),
                message: format!("a policy has at most {MAX_ROOTS} roots"),
            });
        }
        let home = home.map(|h| std::fs::canonicalize(h).unwrap_or_else(|_| h.to_path_buf()));
        let mut write = Vec::new();
        for p in &self.write {
            match root(p, home.as_deref()) {
                Ok(r) if !write.contains(&r) => write.push(r),
                Ok(_) => {}
                Err(m) => problems.push(Problem {
                    entry: p.display().to_string(),
                    message: m,
                }),
            }
        }
        let mut read = Vec::new();
        for p in &self.read {
            match root(p, home.as_deref()) {
                Ok(r) if !write.contains(&r) && !read.contains(&r) => read.push(r),
                Ok(_) => {}
                Err(m) => problems.push(Problem {
                    entry: p.display().to_string(),
                    message: m,
                }),
            }
        }
        if self.hosts.len() > MAX_HOSTS {
            problems.push(Problem {
                entry: format!("{} hosts", self.hosts.len()),
                message: format!("a policy has at most {MAX_HOSTS} hosts"),
            });
        }
        let mut hosts = Vec::new();
        for h in &self.hosts {
            match host_rule(h) {
                Ok(r) if !hosts.contains(&r) => hosts.push(r),
                Ok(_) => {}
                Err(m) => problems.push(Problem {
                    entry: h.clone(),
                    message: m,
                }),
            }
        }
        let mut keychain = None;
        if self.keychain {
            match keychain_folder(home.as_deref()) {
                Ok(k) => keychain = Some(k),
                Err(m) => problems.push(Problem {
                    entry: "keychain".into(),
                    message: m,
                }),
            }
        }
        let mut unix_socket = None;
        if let Some(path) = &self.unix_socket {
            match socket_path(path, &write) {
                Ok(s) => unix_socket = Some(s),
                Err(m) => problems.push(Problem {
                    entry: path.display().to_string(),
                    message: m,
                }),
            }
        }
        let mut connect_socket = None;
        if let Some(path) = &self.connect_socket {
            match connect_path(path, &write, &read) {
                Ok(s) => connect_socket = Some(s),
                Err(m) => problems.push(Problem {
                    entry: path.display().to_string(),
                    message: m,
                }),
            }
        }
        if problems.is_empty() {
            Ok(ValidPolicy {
                read,
                write,
                hosts,
                listen_loopback: self.listen_loopback,
                keychain,
                unix_socket,
                connect_socket,
            })
        } else {
            Err(problems)
        }
    }
}

/// The person's keychain folder `<home>/Library/Keychains`, resolved (behaviour 9b): it must
/// exist, and its path must be writable into a Seatbelt rule.
fn keychain_folder(home: Option<&Path>) -> Result<PathBuf, String> {
    if !cfg!(target_os = "macos") {
        return Err(crate::KEYCHAIN_ONLY_MACOS.into());
    }
    let home = home.ok_or("the keychain needs the home folder, which is not known")?;
    let dir = home.join("Library").join("Keychains");
    let real = std::fs::canonicalize(&dir)
        .map_err(|e| format!("{} cannot be resolved: {e}", dir.display()))?;
    if real
        .to_string_lossy()
        .chars()
        .any(|c| c.is_control() || c == '"' || c == '\\')
    {
        return Err(format!(
            "{} contains a control character, `\"` or `\\`",
            real.display()
        ));
    }
    Ok(real)
}

/// The host's socket of `connect_socket` (behaviour 9d): an absolute path, resolved whole, that
/// exists and is a Unix socket, lies outside every resolved read and write root (so the process
/// can neither make, replace nor remove it, and on Linux it is bound alone into the new root),
/// holds nothing a Seatbelt string cannot hold, and fits `sun_path`.
fn connect_path(p: &Path, write: &[PathBuf], read: &[PathBuf]) -> Result<PathBuf, String> {
    let bad = |t: &str| t.chars().any(|c| c.is_control() || c == '"' || c == '\\');
    if bad(&p.to_string_lossy()) {
        return Err("a socket path must not contain a control character, `\"` or `\\`".into());
    }
    if !p.is_absolute() {
        return Err("a socket path must be absolute".into());
    }
    let real =
        std::fs::canonicalize(p).map_err(|e| format!("the socket cannot be resolved: {e}"))?;
    if !is_socket(&real) {
        return Err(format!("{} is not a Unix socket", real.display()));
    }
    if bad(&real.to_string_lossy()) {
        return Err(format!(
            "resolves to {}, which contains a control character, `\"` or `\\`",
            real.display()
        ));
    }
    if write.iter().chain(read).any(|r| real.starts_with(r)) {
        return Err(format!(
            "{} lies in a read or write root; the host's socket lies outside every root",
            real.display()
        ));
    }
    if real.as_os_str().len() > MAX_SOCKET_PATH {
        return Err(format!(
            "{} is longer than the {MAX_SOCKET_PATH} bytes a Unix socket path can have",
            real.display()
        ));
    }
    Ok(real)
}

#[cfg(unix)]
fn is_socket(p: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::metadata(p).is_ok_and(|m| m.file_type().is_socket())
}

#[cfg(not(unix))]
fn is_socket(_: &Path) -> bool {
    false
}

/// The Unix socket of `unix_socket` (behaviour 9c): an absolute path whose folder exists and
/// resolves below one of the resolved `write` roots, a plain file name, nothing a Seatbelt string
/// cannot hold, and short enough for `sun_path`. The folder is resolved, the name kept: the socket
/// itself need not exist yet.
fn socket_path(p: &Path, write: &[PathBuf]) -> Result<PathBuf, String> {
    let bad = |t: &str| t.chars().any(|c| c.is_control() || c == '"' || c == '\\');
    if bad(&p.to_string_lossy()) {
        return Err("a socket path must not contain a control character, `\"` or `\\`".into());
    }
    if !p.is_absolute() {
        return Err("a socket path must be absolute".into());
    }
    let (Some(folder), Some(name)) = (p.parent(), p.file_name()) else {
        return Err("a socket path names a file".into());
    };
    if name == ".." || name == "." {
        return Err("a socket path names a file".into());
    }
    let folder = std::fs::canonicalize(folder)
        .map_err(|e| format!("the socket's folder cannot be resolved: {e}"))?;
    let real = folder.join(name);
    if bad(&real.to_string_lossy()) {
        return Err(format!(
            "resolves to {}, which contains a control character, `\"` or `\\`",
            real.display()
        ));
    }
    if !write.iter().any(|w| real.starts_with(w) && real != *w) {
        return Err(format!(
            "{} is not below a write root; the only socket allowed lies below one",
            real.display()
        ));
    }
    if real.as_os_str().len() > MAX_SOCKET_PATH {
        return Err(format!(
            "{} is longer than the {MAX_SOCKET_PATH} bytes a Unix socket path can have",
            real.display()
        ));
    }
    Ok(real)
}

/// One root: absolute, existing, resolved, not `/`, not the home folder or above it.
fn root(p: &Path, home: Option<&Path>) -> Result<PathBuf, String> {
    let text = p.to_string_lossy();
    if text
        .chars()
        .any(|c| c.is_control() || c == '"' || c == '\\')
    {
        return Err("a root must not contain a control character, `\"` or `\\`".into());
    }
    if !p.is_absolute() {
        return Err("a root must be an absolute path".into());
    }
    let real = std::fs::canonicalize(p).map_err(|e| format!("cannot be resolved: {e}"))?;
    let real_text = real.to_string_lossy();
    if real_text
        .chars()
        .any(|c| c.is_control() || c == '"' || c == '\\')
    {
        return Err(format!(
            "resolves to {}, which contains a control character, `\"` or `\\`",
            real.display()
        ));
    }
    if real.parent().is_none() {
        return Err("the whole file system cannot be a root".into());
    }
    if let Some(home) = home
        && home.starts_with(&real)
    {
        return Err(format!(
            "{} is the home folder or contains it; name the folders below it instead",
            real.display()
        ));
    }
    Ok(real)
}

/// One host entry (behaviour 3).
fn host_rule(entry: &str) -> Result<HostRule, String> {
    let e = entry.trim();
    if e.is_empty() {
        return Err("empty host".into());
    }
    if e.contains("://") || e.contains('/') {
        return Err("a host entry is a name or an address, not a URL or a path".into());
    }
    // `[v6]` or `[v6]:port`.
    if let Some(rest) = e.strip_prefix('[') {
        let (addr, after) = rest
            .split_once(']')
            .ok_or("an IPv6 address needs its closing `]`")?;
        let ip: std::net::Ipv6Addr = addr.parse().map_err(|_| "not an IPv6 address")?;
        if crate::proxy::is_metadata(IpAddr::V6(ip)) {
            return Err(crate::proxy::METADATA_REFUSED.into());
        }
        let port = match after {
            "" => 443,
            p => port(p.strip_prefix(':').ok_or("expected `:port` after `]`")?)?,
        };
        return Ok(HostRule {
            name: HostName::Ip(IpAddr::V6(ip)),
            port,
        });
    }
    if e.parse::<std::net::Ipv6Addr>().is_ok() {
        return Err("write an IPv6 address in brackets: `[address]` or `[address]:port`".into());
    }
    let (name, port) = match e.rsplit_once(':') {
        Some((n, p)) => (n, port(p)?),
        None => (e, 443),
    };
    if let Ok(ip) = name.parse::<std::net::Ipv4Addr>() {
        if crate::proxy::is_metadata(IpAddr::V4(ip)) {
            return Err(crate::proxy::METADATA_REFUSED.into());
        }
        return Ok(HostRule {
            name: HostName::Ip(IpAddr::V4(ip)),
            port,
        });
    }
    let lower = name.trim_end_matches('.').to_ascii_lowercase();
    if crate::proxy::is_metadata_name(&lower) {
        return Err(crate::proxy::METADATA_REFUSED.into());
    }
    let (wild, domain) = match lower.strip_prefix("*.") {
        Some(d) => (true, d.to_string()),
        None => (false, lower.clone()),
    };
    if domain.is_empty() || domain.len() > 253 {
        return Err("a name has 1 to 253 characters".into());
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err("every label of a name has 1 to 63 characters".into());
        }
        if !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(
                "a name has only letters, digits, `-` and `.`; `*.` only in front of a domain"
                    .into(),
            );
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err("a label does not start or end with `-`".into());
        }
    }
    if wild {
        if domain.split('.').count() < 2 {
            return Err(
                "`*.` needs a domain of at least two labels, such as `*.example.com`".into(),
            );
        }
        return Ok(HostRule {
            name: HostName::Suffix(domain),
            port,
        });
    }
    Ok(HostRule {
        name: HostName::Exact(domain),
        port,
    })
}

fn port(p: &str) -> Result<u16, String> {
    match p.parse::<u16>() {
        Ok(0) | Err(_) => Err(format!("`{p}` is no port (1 to 65535)")),
        Ok(n) => Ok(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(p: &Policy, home: Option<&Path>) -> Vec<Problem> {
        p.validate(home).expect_err("refused")
    }

    /// SPEC-0347 v3.10 AK-21: the one Unix socket lies below a write root, its folder resolved;
    /// a relative path, a path outside every write root, a write root itself and a path too long
    /// for `sun_path` are refused.
    #[test]
    fn the_unix_socket_lies_below_a_write_root() {
        let dir = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let (w, r) = (base.join("w"), base.join("r"));
        std::fs::create_dir_all(w.join("deep")).unwrap();
        std::fs::create_dir_all(&r).unwrap();
        let with = |socket: &Path| Policy {
            read: vec![r.clone()],
            write: vec![w.clone()],
            unix_socket: Some(socket.to_path_buf()),
            ..Policy::default()
        };
        let ok = with(&w.join("deep/../a.sock")).validate(None).unwrap();
        assert_eq!(ok.unix_socket(), Some(w.join("a.sock").as_path()));
        assert_eq!(ok.to_policy().unix_socket, Some(w.join("a.sock")));
        for bad in [
            PathBuf::from("a.sock"),
            r.join("a.sock"),
            base.join("a.sock"),
            w.join("missing/a.sock"),
            w.join(".."),
            w.join("x".repeat(MAX_SOCKET_PATH)),
        ] {
            assert_eq!(problems(&with(&bad), None).len(), 1, "{}", bad.display());
        }
        assert!(
            Policy::default()
                .validate(None)
                .unwrap()
                .unix_socket()
                .is_none()
        );
    }

    /// SPEC-0347 v3.11 AK-22: the host's socket is taken resolved whole when it exists, is a Unix
    /// socket and lies outside every read and write root; a relative path, a missing socket, a
    /// plain file, a socket in a write root and one in a read root are refused. It is separate
    /// from `unix_socket` and round-trips through the launcher's form.
    #[cfg(unix)]
    #[test]
    fn the_host_socket_exists_and_lies_outside_every_root() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let (w, r, host) = (base.join("w"), base.join("r"), base.join("h"));
        for d in [&w, &r, &host] {
            std::fs::create_dir_all(d).unwrap();
        }
        let socket = host.join("s");
        let _l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let in_w = w.join("s");
        let _lw = std::os::unix::net::UnixListener::bind(&in_w).unwrap();
        let in_r = r.join("s");
        let _lr = std::os::unix::net::UnixListener::bind(&in_r).unwrap();
        let file = host.join("f");
        std::fs::write(&file, "").unwrap();
        let with = |s: &Path| Policy {
            read: vec![r.clone()],
            write: vec![w.clone()],
            connect_socket: Some(s.to_path_buf()),
            ..Policy::default()
        };
        let named = dir.path().join("w/../h/s");
        let ok = with(&named).validate(None).unwrap();
        assert_eq!(ok.connect_socket(), Some(socket.as_path()));
        assert_eq!(ok.unix_socket(), None);
        assert_eq!(ok.to_policy().connect_socket, Some(socket.clone()));
        let json = serde_json::to_string(&ok.to_policy()).unwrap();
        let back: Policy = serde_json::from_str(&json).unwrap();
        assert_eq!(back.validate(None).unwrap(), ok);
        for bad in [PathBuf::from("h/s"), host.join("missing"), file, in_w, in_r] {
            assert_eq!(problems(&with(&bad), None).len(), 1, "{}", bad.display());
        }
        assert!(
            !serde_json::to_string(&Policy::default())
                .unwrap()
                .contains("connect_socket")
        );
    }

    /// SPEC-0347 AK-1: roots are refused with their entry; links are resolved, duplicates merged.
    #[test]
    fn roots_are_checked_and_resolved() {
        let dir = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let work = base.join("work");
        let home = base.join("home");
        std::fs::create_dir_all(work.join("sub")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let quoted = base.join("a\"b");
        std::fs::create_dir_all(&quoted).unwrap();
        let bad = Policy {
            read: vec![
                PathBuf::from("relative/path"),
                base.join("missing"),
                PathBuf::from("/"),
                quoted,
            ],
            write: vec![home.clone(), base.clone()],
            hosts: vec![],
            listen_loopback: false,
            keychain: false,
            unix_socket: None,
            connect_socket: None,
        };
        let found = problems(&bad, Some(&home));
        let entries: Vec<&str> = found.iter().map(|p| p.entry.as_str()).collect();
        assert_eq!(found.len(), 6, "{found:?}");
        assert!(entries.contains(&"relative/path"));
        assert!(entries.contains(&"/"));
        assert!(
            found
                .iter()
                .filter(|p| p.message.contains("home folder"))
                .count()
                == 2,
            "{found:?}"
        );
        let link = base.join("link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&work, &link).unwrap();
        #[cfg(unix)]
        {
            let ok = Policy {
                read: vec![work.join("sub"), link.clone()],
                write: vec![link.clone(), work.clone()],
                hosts: vec![],
                listen_loopback: false,
                keychain: false,
                unix_socket: None,
                connect_socket: None,
            }
            .validate(Some(&home))
            .unwrap();
            assert_eq!(ok.write(), std::slice::from_ref(&work));
            assert_eq!(ok.read(), [work.join("sub")]);
        }
        let many = Policy {
            read: vec![work.clone(); MAX_ROOTS + 1],
            ..Policy::default()
        };
        assert!(problems(&many, None)[0].message.contains("at most 32"));
    }

    /// SPEC-0387 AK-1: no entry names a cloud metadata address.
    #[test]
    fn metadata_entries_are_refused() {
        for bad in [
            "169.254.169.254",
            "169.254.169.254:80",
            "100.100.100.200:80",
            "169.254.170.2:80",
            "[fd00:ec2::254]",
            "[fd00:ec2::254]:80",
            "metadata",
            "metadata.google.internal:80",
            "Metadata.Google.Internal.",
        ] {
            let p = Policy {
                hosts: vec![bad.into()],
                ..Policy::default()
            };
            let found = problems(&p, None);
            assert_eq!(found.len(), 1, "{bad}");
            assert!(
                found[0].message.contains("cloud metadata address"),
                "{bad}: {found:?}"
            );
        }
    }

    /// SPEC-0347 AK-1: host entries.
    #[test]
    fn hosts_are_parsed_and_refused() {
        let ok = Policy {
            hosts: vec![
                "api.example.com".into(),
                "*.Example.com:8443".into(),
                "10.1.2.3:80".into(),
                "[2001:db8::1]".into(),
                "API.example.com.".into(),
            ],
            ..Policy::default()
        }
        .validate(None)
        .unwrap();
        let shown: Vec<String> = ok.hosts().iter().map(ToString::to_string).collect();
        assert_eq!(
            shown,
            [
                "api.example.com:443",
                "*.example.com:8443",
                "10.1.2.3:80",
                "[2001:db8::1]:443"
            ]
        );
        for bad in [
            "*",
            "*.com",
            "a*b.example.com",
            "https://example.com",
            "example.com/x",
            "example.com:0",
            "example.com:70000",
            "2001:db8::1",
            "-a.example.com",
            "",
        ] {
            let p = Policy {
                hosts: vec![bad.into()],
                ..Policy::default()
            };
            assert_eq!(problems(&p, None).len(), 1, "{bad}");
        }
        let many = Policy {
            hosts: (0..=MAX_HOSTS)
                .map(|i| format!("h{i}.example.com"))
                .collect(),
            ..Policy::default()
        };
        assert!(
            problems(&many, None)
                .iter()
                .any(|p| p.message.contains("at most 64"))
        );
    }

    #[test]
    fn host_rules_match_names_domains_and_addresses() {
        let p = Policy {
            hosts: vec![
                "api.example.com".into(),
                "*.example.org".into(),
                "127.0.0.1:9".into(),
            ],
            ..Policy::default()
        }
        .validate(None)
        .unwrap();
        let any = |h: &str, port: u16| p.hosts().iter().any(|r| r.matches(h, port));
        assert!(any("API.example.com", 443));
        assert!(!any("api.example.com", 80));
        assert!(!any("x.api.example.com", 443));
        assert!(any("a.b.example.org", 443));
        assert!(!any("example.org", 443));
        assert!(!any("badexample.org", 443));
        assert!(any("127.0.0.1", 9));
        assert!(!any("localhost", 9));
        assert!(!any("127.0.0.2", 9));
    }

    /// SPEC-0347 v3.4 AK-12: `listen_loopback` is off unless written, a boolean only, carried into
    /// the validated policy and the launcher's form; an unknown key is refused.
    #[test]
    fn listen_loopback_is_off_unless_written_and_a_boolean() {
        let off: Policy = serde_json::from_str("{}").unwrap();
        assert!(!off.listen_loopback);
        assert!(!off.validate(None).unwrap().listen_loopback());
        assert_eq!(
            serde_json::to_string(&off).unwrap(),
            r#"{"read":[],"write":[],"hosts":[]}"#
        );
        let on: Policy = serde_json::from_str(r#"{"listen_loopback":true}"#).unwrap();
        let valid = on.validate(None).unwrap();
        assert!(valid.listen_loopback());
        assert!(valid.to_policy().listen_loopback);
        assert!(
            serde_json::to_string(&valid.to_policy())
                .unwrap()
                .contains(r#""listen_loopback":true"#)
        );
        for bad in [
            r#"{"listen_loopback":"yes"}"#,
            r#"{"listen_loopback":1}"#,
            r#"{"listen_loopback":null}"#,
            r#"{"listen":true}"#,
            r#"{"listen_all":true}"#,
        ] {
            assert!(serde_json::from_str::<Policy>(bad).is_err(), "{bad}");
        }
    }

    /// SPEC-0347 v3.7 AK-17: `keychain` is off unless written and a boolean; with it the
    /// validated policy names the resolved keychain folder below the home folder, and a missing
    /// home folder or keychain folder is a problem of the entry `keychain`.
    #[test]
    fn keychain_is_off_unless_written_and_needs_the_keychain_folder() {
        let off: Policy = serde_json::from_str("{}").unwrap();
        assert!(!off.keychain);
        assert!(off.validate(None).unwrap().keychain().is_none());
        let dir = tempfile::tempdir().unwrap();
        let home = std::fs::canonicalize(dir.path()).unwrap();
        let on: Policy = serde_json::from_str(r#"{"keychain":true}"#).unwrap();
        let p = problems(&on, None);
        assert_eq!(p[0].entry, "keychain", "{p:?}");
        if !cfg!(target_os = "macos") {
            // Every other system refuses the key, naming it (behaviour 9b).
            assert_eq!(p[0].message, crate::KEYCHAIN_ONLY_MACOS);
            std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
            assert_eq!(
                problems(&on, Some(&home))[0].message,
                crate::KEYCHAIN_ONLY_MACOS
            );
            return;
        }
        let p = problems(&on, Some(&home));
        assert!(p[0].message.contains("Library/Keychains"), "{p:?}");
        std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
        let valid = on.validate(Some(&home)).unwrap();
        assert_eq!(
            valid.keychain(),
            Some(home.join("Library/Keychains").as_path())
        );
        assert!(valid.to_policy().keychain);
        assert!(
            serde_json::to_string(&valid.to_policy())
                .unwrap()
                .contains(r#""keychain":true"#)
        );
        for bad in [
            r#"{"keychain":"yes"}"#,
            r#"{"keychain":1}"#,
            r#"{"keychain":null}"#,
            r#"{"keychains":true}"#,
        ] {
            assert!(serde_json::from_str::<Policy>(bad).is_err(), "{bad}");
        }
    }
}
