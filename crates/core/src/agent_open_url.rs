//! A web address a hosted agent asks to open (`SPEC-0348` v5.3 behaviour 44, `SPEC-0347` v3.6
//! behaviour 16): inside its sandbox an agent may not launch programs, so a sign-in that opens
//! the browser (`open <url>` on macOS, `xdg-open <url>` or `$BROWSER` on Linux) would never
//! appear. The host puts a stand-in named `open` and `xdg-open` first on the agent's `PATH`; it
//! launches nothing, it only writes the address into a folder of the agent's private temporary
//! folder. The host takes it from there, checks it, and the window shows it; only the person's
//! click opens it in the system browser.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The folder below the agent's private temporary folder that holds the stand-ins and requests.
pub const CHANNEL_DIR: &str = ".ferris-idea-open";
/// The longest address, in bytes; a longer request is refused.
pub const MAX_URL_BYTES: usize = 4096;
/// The most addresses the host takes from one agent in [`RATE_WINDOW`].
pub const RATE_MAX: usize = 5;
/// See [`RATE_MAX`].
pub const RATE_WINDOW: Duration = Duration::from_secs(60);
/// The most requests read in one look at the folder; the rest wait for the next.
const PER_SCAN: usize = 16;

/// The stand-ins' folder and the requests' folder of one agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// Goes first on the agent's `PATH`; holds `open` and `xdg-open`.
    pub bin: PathBuf,
    /// Where the stand-ins put each address, one file per request.
    pub requests: PathBuf,
}

/// The stand-in script for requests folder `requests` (owner-only, below the agent's private
/// temporary folder). It takes exactly one argument that does not start with `-`.
pub fn shim_script(requests: &Path) -> String {
    format!(
        r#"#!/bin/sh
# Ferris IDEA (SPEC-0348 behaviour 44): inside the agent sandbox no program is launched. This
# stand-in hands one web address to Ferris IDEA, which shows it to the person to open.
PATH=/usr/bin:/bin
export PATH
if [ "$#" -ne 1 ]; then
  echo "ferris-idea: only one web address is passed on to Ferris IDEA" >&2
  exit 1
fi
case "$1" in
  -*) echo "ferris-idea: only one web address is passed on to Ferris IDEA" >&2; exit 1 ;;
esac
d='{}'
t=$(mktemp "$d/.part.XXXXXXXX") || exit 1
printf '%s' "$1" > "$t" || exit 1
mv "$t" "$d/req.${{t##*.part.}}" || exit 1
echo "ferris-idea: Ferris IDEA shows this address to the person to open" >&2
exit 0
"#,
        requests.display()
    )
}

/// Creates the channel below `tmp` (the agent's private temporary folder): both folders
/// owner-only, the stand-ins `open` and `xdg-open` owner-only executable.
pub fn prepare(tmp: &Path) -> std::io::Result<Channel> {
    // The stand-ins are shell scripts; without them an agent would open addresses unasked.
    if cfg!(not(unix)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "hosted agents need macOS or Linux for now",
        ));
    }
    let base = tmp.join(CHANNEL_DIR);
    let bin = base.join("bin");
    let requests = base.join("requests");
    if requests.to_string_lossy().contains(['\'', '\n']) {
        return Err(std::io::Error::other(
            "the temporary folder's path cannot be written into the stand-in",
        ));
    }
    for d in [&base, &bin, &requests] {
        crate::private_fs::create_dir(d)?;
    }
    let script = shim_script(&requests);
    for name in ["open", "xdg-open"] {
        let p = bin.join(name);
        std::fs::write(&p, &script)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(Channel { bin, requests })
}

/// The agent's `PATH`: the stand-ins first, then `path` (or `/usr/bin:/bin` without one).
pub fn agent_path(channel: &Channel, path: Option<&std::ffi::OsStr>) -> std::ffi::OsString {
    let mut out = channel.bin.clone().into_os_string();
    out.push(":");
    match path.filter(|p| !p.is_empty()) {
        Some(p) => out.push(p),
        None => out.push("/usr/bin:/bin"),
    }
    out
}

/// Takes the requests waiting in `requests` (at most [`PER_SCAN`]): each file `req.*` is removed;
/// a regular file of at most [`MAX_URL_BYTES`] gives its text, anything else a refusal.
pub fn take_requests(requests: &Path) -> Vec<Result<String, String>> {
    let Ok(dir) = std::fs::read_dir(requests) else {
        return Vec::new();
    };
    let mut names: Vec<PathBuf> = dir
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("req."))
        .map(|e| e.path())
        .collect();
    names.sort();
    names.truncate(PER_SCAN);
    names
        .into_iter()
        .map(|p| {
            let meta = std::fs::symlink_metadata(&p);
            let got = match meta {
                Ok(m) if m.is_file() && m.len() <= MAX_URL_BYTES as u64 => std::fs::read(&p)
                    .map_err(|e| format!("the request cannot be read: {e}"))
                    .and_then(|b| {
                        String::from_utf8(b).map_err(|_| "the address is not UTF-8".to_owned())
                    }),
                Ok(m) if m.is_file() => {
                    Err(format!("the address is longer than {MAX_URL_BYTES} bytes"))
                }
                _ => Err("the request is not a plain file".to_owned()),
            };
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
                let _ = std::fs::remove_dir_all(&p);
            } else {
                let _ = std::fs::remove_file(&p);
            }
            got
        })
        .collect()
}

/// An address that passed [`check_url`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OpenRequest {
    /// The whole address, as the agent gave it.
    pub url: String,
    /// Its host, as the window names it.
    pub host: String,
    /// When the host took it (Unix seconds).
    pub time: u64,
}

/// Checks an address an agent asks to open: `https://` with a host name; `http://` only to
/// `localhost`, `127.0.0.1` or `[::1]` with a port, and only when the agent may listen on
/// loopback (`listen_loopback`); no user part, no control character, space or non-ASCII
/// character, at most [`MAX_URL_BYTES`]. Answers the host, or why not.
pub fn check_url(url: &str, listen_loopback: bool) -> Result<String, String> {
    if url.len() > MAX_URL_BYTES {
        return Err(format!("the address is longer than {MAX_URL_BYTES} bytes"));
    }
    if url.is_empty() {
        return Err("the address is empty".into());
    }
    if !url.bytes().all(|b| (0x21..0x7f).contains(&b) && b != b'\\') {
        return Err("the address has a space, a control character, a backslash or a character outside ASCII".into());
    }
    let lower = url.to_ascii_lowercase();
    let (https, rest) = if let Some(r) = lower.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = lower.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(
            "only https:// addresses are opened (and http:// to the agent's own loopback listener)"
                .into(),
        );
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err("the address has a user part".into());
    }
    let (host, port) = split_port(authority)?;
    if https {
        if !is_dns_name(host) {
            return Err("an https:// address must name a host by its domain name".into());
        }
        if host == "localhost" || host.ends_with(".localhost") {
            return Err("an https:// address to this machine is not opened".into());
        }
        return Ok(host.to_owned());
    }
    if !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
        return Err("a plain http:// address is opened only to this machine's loopback".into());
    }
    if port.is_none() {
        return Err("a plain http:// address to loopback must name the port".into());
    }
    if !listen_loopback {
        return Err(
            "a plain http:// address to loopback is opened only for an agent with listen_loopback"
                .into(),
        );
    }
    Ok(host.to_owned())
}

fn split_port(authority: &str) -> Result<(&str, Option<u16>), String> {
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let end = after
            .find(']')
            .ok_or_else(|| "the address's host is malformed".to_owned())?;
        let host = &authority[..end + 2];
        match &after[end + 1..] {
            "" => (host, None),
            p => (host, Some(p.strip_prefix(':').unwrap_or("x"))),
        }
    } else {
        match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    let port = match port {
        None => None,
        Some(p) => match p.parse::<u16>() {
            Ok(n) if n > 0 && p.bytes().all(|b| b.is_ascii_digit()) => Some(n),
            _ => return Err("the address's port is not 1–65535".into()),
        },
    };
    if host.is_empty() {
        return Err("the address names no host".into());
    }
    Ok((host, port))
}

fn is_dns_name(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && !labels
            .last()
            .is_some_and(|t| t.bytes().all(|b| b.is_ascii_digit()))
}

/// At most [`RATE_MAX`] addresses per [`RATE_WINDOW`].
#[derive(Debug, Default)]
pub struct RateLimit {
    taken: std::collections::VecDeque<Instant>,
}

impl RateLimit {
    /// Whether one more address may be taken now; counts it when so.
    pub fn take(&mut self, now: Instant) -> bool {
        while self
            .taken
            .front()
            .is_some_and(|t| now.duration_since(*t) >= RATE_WINDOW)
        {
            self.taken.pop_front();
        }
        if self.taken.len() >= RATE_MAX {
            return false;
        }
        self.taken.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0348` v5.3 AK-16: which addresses are taken and which are refused.
    #[test]
    fn only_https_and_the_agents_own_loopback_are_taken() {
        let google = "https://accounts.google.com/o/oauth2/auth?redirect_uri=http%3A%2F%2Flocalhost%3A52028%2Fauth%2Fcallback&state=X";
        assert_eq!(check_url(google, false).unwrap(), "accounts.google.com");
        assert_eq!(
            check_url("HTTPS://Example.TEST:8443/a#b", false).unwrap(),
            "example.test"
        );
        assert_eq!(
            check_url("http://localhost:52028/auth/callback", true).unwrap(),
            "localhost"
        );
        assert_eq!(
            check_url("http://127.0.0.1:9/x", true).unwrap(),
            "127.0.0.1"
        );
        assert_eq!(check_url("http://[::1]:9/x", true).unwrap(), "[::1]");
        for (bad, loopback) in [
            ("http://localhost:52028/auth/callback", false),
            ("http://localhost/x", true),
            ("http://example.com/", true),
            ("http://10.0.0.1:80/", true),
            ("file:///etc/passwd", true),
            ("javascript:alert(1)", true),
            ("vscode://open?x", true),
            ("x-apple.systempreferences:com.apple", true),
            ("https://user:pw@example.com/", true),
            ("https://example.com evil", true),
            ("https://exämple.com/", true),
            ("https://example.com\\@evil.test/", true),
            ("https://localhost/", true),
            ("https://127.0.0.1/", true),
            ("https://intranet/", true),
            ("https://example.com:0/", true),
            ("https://example.com:99999/", true),
            ("https:///path", true),
            ("", true),
            ("-a Safari", true),
        ] {
            assert!(check_url(bad, loopback).is_err(), "{bad} should be refused");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_BYTES));
        assert!(check_url(&long, false).is_err());
    }

    /// `SPEC-0348` v5.3 AK-16: at most five addresses a minute.
    #[test]
    fn requests_are_rate_limited() {
        let mut r = RateLimit::default();
        let t0 = Instant::now();
        for _ in 0..RATE_MAX {
            assert!(r.take(t0));
        }
        assert!(!r.take(t0 + Duration::from_secs(59)));
        assert!(r.take(t0 + RATE_WINDOW));
    }

    /// `SPEC-0348` v5.3 AK-16: the stand-in hands exactly one address over, refuses flags and
    /// several arguments, and the host takes each request once; odd entries are removed.
    #[cfg(unix)]
    #[test]
    fn the_stand_in_hands_one_address_to_the_host() {
        let tmp = std::env::temp_dir().join(format!(
            "ferris-idea-open-url-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let ch = prepare(&tmp).unwrap();
        let run = |name: &str, args: &[&str]| {
            std::process::Command::new(ch.bin.join(name))
                .args(args)
                .env_clear()
                .output()
                .unwrap()
                .status
                .success()
        };
        assert!(run("open", &["https://example.test/sign-in?a=1&b='2'"]));
        assert!(run("xdg-open", &["https://example.test/two"]));
        assert!(!run("open", &["-a", "Safari"]));
        assert!(!run("open", &["-R"]));
        assert!(!run("open", &[]));
        assert!(!run("open", &["https://a.test", "https://b.test"]));
        let mut got: Vec<String> = take_requests(&ch.requests)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        got.sort();
        assert_eq!(
            got,
            [
                "https://example.test/sign-in?a=1&b='2'",
                "https://example.test/two"
            ]
        );
        assert!(take_requests(&ch.requests).is_empty());
        std::fs::write(ch.requests.join("req.big"), "x".repeat(MAX_URL_BYTES + 1)).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", ch.requests.join("req.link")).unwrap();
        let got = take_requests(&ch.requests);
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(Result::is_err), "{got:?}");
        assert_eq!(std::fs::read_dir(&ch.requests).unwrap().count(), 0);
        assert_eq!(
            agent_path(&ch, Some("/usr/bin".as_ref())),
            std::ffi::OsString::from(format!("{}:/usr/bin", ch.bin.display()))
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
