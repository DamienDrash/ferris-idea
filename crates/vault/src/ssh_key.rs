//! SSH keys from the vault for Git (`SPEC-0353` v7 behaviour 12f, ADR-0033 D2 form 2).
//!
//! For one Git command over SSH, an [`SshSession`] starts the system's `ssh-agent` in a new
//! private folder and hands it the key over a pipe (`ssh-add -`), so the key never lies in a file.
//! `ssh` does not talk to that agent: it talks to a relay of this process on a socket of its own
//! folder, which passes on only the list of keys, the host binding and **one** signature; adding,
//! removing or listing keys a second time, locking and a second signature are refused. The key
//! also leaves the agent after [`KEY_SECONDS`], and the agent ends with the session.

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

#[cfg(unix)]
pub use unix::SshSession;

#[cfg(unix)]
mod unix {
    use std::io::{Read, Write};
    use std::os::unix::fs::DirBuilderExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use zeroize::Zeroizing;

    use super::*;
    use crate::git_credential::Outcome;

    /// Requests of the agent protocol (draft-miller-ssh-agent) the relay passes on.
    const REQUEST_IDENTITIES: u8 = 11;
    const SIGN_REQUEST: u8 = 13;
    const EXTENSION: u8 = 27;
    const FAILURE: u8 = 5;

    struct Shared {
        agent: PathBuf,
        signatures: AtomicUsize,
        outcome: Mutex<Outcome>,
        stop: AtomicBool,
    }

    /// The SSH key of one Git command (`SPEC-0353` v7 behaviour 12f). Dropping it ends the relay
    /// and the agent and removes both folders.
    pub struct SshSession {
        shared: Arc<Shared>,
        agent: Child,
        agent_dir: PathBuf,
        dir: PathBuf,
        relay: PathBuf,
        public_key: PathBuf,
        thread: Option<JoinHandle<()>>,
    }

    fn io(e: std::io::Error) -> VaultError {
        VaultError::Io(e.to_string())
    }

    fn private_dir(tag: &str) -> Result<PathBuf, VaultError> {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes)
            .map_err(|e| VaultError::Io(format!("no random source: {e}")))?;
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-{tag}-{}",
            data_encoding::HEXLOWER.encode(&bytes)
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(io)?;
        Ok(dir)
    }

    /// `ssh-add` against the agent at `socket`, never asking anybody.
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
        /// Starts an agent holding `key` and the relay in front of it.
        pub fn start(key: Zeroizing<String>) -> Result<Self, VaultError> {
            check_key(&key)?;
            let agent_dir = private_dir("ssh-agent")?;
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
            let mut agent = match started {
                Ok(c) => c,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&agent_dir);
                    return Err(VaultError::Io(format!("cannot start ssh-agent: {e}")));
                }
            };
            let fail = |agent: &mut Child, e: VaultError| {
                let _ = agent.kill();
                let _ = agent.wait();
                let _ = std::fs::remove_dir_all(&agent_dir);
                Err(e)
            };
            let deadline = Instant::now() + Duration::from_secs(5);
            while UnixStream::connect(&socket).is_err() {
                if Instant::now() > deadline {
                    return fail(&mut agent, VaultError::Io("ssh-agent did not start".into()));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            // The key goes over a pipe; ssh-add reads `-` from its standard input.
            let added = (|| {
                let mut add = ssh_add(&socket)
                    .args(["-t", &KEY_SECONDS.to_string(), "-"])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .spawn()?;
                if let Some(mut input) = add.stdin.take() {
                    input.write_all(key.as_bytes())?;
                    if !key.ends_with('\n') {
                        input.write_all(b"\n")?;
                    }
                }
                add.wait_with_output()
            })();
            match added {
                Ok(out) if out.status.success() => {}
                Ok(_) => {
                    return fail(
                        &mut agent,
                        VaultError::Refused(
                            "ssh-agent did not take the vault entry's key (a passphrase, or no key ssh-add knows)".into(),
                        ),
                    );
                }
                Err(e) => return fail(&mut agent, io(e)),
            }
            let listed = ssh_add(&socket).arg("-L").stdout(Stdio::piped()).output();
            let public = match listed {
                Ok(out) if out.status.success() => {
                    String::from_utf8_lossy(&out.stdout).into_owned()
                }
                _ => return fail(&mut agent, VaultError::Io("ssh-agent lists no key".into())),
            };
            let dir = match private_dir("ssh") {
                Ok(d) => d,
                Err(e) => return fail(&mut agent, e),
            };
            let relay = dir.join("s");
            let public_key = dir.join("key.pub");
            let listener = std::fs::write(&public_key, public.lines().next().unwrap_or_default())
                .and_then(|()| UnixListener::bind(&relay));
            let listener = match listener {
                Ok(l) => l,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return fail(&mut agent, io(e));
                }
            };
            let shared = Arc::new(Shared {
                agent: socket,
                signatures: AtomicUsize::new(0),
                outcome: Mutex::new(Outcome::NotAsked),
                stop: AtomicBool::new(false),
            });
            let serving = Arc::clone(&shared);
            let thread = std::thread::Builder::new()
                .name("vault-ssh-relay".into())
                .spawn(move || {
                    for stream in listener.incoming() {
                        if serving.stop.load(Ordering::SeqCst) {
                            break;
                        }
                        if let Ok(stream) = stream {
                            let serving = Arc::clone(&serving);
                            std::thread::spawn(move || relay_connection(&serving, stream));
                        }
                    }
                })
                .map_err(io)?;
            Ok(Self {
                shared,
                agent,
                agent_dir,
                dir,
                relay,
                public_key,
                thread: Some(thread),
            })
        }

        /// The options `ssh` gets for this Git command: the relay as its only agent and the one
        /// key, no other key of the user's agent.
        pub fn identity_options(&self) -> Vec<String> {
            vec![
                format!("IdentityAgent={}", self.relay.display()),
                "IdentitiesOnly=yes".into(),
                format!("IdentityFile={}", self.public_key.display()),
            ]
        }

        /// The folder holding the relay's socket and the public key; gone once dropped.
        pub fn dir(&self) -> &Path {
            &self.dir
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
            self.shared.stop.store(true, Ordering::SeqCst);
            let _ = UnixStream::connect(&self.relay);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            let _ = self.agent.kill();
            let _ = self.agent.wait();
            let _ = std::fs::remove_dir_all(&self.dir);
            let _ = std::fs::remove_dir_all(&self.agent_dir);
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
    fn relay_connection(shared: &Shared, mut client: UnixStream) {
        let _ = client.set_read_timeout(Some(Duration::from_secs(60)));
        let mut agent: Option<UnixStream> = None;
        while let Some(request) = read_message(&mut client) {
            let kind = request[0];
            let pass = match kind {
                REQUEST_IDENTITIES | EXTENSION => true,
                SIGN_REQUEST => {
                    if shared.signatures.fetch_add(1, Ordering::SeqCst) == 0 {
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
            let reply = if pass {
                if agent.is_none() {
                    agent = UnixStream::connect(&shared.agent).ok();
                }
                agent.as_mut().and_then(|a| {
                    let _ = a.set_read_timeout(Some(Duration::from_secs(30)));
                    write_message(a, &request).ok()?;
                    read_message(a)
                })
            } else {
                None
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

#[cfg(not(unix))]
pub use other::SshSession;

/// No local socket on this system yet: Git takes no vault key here.
#[cfg(not(unix))]
mod other {
    use zeroize::Zeroizing;

    use super::*;
    use crate::git_credential::Outcome;

    /// Never made on this system.
    pub struct SshSession {
        never: std::convert::Infallible,
    }

    impl SshSession {
        /// Refused: this system has no local socket for the relay yet.
        pub fn start(_key: Zeroizing<String>) -> Result<Self, VaultError> {
            Err(VaultError::Refused(
                "SSH keys from the vault are not available on this system yet".into(),
            ))
        }

        /// Never called.
        pub fn identity_options(&self) -> Vec<String> {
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
}
