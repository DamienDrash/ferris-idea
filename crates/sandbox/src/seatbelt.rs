//! The Seatbelt profile of a policy for `sandbox-exec -p` on macOS (`SPEC-0347` behaviours 5–7).
//! Pure text, built and tested on every system.

use std::path::{Path, PathBuf};

use crate::policy::ValidPolicy;

/// The system locations every sandboxed process may read and execute below on macOS
/// (behaviour 5).
pub const SYSTEM_READ: &[&str] = &[
    "/usr",
    "/bin",
    "/sbin",
    "/System",
    "/Library/Apple",
    "/private/etc",
    "/private/var/select",
    // The time zones: `/usr/share/zoneinfo` and `/usr/share/icu` are links into it. Without it a
    // program with a JavaScript engine stops at its first date (hand test 2026-12-23).
    "/private/var/db/timezone",
];

/// Devices that may be read; `/dev/null` may also be written.
pub const DEVICES: &[&str] = &["/dev/null", "/dev/zero", "/dev/random", "/dev/urandom"];

/// The only Mach services a sandboxed process may look up (behaviour 6).
pub const MACH_SERVICES: &[&str] = &[
    "com.apple.system.opendirectoryd.libinfo",
    "com.apple.system.notification_center",
    "com.apple.logd",
];

/// The Mach services of certificate trust evaluation, looked up only when the policy has hosts
/// (behaviour 6a): without them a TLS client cannot verify a server's certificate.
pub const TRUST_SERVICES: &[&str] = &["com.apple.trustd", "com.apple.trustd.agent"];

/// The profile. `proxy_port` is the allowlist proxy's port, `None` when the policy has no hosts
/// or the port is not chosen yet (then the profile says so in a comment and allows no network).
pub fn profile(policy: &ValidPolicy, proxy_port: Option<u16>) -> String {
    let mut p = String::from(
        "; Ferris IDEA agent sandbox (SPEC-0347)\n(version 1)\n(deny default)\n(allow process-fork)\n(allow signal (target same-sandbox))\n(allow sysctl-read)\n(allow file-read-metadata)\n(allow file-read-data (literal \"/\"))\n",
    );
    let readable: Vec<&Path> = SYSTEM_READ
        .iter()
        .map(Path::new)
        .chain(policy.read().iter().map(PathBuf::as_path))
        .chain(policy.write().iter().map(PathBuf::as_path))
        .collect();
    p.push_str("(allow process-exec");
    for r in &readable {
        p.push_str(&format!(" (subpath {})", quoted(r)));
    }
    p.push_str(")\n(allow file-read*");
    for r in &readable {
        p.push_str(&format!(" (subpath {})", quoted(r)));
    }
    for d in DEVICES {
        p.push_str(&format!(" (literal {})", quoted(Path::new(d))));
    }
    p.push_str(")\n(allow file-write* (literal \"/dev/null\")");
    for w in policy.write() {
        p.push_str(&format!(" (subpath {})", quoted(w)));
    }
    p.push_str(")\n(allow file-ioctl");
    for d in DEVICES {
        p.push_str(&format!(" (literal {})", quoted(Path::new(d))));
    }
    p.push_str(")\n(allow mach-lookup");
    for s in MACH_SERVICES {
        p.push_str(&format!(" (global-name \"{s}\")"));
    }
    p.push_str(")\n");
    p.push_str(PSEUDO_TERMINALS);
    if !policy.hosts().is_empty() {
        // TLS clients check server certificates through the system's trust service; without it
        // every HTTPS request through the proxy fails (behaviour 6a).
        p.push_str(
            "; certificates: trust evaluation for TLS through the proxy\n(allow mach-lookup",
        );
        for s in TRUST_SERVICES {
            p.push_str(&format!(" (global-name \"{s}\")"));
        }
        p.push_str(")\n");
    }
    match (policy.hosts().is_empty(), proxy_port) {
        (true, _) => p.push_str("; network: none\n"),
        (false, Some(port)) => p.push_str(&format!(
            "; network: only the allowlist proxy\n(allow network-outbound (remote tcp \"localhost:{port}\"))\n"
        )),
        (false, None) => {
            p.push_str("; network: only the allowlist proxy, its port is chosen at launch\n")
        }
    }
    if policy.listen_loopback() {
        p.push_str(LISTEN_LOOPBACK);
    }
    if let Some(dir) = policy.keychain() {
        p.push_str(&keychain_rules(dir));
    }
    if let Some(socket) = policy.unix_socket() {
        p.push_str(&socket_rules(socket));
    }
    if let Some(socket) = policy.connect_socket() {
        p.push_str(&connect_rules(socket));
    }
    p
}

/// The rule of `connect_socket` (behaviour 9d, v3.11): connecting to exactly the host's one
/// socket, written literally; no bind, no file right on it or its folder.
pub fn connect_rules(socket: &Path) -> String {
    let s = quoted(socket);
    format!(
        "; the host's socket: connect only, exactly this one path (connect_socket, SPEC-0347 behaviour 9d)\n(allow network-outbound (remote unix-socket (path-literal {s})))\n"
    )
}

/// The rules of `unix_socket` (behaviour 9c, v3.10): binding and connecting to exactly this one
/// path, written literally; every other Unix socket stays denied, and no rule names the keychain
/// or its security server. Creating the socket file is a write below its write root already.
pub fn socket_rules(socket: &Path) -> String {
    let s = quoted(socket);
    format!(
        "; Unix socket: exactly this one path (unix_socket, SPEC-0347 behaviour 9c)\n(allow network-bind (local unix-socket (path-literal {s})))\n(allow network-outbound (remote unix-socket (path-literal {s})))\n"
    )
}

/// The rules of `keychain` (behaviour 9b, v3.7): the security server, and reading and writing
/// the keychain files directly in `dir` (`<home>/Library/Keychains`: `login.keychain-db` and the
/// temporary files beside it whose names start with it) and their lock files `.fl<hex>`; no
/// subfolder (the data protection keychain) and nothing else of that folder. `/usr/bin/security`
/// runs already, being below `/usr`. The smallest set with which `/usr/bin/security` reads and
/// adds an item (own tests, macOS 27).
pub fn keychain_rules(dir: &Path) -> String {
    let d = regex_literal(&dir.to_string_lossy());
    format!(
        "; keychain: the person's login keychain through the security server (keychain, SPEC-0347 behaviour 9b)\n(allow mach-lookup (global-name \"com.apple.SecurityServer\"))\n(allow file-read* file-write* (regex #\"^{d}/[^/]+\\.keychain-db\" #\"^{d}/\\.fl[0-9A-F]+$\"))\n"
    )
}

/// `text` as a Seatbelt regular expression that matches it literally: every character but a
/// letter, a digit and `/` behind a backslash. Validation keeps `"`, `\` and control characters
/// out of the path.
fn regex_literal(text: &str) -> String {
    let mut s = String::new();
    for c in text.chars() {
        if !(c.is_ascii_alphanumeric() || c == '/') {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

/// The rules for pseudo-terminals (behaviour 6b, v3.9, the owner's decision of 2026-12-08): the
/// process may create new pairs through `/dev/ptmx` and use the terminals it created, and no other
/// terminal. The kernel gives a process that creates a pair through `/dev/ptmx` the sandbox
/// extension `com.apple.sandbox.pty` for that pair's `/dev/ttys<n>`; the rule for the terminals
/// requires it, so a terminal of the person (or of another process) stays closed, and `/dev/tty`
/// is not allowed. Listing `/dev` (names only) lets `ttyname` find the new terminal's name. In
/// every profile: a pair of its own reaches nothing outside the sandbox. The smallest set with
/// which `script`, `stty` and `tty` work in a new pair (own tests, macOS 27): without
/// `pseudo-tty` or without any of reading, writing and `ioctl` on `/dev/ptmx` `openpty` fails,
/// without `ioctl` on the terminal `stty` fails.
pub const PSEUDO_TERMINALS: &str = "; pseudo-terminals: new pairs of its own only (SPEC-0347 behaviour 6b)\n(allow pseudo-tty)\n(allow file-read* file-write* file-ioctl (literal \"/dev/ptmx\"))\n(allow file-read* file-write* file-ioctl (require-all (regex #\"^/dev/ttys[0-9]+$\") (extension \"com.apple.sandbox.pty\")))\n(allow file-read-data (literal \"/dev\"))\n";

/// The rules of `listen_loopback` (behaviour 9a): TCP only, on this machine's own addresses.
/// Seatbelt's `localhost` is the only address it can name and, for `bind` and `listen`, matches
/// every address of this machine, `0.0.0.0` included; for `connect` it matches the machine's own
/// addresses and nothing beyond them (own tests, macOS 27). No narrower rule can be written.
pub const LISTEN_LOOPBACK: &str = "; listening: TCP on this machine's own addresses (listen_loopback, SPEC-0347 behaviour 9a)\n(allow network-bind (local tcp \"localhost:*\"))\n(allow network-inbound (local tcp \"localhost:*\"))\n(allow network-outbound (remote tcp \"localhost:*\"))\n";

/// A path as an SBPL string literal. Validation keeps `"`, `\` and control characters out of
/// roots, so quoting is enough; the escapes are kept as a second line of defence.
pub(crate) fn quoted(path: &Path) -> String {
    let mut s = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            c if c.is_control() => {}
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Policy;

    /// SPEC-0347 AK-2.
    #[test]
    fn profile_denies_by_default_and_allows_only_the_policy() {
        let dir = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let (r, w) = (base.join("r"), base.join("w"));
        std::fs::create_dir_all(&r).unwrap();
        std::fs::create_dir_all(&w).unwrap();
        let none = Policy {
            read: vec![r.clone()],
            write: vec![w.clone()],
            hosts: vec![],
            listen_loopback: false,
            keychain: false,
            unix_socket: None,
            connect_socket: None,
        }
        .validate(None)
        .unwrap();
        let text = profile(&none, Some(1234));
        assert!(text.contains("(version 1)\n(deny default)\n"), "{text}");
        let write_line = text
            .lines()
            .find(|l| l.starts_with("(allow file-write*"))
            .unwrap();
        assert_eq!(
            write_line,
            format!(
                "(allow file-write* (literal \"/dev/null\") (subpath \"{}\"))",
                w.display()
            )
        );
        assert_eq!(text.matches("(allow file-write*").count(), 1);
        assert!(text.contains(&format!("(subpath \"{}\")", r.display())));
        let mach = text
            .lines()
            .find(|l| l.starts_with("(allow mach-lookup"))
            .unwrap();
        assert_eq!(mach.matches("global-name").count(), 3);
        assert!(!text.contains("com.apple.trustd"), "{text}");
        assert!(!text.contains("network-outbound"), "{text}");
        assert!(!text.contains("(allow network"), "{text}");

        let hosts = Policy {
            write: vec![w.clone()],
            hosts: vec!["api.example.com".into()],
            ..Policy::default()
        }
        .validate(None)
        .unwrap();
        let text = profile(&hosts, Some(4321));
        let net: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("(allow network"))
            .collect();
        assert_eq!(
            net,
            ["(allow network-outbound (remote tcp \"localhost:4321\"))"]
        );
        assert!(!profile(&hosts, None).contains("(allow network"));
        // Trust evaluation only with hosts, and exactly its two services (behaviour 6a).
        let trust: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("com.apple.trustd"))
            .collect();
        assert_eq!(
            trust,
            [
                "(allow mach-lookup (global-name \"com.apple.trustd\") (global-name \"com.apple.trustd.agent\"))"
            ]
        );
        assert!(!text.contains("com.apple.SecurityServer"), "{text}");
        assert_eq!(quoted(Path::new("/a\"b\\c")), "\"/a\\\"b\\\\c\"");
    }

    /// SPEC-0347 v3.9 AK-20: every profile, with or without hosts, allows new pseudo-terminal
    /// pairs, and a terminal device only with the extension the kernel gives for a pair the
    /// process created; `/dev/tty` and the terminals without that extension are never named.
    #[test]
    fn profile_allows_only_pseudo_terminals_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let w = std::fs::canonicalize(dir.path()).unwrap();
        for hosts in [vec![], vec!["api.example.com".to_owned()]] {
            let p = Policy {
                write: vec![w.clone()],
                hosts,
                ..Policy::default()
            }
            .validate(None)
            .unwrap();
            let text = profile(&p, Some(4321));
            assert_eq!(text.matches(PSEUDO_TERMINALS).count(), 1, "{text}");
            assert!(!text.contains("\"/dev/tty\""), "{text}");
            let ttys: Vec<&str> = text.lines().filter(|l| l.contains("/dev/ttys")).collect();
            assert_eq!(
                ttys,
                [
                    "(allow file-read* file-write* file-ioctl (require-all (regex #\"^/dev/ttys[0-9]+$\") (extension \"com.apple.sandbox.pty\")))"
                ]
            );
            let dev: Vec<&str> = text
                .lines()
                .filter(|l| l.contains("(literal \"/dev\")"))
                .collect();
            assert_eq!(dev, ["(allow file-read-data (literal \"/dev\"))"]);
        }
    }

    /// SPEC-0347 v3.4 AK-12: `listen_loopback` adds exactly the three TCP rules on `localhost`,
    /// with or without hosts; without it the profile has none of them.
    #[test]
    fn listen_loopback_adds_only_tcp_on_localhost() {
        let dir = tempfile::tempdir().unwrap();
        let w = std::fs::canonicalize(dir.path()).unwrap();
        let rules = |hosts: Vec<String>, listen: bool| {
            let p = Policy {
                write: vec![w.clone()],
                hosts,
                listen_loopback: listen,
                keychain: false,
                ..Policy::default()
            }
            .validate(None)
            .unwrap();
            let text = profile(&p, Some(4321));
            text.lines()
                .filter(|l| l.contains("(allow network"))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let listen = [
            "(allow network-bind (local tcp \"localhost:*\"))",
            "(allow network-inbound (local tcp \"localhost:*\"))",
            "(allow network-outbound (remote tcp \"localhost:*\"))",
        ];
        assert_eq!(rules(vec![], true), listen);
        let with_hosts = rules(vec!["api.example.com".into()], true);
        assert_eq!(
            with_hosts[0],
            "(allow network-outbound (remote tcp \"localhost:4321\"))"
        );
        assert_eq!(with_hosts[1..], listen);
        assert!(rules(vec![], false).is_empty());
        assert!(
            !rules(vec!["api.example.com".into()], false)
                .iter()
                .any(|l| l.contains("bind") || l.contains("inbound"))
        );
        for l in listen {
            assert!(!l.contains(" ip ") && !l.contains("udp"), "TCP only: {l}");
        }
    }

    /// SPEC-0347 v3.10 AK-21: `unix_socket` adds exactly the bind and connect rules for its one
    /// literal path, and nothing of the keychain; without it the profile names no Unix socket.
    #[test]
    fn unix_socket_adds_only_its_one_path() {
        let dir = tempfile::tempdir().unwrap();
        let w = std::fs::canonicalize(dir.path()).unwrap();
        let text = |socket: Option<PathBuf>| {
            let p = Policy {
                write: vec![w.clone()],
                hosts: vec!["api.anthropic.com".into()],
                unix_socket: socket,
                ..Policy::default()
            }
            .validate(None)
            .unwrap();
            profile(&p, Some(4321))
        };
        let off = text(None);
        assert!(!off.contains("unix-socket"), "{off}");
        let on = text(Some(w.join("adapter.sock")));
        let added: Vec<&str> = on.lines().filter(|l| !off.contains(*l)).collect();
        let s = w.join("adapter.sock").display().to_string();
        assert_eq!(
            added[1..],
            [
                format!("(allow network-bind (local unix-socket (path-literal \"{s}\")))"),
                format!("(allow network-outbound (remote unix-socket (path-literal \"{s}\")))"),
            ]
        );
        assert!(
            !on.contains("SecurityServer") && !on.contains("Keychains"),
            "{on}"
        );
    }

    /// SPEC-0347 v3.11 AK-22: `connect_socket` adds exactly one connect rule for its literal
    /// path: no bind, no file right; without it the profile names no Unix socket.
    #[cfg(unix)]
    #[test]
    fn connect_socket_adds_only_a_connect_to_its_one_path() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let w = base.join("w");
        std::fs::create_dir_all(&w).unwrap();
        let socket = base.join("h.sock");
        let _l = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let text = |connect: Option<PathBuf>| {
            let p = Policy {
                write: vec![w.clone()],
                connect_socket: connect,
                ..Policy::default()
            }
            .validate(None)
            .unwrap();
            profile(&p, None)
        };
        let off = text(None);
        assert!(!off.contains("unix-socket"), "{off}");
        let on = text(Some(socket.clone()));
        let added: Vec<&str> = on.lines().filter(|l| !off.contains(*l)).collect();
        let s = socket.display().to_string();
        assert_eq!(
            added[1..],
            [format!(
                "(allow network-outbound (remote unix-socket (path-literal \"{s}\")))"
            )]
        );
        assert!(!on.contains("network-bind"), "{on}");
        assert!(!on.contains(&format!("(literal \"{s}\")")), "{on}");
    }

    /// SPEC-0347 v3.7 AK-17: `keychain` adds exactly the security server and the login
    /// keychain's file and lock files, the folder's path written literally; without it the
    /// profile has none of them.
    #[test]
    fn keychain_adds_only_the_security_server_and_the_login_keychain() {
        if !cfg!(target_os = "macos") {
            // Validation refuses the key on every other system (behaviour 9b).
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let home = std::fs::canonicalize(dir.path()).unwrap().join("a.b-c");
        std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
        let text = |keychain: bool| {
            let p = Policy {
                keychain,
                ..Policy::default()
            }
            .validate(Some(&home))
            .unwrap();
            profile(&p, None)
        };
        let off = text(false);
        assert!(
            !off.contains("SecurityServer") && !off.contains("Keychains"),
            "{off}"
        );
        let on = text(true);
        let added: Vec<&str> = on.lines().filter(|l| !off.contains(*l)).collect();
        let k = regex_literal(&home.join("Library/Keychains").to_string_lossy());
        assert!(k.contains("a\\.b\\-c/Library/Keychains"), "{k}");
        assert_eq!(
            added[1..],
            [
                "(allow mach-lookup (global-name \"com.apple.SecurityServer\"))".to_owned(),
                format!(
                    "(allow file-read* file-write* (regex #\"^{k}/[^/]+\\.keychain-db\" #\"^{k}/\\.fl[0-9A-F]+$\"))"
                ),
            ]
        );
    }
}
