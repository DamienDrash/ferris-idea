//! Hosts a person allowed, per project, kept outside the project beside its trust (`SPEC-0395` behaviours 13 to 15). Only the
//! preview's question to a person may call [`allow`]: no tool, no setting of the project and no page (AK-7).

use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use ferris_idea_core::{file_lock, user_config_dir, write_atomic};
use ferris_idea_http::{Target, parse_url};
use ferris_idea_sandbox::proxy::{is_metadata, local_or_private};

/// The file in the user's settings folder.
pub const FILE: &str = "preview-hosts.json";

/// Scheme, name and port together; nothing else is ever allowed, no pattern either.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Host {
    tls: bool,
    /// In lower case; an IPv6 address without brackets.
    name: String,
    port: u16,
}

impl fmt::Display for Host {
    /// The full name, as a person is asked for it: always with the port.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let scheme = if self.tls { "https" } else { "http" };
        if self.name.contains(':') {
            write!(f, "{scheme}://[{}]:{}", self.name, self.port)
        } else {
            write!(f, "{scheme}://{}:{}", self.name, self.port)
        }
    }
}

impl Host {
    /// Host and path of an address; `None` for one that names no single host in plain characters. A name in another script
    /// has to be written as it is looked up (`xn--…`), so that what a person reads is what is asked.
    pub fn of(address: &str) -> Option<(Self, Target)> {
        let mut target = parse_url(address).ok()?;
        let rest = address.split_once("://")?.1;
        let authority = rest.split(['/', '?', '#']).next()?;
        // Name and password before the host are a way to look like another one.
        if authority.contains('@') || target.port == 0 {
            return None;
        }
        let name = target.host.to_ascii_lowercase();
        let plain =
            |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_');
        let is_v6 = authority.starts_with('[') && matches!(name.parse(), Ok(IpAddr::V6(_)));
        let is_name = !name.is_empty()
            && !authority.starts_with('[')
            && name.bytes().all(plain)
            && !name.starts_with('.')
            && !name.ends_with('.');
        if !is_v6 && !is_name {
            return None;
        }
        target.host.clone_from(&name);
        let host = Self {
            tls: target.tls,
            name,
            port: target.port,
        };
        Some((host, target))
    }

    /// Whether a connection for this host may go to `ip` (behaviour 14): an address that was allowed as such only to itself,
    /// `localhost` only to this computer, any other name only to a public address. A cloud's metadata address never.
    pub fn may_lead_to(&self, ip: IpAddr) -> bool {
        if is_metadata(ip) {
            return false;
        }
        if let Ok(own) = self.name.parse::<IpAddr>() {
            return own == ip;
        }
        if self.name == "localhost" || self.name.ends_with(".localhost") {
            return ip.is_loopback();
        }
        !local_or_private(ip)
    }
}

/// Where the permissions are kept.
pub fn file() -> Option<PathBuf> {
    user_config_dir().map(|d| d.join(FILE))
}

type Kept = BTreeMap<PathBuf, Vec<String>>;

fn load(file: &Path) -> Result<Kept, String> {
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::new()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

fn real(root: &Path) -> Result<PathBuf, String> {
    root.canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))
}

/// Reads, changes and writes under a lock, so that a permission taken back in another window does not return.
fn change(file: &Path, root: &Path, with: impl FnOnce(&mut Vec<String>)) -> Result<(), String> {
    let root = real(root)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let _held = file_lock::beside(file)?;
    let mut kept = load(file)?;
    let mut hosts = kept.remove(&root).unwrap_or_default();
    with(&mut hosts);
    hosts.sort();
    hosts.dedup();
    if !hosts.is_empty() {
        kept.insert(root, hosts);
    }
    let text = serde_json::to_string_pretty(&kept).map_err(|e| e.to_string())?;
    write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Remembers that a person allowed `host` for the project at `root`.
pub fn allow(file: &Path, root: &Path, host: &Host) -> Result<(), String> {
    change(file, root, |hosts| hosts.push(host.to_string()))
}

/// Takes the permission back; it holds from the next request on.
pub fn take_back(file: &Path, root: &Path, host: &Host) -> Result<(), String> {
    let gone = host.to_string();
    change(file, root, |hosts| hosts.retain(|h| *h != gone))
}

/// The hosts allowed for the project at `root`. A file that cannot be read allows none.
pub fn allowed(file: &Path, root: &Path) -> Result<Vec<Host>, String> {
    let mut kept = load(file)?;
    let hosts = kept.remove(&real(root)?).unwrap_or_default();
    Ok(hosts
        .iter()
        .filter_map(|h| Host::of(h).map(|(host, _)| host))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(address: &str) -> Host {
        Host::of(address).unwrap().0
    }

    #[test]
    fn a_host_is_scheme_name_and_port_and_reads_as_it_is_asked() {
        for (address, shown) in [
            ("http://localhost:5173/a?b", "http://localhost:5173"),
            ("http://LocalHost", "http://localhost:80"),
            ("https://example.com", "https://example.com:443"),
            ("http://[::1]:3000/", "http://[::1]:3000"),
        ] {
            assert_eq!(host(address).to_string(), shown);
            assert_eq!(host(shown), host(address));
        }
        for no in [
            "example.com",
            "ftp://example.com/",
            "http://",
            "http:///x",
            "http://*.example.com/",
            "http://example.com@evil.test/",
            "http://user:pw@example.com/",
            "http://exämple.com/",
            "http://a b/",
            "http://a\\b/",
            "http://example.com./",
            "http://[example.com]/",
            "http://localhost:0/",
            "http://localhost:99999/",
            "ferris-preview://project/",
        ] {
            assert!(Host::of(no).is_none(), "{no}");
        }
    }

    /// `SPEC-0395` AK-6, the address a name leads to.
    #[test]
    fn a_name_leads_only_where_its_kind_of_host_may() {
        let to = |h: &str, ip: &str| host(h).may_lead_to(ip.parse().unwrap());
        assert!(to("http://localhost:1", "127.0.0.1") && to("http://localhost:1", "::1"));
        assert!(to("http://192.168.1.5", "192.168.1.5") && to("http://[::1]", "::1"));
        assert!(to("https://example.com", "93.184.216.34"));
        for (h, ip) in [
            ("http://localhost", "93.184.216.34"),
            ("http://localhost", "192.168.1.5"),
            ("http://192.168.1.5", "192.168.1.6"),
            // Other spellings of 127.0.0.1 that a system's lookup understands.
            ("http://127.1", "127.0.0.1"),
            ("http://2130706433", "127.0.0.1"),
            ("https://example.com", "127.0.0.1"),
            ("https://example.com", "10.0.0.1"),
            ("https://example.com", "::1"),
            ("https://example.com", "::ffff:127.0.0.1"),
            ("https://example.com", "fd00::1"),
            ("https://example.com", "169.254.169.254"),
            ("http://169.254.169.254", "169.254.169.254"),
        ] {
            assert!(!to(h, ip), "{h} {ip}");
        }
    }

    /// `SPEC-0395` AK-6, AK-7: per project, taken back at once, outside the project, and a broken file allows nothing.
    #[test]
    fn a_permission_holds_for_one_project_until_it_is_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings").join(FILE);
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        for d in [&a, &b] {
            std::fs::create_dir(d).unwrap();
        }
        let (one, two) = (host("http://localhost:5173"), host("https://example.com"));
        assert_eq!(allowed(&file, &a), Ok(vec![]));
        for h in [&one, &two, &one] {
            allow(&file, &a, h).unwrap();
        }
        assert_eq!(allowed(&file, &a), Ok(vec![one.clone(), two.clone()]));
        assert_eq!(allowed(&file, &b), Ok(vec![]));
        std::fs::write(b.join(FILE), std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            allowed(&file, &b),
            Ok(vec![]),
            "a file of the project says nothing"
        );
        take_back(&file, &a, &one).unwrap();
        assert_eq!(allowed(&file, &a), Ok(vec![two]));
        std::fs::write(&file, "{").unwrap();
        assert!(allowed(&file, &a).is_err());
    }
}
