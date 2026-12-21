//! One Git command's credential from the vault, whatever the transport (`SPEC-0353` v7
//! behaviours 12c and 12f): over HTTPS a password through Ferris IDEA's credential helper
//! ([`crate::git_credential`]), over SSH a private key through a private agent and a relay that
//! allows one signature ([`crate::ssh_key`]).

use zeroize::Zeroizing;

use crate::VaultError;
use crate::git_credential::{Helper, Outcome, Remote, Session};
use crate::ssh_key::{SshRemote, SshSession};

/// Why Git takes no vault value on a system without a private local channel.
pub const NO_CHANNEL: &str = "Git and SSH take no vault value on this system yet: the helper and the SSH relay need a private local channel (a named pipe on Windows, ADR-0036 phase W2, ROADMAP M21.2); nothing was asked or used";

/// The remote of a Git URL that may take a vault credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitRemote {
    /// `https://`, or `http://` to this machine.
    Https(Remote),
    /// `ssh://` or `[user@]host:path`.
    Ssh(SshRemote),
}

impl GitRemote {
    /// The remote of `url`, or why it takes no vault credential. Without a private local channel
    /// (Windows until ADR-0036 W2) every URL is refused before the vault is asked
    /// (`SPEC-0353` v7 behaviour 12g).
    pub fn from_url(url: &str) -> Result<Self, VaultError> {
        Self::from_url_for(url, cfg!(unix))
    }

    fn from_url_for(url: &str, private_channel: bool) -> Result<Self, VaultError> {
        if !private_channel {
            return Err(VaultError::Refused(NO_CHANNEL.into()));
        }
        if SshRemote::is_ssh(url) {
            SshRemote::from_url(url).map(Self::Ssh)
        } else {
            Remote::from_url(url).map(Self::Https)
        }
    }

    /// `host:port`, the destination of the use (`SPEC-0353` behaviour 8).
    pub fn destination(&self) -> String {
        match self {
            Self::Https(r) => r.destination(),
            Self::Ssh(r) => r.destination(),
        }
    }
}

/// The credential of one Git command; dropping it ends the helper or the agent.
pub enum GitCredential {
    /// A password answered once through the helper.
    Https(Session),
    /// A key in a private agent behind a one-signature relay.
    Ssh(SshSession),
}

impl GitCredential {
    /// Starts the credential `value` for `remote`; `helper` is asked only for HTTPS.
    pub fn start(
        remote: GitRemote,
        value: Zeroizing<String>,
        helper: impl FnOnce() -> Result<Helper, VaultError>,
    ) -> Result<Self, VaultError> {
        match remote {
            GitRemote::Https(r) => Session::start(r, value, helper()?).map(Self::Https),
            GitRemote::Ssh(_) => SshSession::start(value).map(Self::Ssh),
        }
    }

    /// The `-c` options of the Git command.
    pub fn config(&self) -> Vec<String> {
        match self {
            Self::Https(s) => s.config(),
            Self::Ssh(_) => Vec::new(),
        }
    }

    /// The environment of the Git command.
    pub fn env(&self) -> Vec<(String, String)> {
        match self {
            Self::Https(s) => s.env(),
            Self::Ssh(_) => vec![("GIT_TRACE_REDACT".to_owned(), "1".to_owned())],
        }
    }

    /// The `-o` options of the Git command's `ssh`.
    pub fn identity_options(&self) -> Vec<String> {
        match self {
            Self::Https(_) => Vec::new(),
            Self::Ssh(s) => s.identity_options(),
        }
    }

    /// What became of the credential so far.
    pub fn outcome(&self) -> Outcome {
        match self {
            Self::Https(s) => s.outcome(),
            Self::Ssh(s) => s.outcome(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0353 v7 AK-14 (behaviour 12g): without a private local channel every Git URL is
    /// refused with the reason, before the vault is asked; with one, HTTPS and SSH are told apart.
    #[test]
    fn without_a_private_channel_git_takes_no_vault_value() {
        for url in [
            "https://example.test/a.git",
            "git@example.test:a.git",
            "http://127.0.0.1:8/a.git",
        ] {
            let refused = GitRemote::from_url_for(url, false).unwrap_err().to_string();
            assert!(
                refused.contains("M21.2") && refused.contains("nothing was asked"),
                "{refused}"
            );
        }
        assert!(matches!(
            GitRemote::from_url_for("git@example.test:a.git", true),
            Ok(GitRemote::Ssh(_))
        ));
        assert!(matches!(
            GitRemote::from_url_for("https://example.test/a.git", true),
            Ok(GitRemote::Https(_))
        ));
        assert_eq!(
            GitRemote::from_url_for("ssh://git@example.test:2222/a", true)
                .unwrap()
                .destination(),
            "example.test:2222"
        );
    }
}
