//! Git credentials from the vault (`SPEC-0353` v4 behaviour 12c, ADR-0033 D2 form 2).
//!
//! For one Git command Ferris IDEA starts, a [`Session`] listens on a local socket in a new private
//! folder and answers Git's credential request **once**, only for the token handed to that command
//! and only for the remote's protocol and `host:port`. Git reaches it through Ferris IDEA's own
//! credential helper ([`helper_main`], `ferris-idea vault git-credential get`), set on the command
//! line of that invocation only after an empty `credential.helper` that drops the user's helpers.
//! The value is never in an argument, an environment variable or a file; the token is.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::VaultError;

/// The environment variable naming the session's socket.
pub const SOCKET_ENV: &str = "FERRIS_IDEA_GIT_CREDENTIAL_SOCKET";
/// The environment variable holding the session's one-time token.
pub const TOKEN_ENV: &str = "FERRIS_IDEA_GIT_CREDENTIAL_TOKEN";
/// The user name given when Git asks without one; hosts that take a token as the password accept
/// any name.
pub const DEFAULT_USERNAME: &str = "x-access-token";
/// Environment variables removed from a Git command with a vault credential: traces that could
/// print an `Authorization` header.
pub const REMOVED_ENV: &[&str] = &[
    "GIT_TRACE",
    "GIT_TRACE_CURL",
    "GIT_TRACE_CURL_NO_DATA",
    "GIT_TRACE_PACKET",
    "GIT_CURL_VERBOSE",
];
/// The longest request or answer read from the socket or Git.
const MAX_MESSAGE: u64 = 64 * 1024;

/// The remote a vault credential is for: protocol, host in lower case and port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    /// `https`, or `http` to this machine only.
    pub protocol: String,
    /// Host name or IPv4 address in lower case.
    pub host: String,
    /// Port, the protocol's default when the URL names none.
    pub port: u16,
}

impl Remote {
    /// The remote of the Git URL `url`, or why it takes no vault credential: only `https://`, and
    /// `http://` to `localhost` or `127.0.0.1`; never a URL that already carries a password.
    pub fn from_url(url: &str) -> Result<Self, VaultError> {
        let refuse = |m: String| Err(VaultError::Refused(m));
        let url = url.trim();
        let Some((scheme, rest)) = url.split_once("://") else {
            return refuse(
                "only an https:// remote takes a credential from the vault; SSH keys are not in the vault yet".into(),
            );
        };
        let protocol = scheme.to_ascii_lowercase();
        if protocol != "https" && protocol != "http" {
            return refuse(format!(
                "only an https:// remote takes a credential from the vault, not {protocol}://"
            ));
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host_port = match authority.rsplit_once('@') {
            Some((user, _)) if user.contains(':') => {
                return refuse(
                    "the remote's URL already carries a password; remove it before using the vault"
                        .into(),
                );
            }
            Some((_, host)) => host,
            None => authority,
        };
        let Some(remote) = Self::parse_host(&protocol, host_port) else {
            return refuse(format!("`{host_port}` is no host name or IPv4 address"));
        };
        if remote.protocol == "http" && !is_loopback(&remote.host) {
            return refuse(format!(
                "a vault value goes over plain http only to this machine (localhost, 127.0.0.1), not to {}; use https",
                remote.host
            ));
        }
        Ok(remote)
    }

    /// `host:port`, the destination of the use (`SPEC-0353` behaviour 8).
    pub fn destination(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    fn parse_host(protocol: &str, text: &str) -> Option<Self> {
        let (host, port) = match text.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (text, if protocol == "https" { 443 } else { 80 }),
        };
        let host = host.to_ascii_lowercase();
        let fine = !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        fine.then(|| Self {
            protocol: protocol.to_owned(),
            host,
            port,
        })
    }

    /// Whether Git's request (`protocol=`, `host=` as Git writes them) is for this remote.
    fn matches(&self, request: &Request) -> bool {
        request.protocol.as_deref() == Some(self.protocol.as_str())
            && request
                .host
                .as_deref()
                .and_then(|h| Self::parse_host(&self.protocol, h))
                .is_some_and(|r| r == *self)
    }
}

fn is_loopback(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1")
}

/// The command Git runs as the credential helper, with the action appended.
#[derive(Debug, Clone)]
pub struct Helper {
    program: PathBuf,
    args: Vec<String>,
}

/// The helper set for this process by [`set_helper`].
static HELPER: std::sync::Mutex<Option<Helper>> = std::sync::Mutex::new(None);

/// Sets the helper of this process's Git commands, for a host whose executable does not answer
/// `vault git-credential` and for tests; by default it is Ferris IDEA's own executable.
pub fn set_helper(helper: Helper) {
    *HELPER.lock().unwrap_or_else(|e| e.into_inner()) = Some(helper);
}

impl Helper {
    /// The helper set with [`set_helper`], else Ferris IDEA's own executable with
    /// `vault git-credential`.
    pub fn own() -> Result<Self, VaultError> {
        if let Some(h) = HELPER.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            return Ok(h);
        }
        let program = std::env::current_exe()
            .map_err(|e| VaultError::Io(format!("cannot find Ferris IDEA's executable: {e}")))?;
        Ok(Self::new(program, &["vault", "git-credential"]))
    }

    /// `program` with `args` before the action.
    pub fn new(program: impl Into<PathBuf>, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
        }
    }

    /// The value of `credential.helper`: `!` and a shell command, every word quoted; Git appends
    /// the action.
    fn config_value(&self) -> String {
        let words: Vec<String> = std::iter::once(self.program.to_string_lossy().into_owned())
            .chain(self.args.iter().cloned())
            .map(|w| format!("'{}'", w.replace('\'', r"'\''")))
            .collect();
        format!("!{}", words.join(" "))
    }
}

/// What became of the session's credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Git took it.
    Given,
    /// Git asked for nothing (the remote needed no credential, or Git failed before).
    NotAsked,
    /// Git asked, and why no value was given.
    Refused(String),
}

impl Outcome {
    /// The outcome as a tool result states it: `given`, `not asked` or the refusal.
    pub fn label(&self) -> String {
        match self {
            Outcome::Given => "given".into(),
            Outcome::NotAsked => "not asked".into(),
            Outcome::Refused(why) => format!("refused: {why}"),
        }
    }
}

/// A credential request as Git writes it; other keys are ignored.
#[derive(Debug, Default)]
struct Request {
    token: Option<Zeroizing<String>>,
    protocol: Option<String>,
    host: Option<String>,
    username: Option<String>,
}

fn parse_request(text: &str) -> Request {
    let mut out = Request::default();
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "token" => out.token = Some(Zeroizing::new(value.to_owned())),
            "protocol" => out.protocol = Some(value.to_ascii_lowercase()),
            "host" => out.host = Some(value.to_owned()),
            "username" => out.username = Some(value.to_owned()),
            _ => {}
        }
    }
    out
}

/// Reads one message: up to an empty line, the end, or [`MAX_MESSAGE`] bytes.
fn read_message(input: impl Read) -> String {
    let mut text = Vec::new();
    let mut limited = input.take(MAX_MESSAGE);
    let mut byte = [0u8; 1];
    while let Ok(1) = limited.read(&mut byte) {
        text.push(byte[0]);
        if text.ends_with(b"\n\n") || text == b"\n" {
            break;
        }
    }
    String::from_utf8_lossy(&text).into_owned()
}

/// Whether two tokens are equal, in time independent of where they differ.
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

#[cfg(unix)]
pub use unix::Session;

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::DirBuilderExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::Duration;

    use super::*;

    struct Shared {
        remote: Remote,
        token: Zeroizing<String>,
        /// The value until it is given; taken out by the one answer.
        value: Mutex<Option<Zeroizing<String>>>,
        outcome: Mutex<Outcome>,
        stop: AtomicBool,
    }

    /// The credential of one Git command (`SPEC-0353` v4 behaviour 12c). Dropping it ends the
    /// listener and removes the socket and its folder.
    pub struct Session {
        shared: Arc<Shared>,
        dir: PathBuf,
        socket: PathBuf,
        helper: Helper,
        thread: Option<JoinHandle<()>>,
    }

    impl Session {
        /// Listens for Git's request for `remote`, to be answered with `value` once.
        pub fn start(
            remote: Remote,
            value: Zeroizing<String>,
            helper: Helper,
        ) -> Result<Self, VaultError> {
            if value.contains(['\r', '\n', '\0']) {
                return Err(VaultError::Refused(
                    "the vault entry holds a line break and cannot go to Git; Git was not started"
                        .into(),
                ));
            }
            let io = |e: std::io::Error| VaultError::Io(e.to_string());
            let dir = std::env::temp_dir().join(format!("ferris-idea-git-{}", random_hex(8)?));
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .map_err(io)?;
            let socket = dir.join("s");
            let listener = match UnixListener::bind(&socket) {
                Ok(l) => l,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(io(e));
                }
            };
            let shared = Arc::new(Shared {
                remote,
                token: Zeroizing::new(random_hex(16)?),
                value: Mutex::new(Some(value)),
                outcome: Mutex::new(Outcome::NotAsked),
                stop: AtomicBool::new(false),
            });
            let serving = Arc::clone(&shared);
            let thread = std::thread::Builder::new()
                .name("vault-git-credential".into())
                .spawn(move || {
                    for stream in listener.incoming() {
                        if serving.stop.load(Ordering::SeqCst) {
                            break;
                        }
                        if let Ok(stream) = stream {
                            answer(&serving, stream);
                        }
                    }
                })
                .map_err(io)?;
            Ok(Self {
                shared,
                dir,
                socket,
                helper,
                thread: Some(thread),
            })
        }

        /// The `-c` options of the Git command: the user's helpers dropped, Ferris IDEA's helper,
        /// no redirect, and for plain HTTP no proxy.
        pub fn config(&self) -> Vec<String> {
            let mut out: Vec<String> = [
                "credential.helper=".to_owned(),
                format!("credential.helper={}", self.helper.config_value()),
                "http.followRedirects=false".to_owned(),
            ]
            .into_iter()
            .flat_map(|c| ["-c".to_owned(), c])
            .collect();
            if self.shared.remote.protocol == "http" {
                out.extend(["-c".to_owned(), "http.proxy=".to_owned()]);
            }
            out
        }

        /// The environment of the Git command: the socket and the one-time token.
        pub fn env(&self) -> Vec<(String, String)> {
            vec![
                (
                    SOCKET_ENV.to_owned(),
                    self.socket.to_string_lossy().into_owned(),
                ),
                (TOKEN_ENV.to_owned(), self.shared.token.to_string()),
                ("GIT_TRACE_REDACT".to_owned(), "1".to_owned()),
            ]
        }

        /// The private folder holding the socket; gone once the session is dropped.
        pub fn dir(&self) -> &Path {
            &self.dir
        }

        /// What became of the credential so far.
        pub fn outcome(&self) -> Outcome {
            self.shared
                .outcome
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            self.shared.stop.store(true, Ordering::SeqCst);
            // Wakes the listener so it sees the stop.
            let _ = UnixStream::connect(&self.socket);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            self.shared
                .value
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Answers one connection: the value once, for the token and the remote only; anything else
    /// gets an empty answer.
    fn answer(shared: &Shared, mut stream: UnixStream) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let request = parse_request(&read_message(&mut stream));
        let note = |why: String| {
            let mut o = shared.outcome.lock().unwrap_or_else(|e| e.into_inner());
            if *o != Outcome::Given {
                *o = Outcome::Refused(why);
            }
        };
        let token_ok = request
            .token
            .as_deref()
            .is_some_and(|t| same_token(t, &shared.token));
        let mut reply = Zeroizing::new(String::from("\n"));
        if !token_ok {
            if request.token.is_some() {
                note("a request with a wrong token".into());
            }
        } else if !shared.remote.matches(&request) {
            note(format!(
                "Git asked for {}://{}, not for the remote {}://{}",
                request.protocol.as_deref().unwrap_or("?"),
                request.host.as_deref().unwrap_or("?"),
                shared.remote.protocol,
                shared.remote.destination()
            ));
        } else if let Some(value) = shared
            .value
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let user = request
                .username
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| DEFAULT_USERNAME.to_owned());
            reply = Zeroizing::new(format!("username={user}\npassword={}\n\n", value.as_str()));
            *shared.outcome.lock().unwrap_or_else(|e| e.into_inner()) = Outcome::Given;
        }
        let _ = stream.write_all(reply.as_bytes());
    }

    fn random_hex(bytes: usize) -> Result<String, VaultError> {
        let mut buf = Zeroizing::new(vec![0u8; bytes]);
        getrandom::fill(&mut buf).map_err(|e| VaultError::Io(format!("no random source: {e}")))?;
        Ok(data_encoding::HEXLOWER.encode(&buf))
    }

    /// Sends `request` with `token` to the session at `socket` and returns its answer.
    pub(super) fn ask(socket: &Path, token: &str, request: &str) -> std::io::Result<String> {
        let mut stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        let body: String = request
            .lines()
            .take_while(|l| !l.is_empty())
            .filter(|l| !l.starts_with("token="))
            .map(|l| format!("{l}\n"))
            .collect();
        let message = Zeroizing::new(format!("token={token}\n{body}\n"));
        stream.write_all(message.as_bytes())?;
        Ok(read_message(stream))
    }
}

#[cfg(not(unix))]
pub use other::Session;

/// No local socket on this system yet: Git takes no vault credential here.
#[cfg(not(unix))]
mod other {
    use super::*;

    /// Never made on this system.
    pub struct Session {
        never: std::convert::Infallible,
    }

    impl Session {
        /// Refused: Windows has no local socket for the helper yet.
        pub fn start(
            _remote: Remote,
            _value: Zeroizing<String>,
            _helper: Helper,
        ) -> Result<Self, VaultError> {
            Err(VaultError::Refused(
                "Git credentials from the vault are not available on this system yet".into(),
            ))
        }

        /// Never called.
        pub fn config(&self) -> Vec<String> {
            match self.never {}
        }

        /// Never called.
        pub fn env(&self) -> Vec<(String, String)> {
            match self.never {}
        }

        /// Never called.
        pub fn dir(&self) -> &Path {
            match self.never {}
        }

        /// Never called.
        pub fn outcome(&self) -> Outcome {
            match self.never {}
        }
    }
}

/// The credential helper Git runs (`ferris-idea vault git-credential <action>`): for `get` it
/// passes Git's request from `input` with the token of its environment to the session's socket
/// and writes the answer to `output`; `store` and `erase` are read and ignored. Returns the exit
/// code.
pub fn helper_main(args: &[String], input: impl Read, mut output: impl Write) -> u8 {
    let request = read_message(input);
    if args.first().map(String::as_str) != Some("get") {
        return 0;
    }
    let (Some(socket), Some(token)) = (std::env::var_os(SOCKET_ENV), std::env::var(TOKEN_ENV).ok())
    else {
        eprintln!(
            "ferris-idea vault git-credential: not started by a Git command of Ferris IDEA; no answer"
        );
        return 0;
    };
    #[cfg(unix)]
    {
        match unix::ask(Path::new(&socket), &token, &request) {
            Ok(answer) => {
                let answer = Zeroizing::new(answer);
                if output.write_all(answer.as_bytes()).is_err() {
                    return 1;
                }
                0
            }
            Err(e) => {
                eprintln!("ferris-idea vault git-credential: the session is gone ({e})");
                0
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, token, &mut output);
        eprintln!("ferris-idea vault git-credential: not available on this system yet");
        1
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A value made at run time, so the source holds no password-shaped literal.
    fn value() -> String {
        ["fixture", "value", &std::process::id().to_string()].join("-")
    }

    fn session(remote: &str) -> Session {
        Session::start(
            Remote::from_url(remote).unwrap(),
            Zeroizing::new(value()),
            Helper::new("/bin/false", &[]),
        )
        .unwrap()
    }

    fn env_of(s: &Session, key: &str) -> String {
        s.env().into_iter().find(|(k, _)| k == key).unwrap().1
    }

    #[test]
    fn only_https_and_loopback_http_remotes() {
        let r = Remote::from_url("https://Git.Example.test/org/repo.git").unwrap();
        assert_eq!(r.destination(), "git.example.test:443");
        let r = Remote::from_url("https://user@git.example.test:8443/r").unwrap();
        assert_eq!(r.destination(), "git.example.test:8443");
        assert_eq!(
            Remote::from_url("http://127.0.0.1:9/r").unwrap().protocol,
            "http"
        );
        for bad in [
            "git@github.com:org/repo.git",
            "ssh://git@github.com/org/repo.git",
            "git://example.test/r",
            "http://example.test/r",
            "https://user:pw@example.test/r",
            "https://[::1]/r",
        ] {
            assert!(Remote::from_url(bad).is_err(), "{bad}");
        }
    }

    /// SPEC-0353 v4 AK-11: one answer per token, only for the remote; the folder goes with the
    /// session.
    #[test]
    fn the_session_answers_once_for_its_token_and_remote() {
        let s = session("http://127.0.0.1:8123/r.git");
        let socket = PathBuf::from(env_of(&s, SOCKET_ENV));
        let token = env_of(&s, TOKEN_ENV);
        let config = s.config().join(" ");
        assert!(config.contains("credential.helper= ") && config.contains("http.proxy="));
        assert!(!config.contains(&value()) && !format!("{:?}", s.env()).contains(&value()));
        let ask = |token: &str, host: &str| {
            unix::ask(&socket, token, &format!("protocol=http\nhost={host}\n\n")).unwrap()
        };
        assert_eq!(ask("0000", "127.0.0.1:8123"), "\n");
        assert!(matches!(s.outcome(), Outcome::Refused(w) if w.contains("wrong token")));
        assert_eq!(ask(&token, "example.test:8123"), "\n");
        assert!(matches!(s.outcome(), Outcome::Refused(w) if w.contains("example.test")));
        assert_eq!(
            ask(&token, "127.0.0.1:8123"),
            format!("username=x-access-token\npassword={}\n\n", value())
        );
        assert_eq!(s.outcome(), Outcome::Given);
        assert_eq!(ask(&token, "127.0.0.1:8123"), "\n", "a second request");
        let dir = s.dir().to_path_buf();
        assert!(dir.exists());
        drop(s);
        assert!(!dir.exists());
    }

    #[test]
    fn a_value_with_a_line_break_is_refused() {
        let refused = Session::start(
            Remote::from_url("https://example.test/r").unwrap(),
            Zeroizing::new("first-line\npassword=x".into()),
            Helper::new("/bin/false", &[]),
        );
        assert!(refused.is_err());
    }

    #[test]
    fn the_helper_ignores_store_and_erase() {
        let mut out = Vec::new();
        let code = helper_main(
            &["store".into()],
            &b"protocol=https\nhost=x\npassword=p\n\n"[..],
            &mut out,
        );
        assert_eq!((code, out.len()), (0, 0));
    }

    #[test]
    fn the_helper_command_is_quoted_for_the_shell() {
        let h = Helper::new(
            "/Applications/Ferris IDEA.app/x'y",
            &["vault", "git-credential"],
        );
        assert_eq!(
            h.config_value(),
            r"!'/Applications/Ferris IDEA.app/x'\''y' 'vault' 'git-credential'"
        );
    }
}
