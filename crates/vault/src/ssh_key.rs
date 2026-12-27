//! SSH keys from the vault for Git (`SPEC-0353` v7 behaviour 12f, ADR-0033 D2 form 2).
//!
//! For one Git command over SSH, an [`SshSession`] starts the system's `ssh-agent` in a new
//! private folder and hands it the key over a pipe (`ssh-add -`), so the key never lies in a file.
//! `ssh` does not talk to that agent: it talks to a relay of this process on a socket of its own
//! folder, which passes on only the list of keys, the host binding and **one** signature; adding,
//! removing or listing keys a second time, locking and a second signature are refused. The key
//! also leaves the agent after [`KEY_SECONDS`], and the agent ends with the session.
//!
//! On Windows (behaviour 12h) there is no agent: the one of the system is a service that keeps keys
//! on disk. The relay holds the key in memory and makes the one signature itself.

use std::path::{Path, PathBuf};

use crate::VaultError;

/// How long the key stays in the agent at most, also if Ferris IDEA ends without cleaning up.
pub const KEY_SECONDS: u32 = 300;
/// The longest message of the agent protocol passed on.
const MAX_MESSAGE: u32 = 256 * 1024;

/// The SSH remote a vault key is for: host in lower case and port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshRemote {
    /// Host name or IPv4 address in lower case.
    pub host: String,
    /// Port, 22 when the URL names none.
    pub port: u16,
}

impl SshRemote {
    /// Whether `url` is a Git URL over SSH: `ssh://…`, `git+ssh://…`, `ssh+git://…` or the short
    /// form `[user@]host:path`.
    pub fn is_ssh(url: &str) -> bool {
        let url = url.trim();
        match url.split_once("://") {
            Some((scheme, _)) => matches!(
                scheme.to_ascii_lowercase().as_str(),
                "ssh" | "git+ssh" | "ssh+git"
            ),
            None => short_form(url).is_some(),
        }
    }

    /// The remote of the SSH URL `url`, or why it takes no vault key.
    pub fn from_url(url: &str) -> Result<Self, VaultError> {
        let refuse = |m: String| Err(VaultError::Refused(m));
        let url = url.trim();
        let (host, port) = match url.split_once("://") {
            Some((scheme, rest)) if Self::is_ssh(url) => {
                let _ = scheme;
                let authority = rest.split('/').next().unwrap_or_default();
                let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
                match host_port.rsplit_once(':') {
                    Some((h, p)) => match p.parse::<u16>() {
                        Ok(p) => (h, p),
                        Err(_) => return refuse(format!("`{p}` is no port")),
                    },
                    None => (host_port, 22),
                }
            }
            Some(_) => return refuse("not an SSH remote".into()),
            None => match short_form(url) {
                Some(host) => (host, 22),
                None => return refuse("not an SSH remote".into()),
            },
        };
        let host = host.to_ascii_lowercase();
        let fine = !host.is_empty()
            && !host.starts_with('-')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        if !fine {
            return refuse(format!("`{host}` is no host name or IPv4 address"));
        }
        Ok(Self { host, port })
    }

    /// `host:port`, the destination of the use (`SPEC-0353` behaviour 8).
    pub fn destination(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// The host of the short form `[user@]host:path`; Git reads a colon before the first slash so.
fn short_form(url: &str) -> Option<&str> {
    let (before, _) = url.split_once(':')?;
    if before.contains('/') || before.is_empty() {
        return None;
    }
    Some(before.rsplit_once('@').map_or(before, |(_, h)| h))
}

/// Whether `value` is an unencrypted private key in the OpenSSH or PEM format; the key's own
/// passphrase cannot be asked for, since nobody may type it.
pub fn check_key(value: &str) -> Result<(), VaultError> {
    let text = value.trim();
    let begins = text.starts_with("-----BEGIN ") && text.contains("PRIVATE KEY-----");
    let ends = text.ends_with("PRIVATE KEY-----");
    if !begins || !ends {
        return Err(VaultError::Refused(
            "the vault entry holds no SSH private key (-----BEGIN … PRIVATE KEY-----); an SSH remote needs one".into(),
        ));
    }
    if text.contains("ENCRYPTED") {
        return Err(VaultError::Refused(
            "the SSH key in the vault has a passphrase, which nobody can type here; store the key without one".into(),
        ));
    }
    Ok(())
}

pub use session::SshSession;

mod session {
    use std::ffi::OsString;
    use std::io::{Read, Write};
    #[cfg(unix)]
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread::JoinHandle;
    use std::time::Duration;
    #[cfg(unix)]
    use std::time::Instant;

    use zeroize::Zeroizing;

    use super::*;
    use crate::channel::{self, Family, Listener, Stream};
    use crate::git_auth::GitStarted;
    use crate::git_credential::Outcome;
    use crate::ssh_sign::{OwnKey, is_login, key_of_line, sign_request_parts};

    /// Requests of the agent protocol (draft-miller-ssh-agent) the relay passes on.
    const REQUEST_IDENTITIES: u8 = 11;
    const SIGN_REQUEST: u8 = 13;
    const EXTENSION: u8 = 27;
    const FAILURE: u8 = 5;

    /// Who holds the key behind the relay.
    enum Holder {
        /// The private `ssh-agent` at this socket.
        #[cfg(unix)]
        Agent(PathBuf),
        /// This process (behaviour 12h).
        Own(Box<OwnKey>),
    }

    impl Holder {
        /// Forgets an own key; an agent does it itself at its time and end.
        fn wipe(&self) {
            match self {
                #[cfg(unix)]
                Self::Agent(_) => {}
                Self::Own(key) => key.wipe(),
            }
        }
    }

    struct Shared {
        holder: Holder,
        /// The one key, as SSH writes it on the wire.
        key: Vec<u8>,
        /// The Git command and what it starts; on Windows nobody else is answered.
        git: Family,
        signatures: AtomicUsize,
        outcome: Mutex<Outcome>,
        stop: AtomicBool,
    }

    /// The private `ssh-agent` of one session, ended and its folder removed when dropped.
    #[cfg(unix)]
    struct Agent {
        process: Child,
        dir: PathBuf,
    }

    #[cfg(unix)]
    impl Drop for Agent {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// The SSH key of one Git command (`SPEC-0353` v7 behaviour 12f). Dropping it ends the relay
    /// and the agent and removes both folders.
    pub struct SshSession {
        shared: Arc<Shared>,
        dir: PathBuf,
        relay: OsString,
        public_key: PathBuf,
        thread: Option<JoinHandle<()>>,
        /// Ends the wait of the thread that wipes an own key at its time.
        _timer: Option<mpsc::Sender<()>>,
        /// Dropped after the relay has ended.
        #[cfg(unix)]
        _agent: Option<Agent>,
    }

    fn io(e: std::io::Error) -> VaultError {
        VaultError::Io(e.to_string())
    }

    /// `ssh-add` against the agent at `socket`, never asking anybody.
    #[cfg(unix)]
    fn ssh_add(socket: &Path) -> Command {
        let mut cmd = Command::new("ssh-add");
        cmd.env("SSH_AUTH_SOCK", socket)
            .env("SSH_ASKPASS_REQUIRE", "never")
            .env_remove("SSH_ASKPASS")
            .env_remove("DISPLAY")
            .stderr(Stdio::piped());
        cmd
    }

    impl SshSession {
        /// Starts the relay in front of `key`: on Windows [`Self::start_signing`], elsewhere with a
        /// private agent that holds the key.
        #[cfg(windows)]
        pub fn start(key: Zeroizing<String>) -> Result<Self, VaultError> {
            Self::start_signing(&key, Duration::from_secs(KEY_SECONDS.into()))
        }

        /// Starts an agent holding `key` and the relay in front of it.
        #[cfg(unix)]
        pub fn start(key: Zeroizing<String>) -> Result<Self, VaultError> {
            channel::check_offered()?;
            check_key(&key)?;
            let agent_dir = channel::private_dir("ssh-agent")?;
            let socket = agent_dir.join("a");
            let started = Command::new("ssh-agent")
                .arg("-D")
                .arg("-a")
                .arg(&socket)
                .arg("-t")
                .arg(KEY_SECONDS.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            let agent = match started {
                // From here on every way out ends the agent and removes its folder.
                Ok(process) => Agent {
                    process,
                    dir: agent_dir,
                },
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&agent_dir);
                    return Err(VaultError::Io(format!("cannot start ssh-agent: {e}")));
                }
            };
            let deadline = Instant::now() + Duration::from_secs(5);
            while Stream::connect(&socket).is_err() {
                if Instant::now() > deadline {
                    return Err(VaultError::Io("ssh-agent did not start".into()));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            // The key goes over a pipe; ssh-add reads `-` from its standard input.
            let mut add = ssh_add(&socket)
                .args(["-t", &KEY_SECONDS.to_string(), "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .map_err(io)?;
            if let Some(mut input) = add.stdin.take() {
                input.write_all(key.as_bytes()).map_err(io)?;
                if !key.ends_with('\n') {
                    input.write_all(b"\n").map_err(io)?;
                }
            }
            if !add.wait_with_output().map_err(io)?.status.success() {
                return Err(VaultError::Refused(
                    "ssh-agent did not take the vault entry's key (a passphrase, or no key ssh-add knows)".into(),
                ));
            }
            let public = match ssh_add(&socket).arg("-L").stdout(Stdio::piped()).output() {
                Ok(out) if out.status.success() => {
                    String::from_utf8_lossy(&out.stdout).into_owned()
                }
                _ => return Err(VaultError::Io("ssh-agent lists no key".into())),
            };
            let public = public.lines().next().unwrap_or_default();
            let mut session = Self::relay(Holder::Agent(socket), public)?;
            session._agent = Some(agent);
            Ok(session)
        }

        /// Starts a relay that holds `key` itself for `life` at most and signs once with it
        /// (`SPEC-0353` v11 behaviour 12h): the way of Windows, on every system for its tests.
        pub fn start_signing(key: &str, life: Duration) -> Result<Self, VaultError> {
            channel::check_offered()?;
            check_key(key)?;
            let own = OwnKey::from_openssh(key)?;
            let public = own.public_line();
            let mut session = Self::relay(Holder::Own(Box::new(own)), &public)?;
            let (timer, ended) = mpsc::channel::<()>();
            let shared = Arc::clone(&session.shared);
            std::thread::Builder::new()
                .name("vault-ssh-key-time".into())
                .spawn(move || {
                    let _ = ended.recv_timeout(life);
                    shared.holder.wipe();
                })
                .map_err(io)?;
            session._timer = Some(timer);
            Ok(session)
        }

        /// The relay in front of `holder`, with the key's public line in its folder.
        fn relay(holder: Holder, public: &str) -> Result<Self, VaultError> {
            let key = key_of_line(public)
                .ok_or_else(|| VaultError::Io("the public key is not readable".into()))?;
            let git = Family::new().map_err(io)?;
            let dir = channel::private_dir("ssh")?;
            let public_key = dir.join("key.pub");
            let bound = std::fs::write(&public_key, public).and_then(|()| Listener::bind(&dir));
            let (listener, relay) = match bound {
                Ok(l) => l,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(io(e));
                }
            };
            let shared = Arc::new(Shared {
                holder,
                key,
                git,
                signatures: AtomicUsize::new(0),
                outcome: Mutex::new(Outcome::NotAsked),
                stop: AtomicBool::new(false),
            });
            let serving = Arc::clone(&shared);
            let thread = std::thread::Builder::new()
                .name("vault-ssh-relay".into())
                .spawn(move || {
                    channel::serve(listener, &serving.stop, |stream| {
                        let serving = Arc::clone(&serving);
                        std::thread::spawn(move || relay_connection(&serving, stream));
                    });
                })
                .map_err(io)?;
            Ok(Self {
                shared,
                dir,
                relay,
                public_key,
                thread: Some(thread),
                _timer: None,
                #[cfg(unix)]
                _agent: None,
            })
        }

        /// Takes the process id of the Git command, see [`crate::git_auth::GitCredential::git_started`].
        pub fn git_started(&self) -> GitStarted {
            let shared = Arc::clone(&self.shared);
            Arc::new(move |id| shared.git.admit(id))
        }

        /// The options `ssh` gets for this Git command: the relay as its only agent and the one
        /// key, no other key of the user's agent.
        pub fn identity_options(&self) -> Vec<String> {
            let relay = self.relay.to_string_lossy();
            let public_key = self.public_key.display().to_string();
            // `ssh` takes a backslash as an escape and a space as the end of a value.
            let (relay, public_key) = if cfg!(windows) {
                (
                    format!("//./pipe/{relay}"),
                    format!("\"{}\"", public_key.replace('\\', "/")),
                )
            } else {
                (relay.into_owned(), public_key)
            };
            vec![
                format!("IdentityAgent={relay}"),
                "IdentitiesOnly=yes".into(),
                format!("IdentityFile={public_key}"),
            ]
        }

        /// The folder holding the relay's socket and the public key; gone once dropped.
        pub fn dir(&self) -> &Path {
            &self.dir
        }

        /// Where the relay listens.
        #[cfg(test)]
        pub(super) fn address(&self) -> &std::ffi::OsStr {
            &self.relay
        }

        /// Whether an own key is gone from memory.
        #[cfg(test)]
        pub(super) fn key_is_wiped(&self) -> bool {
            matches!(&self.shared.holder, Holder::Own(key) if key.is_wiped())
        }

        /// What became of the key so far: `Given` once the one signature was made.
        pub fn outcome(&self) -> Outcome {
            self.shared
                .outcome
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        }
    }

    impl Drop for SshSession {
        fn drop(&mut self) {
            channel::wake(&self.shared.stop, &self.relay);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            self.shared.holder.wipe();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn read_message(stream: &mut impl Read) -> Option<Vec<u8>> {
        let mut len = [0u8; 4];
        stream.read_exact(&mut len).ok()?;
        let len = u32::from_be_bytes(len);
        if len == 0 || len > MAX_MESSAGE {
            return None;
        }
        let mut body = vec![0u8; len as usize];
        stream.read_exact(&mut body).ok()?;
        Some(body)
    }

    fn write_message(stream: &mut impl Write, body: &[u8]) -> std::io::Result<()> {
        let len = u32::try_from(body.len()).unwrap_or(u32::MAX);
        stream.write_all(&len.to_be_bytes())?;
        stream.write_all(body)
    }

    fn refuse(shared: &Shared, why: String) {
        let mut o = shared.outcome.lock().unwrap_or_else(|e| e.into_inner());
        if *o != Outcome::Given {
            *o = Outcome::Refused(why);
        }
    }

    /// Passes the requests of one client connection on to the agent: the key list, the host
    /// binding and one signature; anything else gets a failure.
    fn relay_connection(shared: &Shared, mut client: Stream) {
        if !shared.git.has(&client) {
            refuse(
                shared,
                "a program that is not of this Git command asked".into(),
            );
            return;
        }
        let _ = client.set_read_timeout(Some(Duration::from_secs(60)));
        #[cfg(unix)]
        let mut agent: Option<Stream> = None;
        while let Some(request) = read_message(&mut client) {
            let kind = request[0];
            let pass = match kind {
                REQUEST_IDENTITIES | EXTENSION => true,
                SIGN_REQUEST => {
                    let login = sign_request_parts(&request)
                        .is_some_and(|(key, data)| key == shared.key && is_login(data, key));
                    if !login {
                        refuse(shared, "a signature for something else than a login".into());
                        false
                    } else if shared.signatures.fetch_add(1, Ordering::SeqCst) == 0 {
                        true
                    } else {
                        refuse(shared, "a second signature was asked for".into());
                        false
                    }
                }
                other => {
                    refuse(shared, format!("agent request {other} is not passed on"));
                    false
                }
            };
            let reply = match &shared.holder {
                _ if !pass => None,
                Holder::Own(key) => key.answer(&request),
                #[cfg(unix)]
                Holder::Agent(socket) => {
                    if agent.is_none() {
                        agent = Stream::connect(socket).ok();
                    }
                    agent.as_mut().and_then(|a| {
                        let _ = a.set_read_timeout(Some(Duration::from_secs(30)));
                        write_message(a, &request).ok()?;
                        read_message(a)
                    })
                }
            };
            let reply = reply.unwrap_or_else(|| vec![FAILURE]);
            if kind == SIGN_REQUEST && pass && reply.first() != Some(&FAILURE) {
                *shared.outcome.lock().unwrap_or_else(|e| e.into_inner()) = Outcome::Given;
            }
            if write_message(&mut client, &reply).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0353 v7 AK-14: SSH URLs and their destinations; other transports are no SSH remote.
    #[test]
    fn ssh_urls_name_their_host_and_port() {
        for (url, destination) in [
            ("git@GitHub.com:org/repo.git", "github.com:22"),
            (
                "ssh://git@example.test:2222/org/repo.git",
                "example.test:2222",
            ),
            ("ssh://example.test/repo", "example.test:22"),
            ("git+ssh://git@example.test/repo", "example.test:22"),
            ("example.test:repo.git", "example.test:22"),
        ] {
            assert!(SshRemote::is_ssh(url), "{url}");
            assert_eq!(
                SshRemote::from_url(url).unwrap().destination(),
                destination,
                "{url}"
            );
        }
        for url in [
            "https://example.test/repo.git",
            "http://127.0.0.1/repo.git",
            "/local/path",
            "./repo:x",
            "file:///repo",
        ] {
            assert!(!SshRemote::is_ssh(url), "{url}");
            assert!(SshRemote::from_url(url).is_err(), "{url}");
        }
        assert!(SshRemote::from_url("ssh://-oProxyCommand=x/repo").is_err());
        assert!(SshRemote::from_url("ssh://host:port/repo").is_err());
    }

    /// SPEC-0353 v7 AK-14: only an unencrypted private key goes to the agent.
    #[test]
    fn only_a_private_key_without_passphrase_is_taken() {
        let pem = |label: &str, body: &str| {
            format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n")
        };
        assert!(check_key(&pem("OPENSSH PRIVATE KEY", "b3BlbnNzaA")).is_ok());
        assert!(check_key(&pem("RSA PRIVATE KEY", "MIIE")).is_ok());
        assert!(check_key("a-password-of-some-length").is_err());
        assert!(check_key(&pem("PUBLIC KEY", "MIIB")).is_err());
        let encrypted = pem("RSA PRIVATE KEY", "Proc-Type: 4,ENCRYPTED\nMIIE");
        assert!(
            check_key(&encrypted)
                .unwrap_err()
                .to_string()
                .contains("passphrase")
        );
    }

    use std::io::{Read, Write};
    use std::time::Duration;

    use crate::git_credential::Outcome;
    use crate::ssh_sign::testing::{TEST_PUBLIC, key_text, login, verifies};

    /// One request of the agent protocol to the relay of `session`, and its answer.
    fn ask(session: &SshSession, request: &[u8]) -> Vec<u8> {
        let mut stream = crate::channel::connect(session.address()).unwrap();
        stream
            .write_all(&(request.len() as u32).to_be_bytes())
            .unwrap();
        stream.write_all(request).unwrap();
        let mut len = [0u8; 4];
        stream.read_exact(&mut len).unwrap();
        let mut answer = vec![0u8; u32::from_be_bytes(len) as usize];
        stream.read_exact(&mut answer).unwrap();
        answer
    }

    fn sign_request(data: &[u8]) -> Vec<u8> {
        let mut out = vec![13];
        crate::ssh_sign::put(&mut out, &crate::ssh_sign::blob(&TEST_PUBLIC));
        crate::ssh_sign::put(&mut out, data);
        out.extend([0; 4]);
        out
    }

    /// SPEC-0353 v11 AK-17 (behaviour 12h): the relay that signs itself makes one signature over
    /// the channel of this system, then none; its folder holds no private key and goes with it.
    #[test]
    fn a_relay_that_holds_the_key_signs_once() {
        let session = SshSession::start_signing(&key_text(), Duration::from_secs(60)).unwrap();
        if cfg!(windows) {
            let mut stream = crate::channel::connect(session.address()).unwrap();
            let _ = stream.write_all(&[0, 0, 0, 1, 11]);
            assert_eq!(stream.read(&mut [0]).unwrap_or(0), 0, "before Git runs");
        }
        // This process stands for the Git command.
        session.git_started()(std::process::id()).unwrap();
        let dir = session.dir().to_path_buf();
        for file in std::fs::read_dir(&dir).unwrap().flatten() {
            let text = std::fs::read(file.path()).unwrap_or_default();
            assert!(!String::from_utf8_lossy(&text).contains("PRIVATE"));
        }
        assert_eq!(ask(&session, &[11])[..5], [12, 0, 0, 0, 1]);
        assert_eq!(ask(&session, &[27, 0]), [5], "an extension");
        assert_eq!(ask(&session, &[19]), [5], "removing the keys");
        assert!(matches!(session.outcome(), Outcome::Refused(_)));
        // A signature for a file or a commit, and none is used up by asking.
        assert_eq!(ask(&session, &sign_request(b"SSHSIG")), [5]);
        let login = login(b"ssh-connection", b"publickey");
        assert!(verifies(&ask(&session, &sign_request(&login)), &login));
        assert_eq!(session.outcome(), Outcome::Given);
        assert_eq!(ask(&session, &sign_request(&login)), [5]);
        let address = session.address().to_owned();
        drop(session);
        assert!(!dir.exists() && crate::channel::connect(&address).is_err());
    }

    /// SPEC-0353 v11 AK-17: after its time the key signs nothing.
    #[test]
    fn a_key_past_its_time_signs_nothing() {
        let session = SshSession::start_signing(&key_text(), Duration::ZERO).unwrap();
        session.git_started()(std::process::id()).unwrap();
        let login = login(b"ssh-connection", b"publickey");
        // The thread that wipes it runs at once; an answer before that would be the one signature.
        while !session.key_is_wiped() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(ask(&session, &sign_request(&login)), [5]);
        assert_ne!(session.outcome(), Outcome::Given);
    }
}
