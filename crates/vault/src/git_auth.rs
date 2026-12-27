//! One Git command's credential from the vault, whatever the transport (`SPEC-0353` v7
//! behaviours 12c and 12f): over HTTPS a password through Ferris IDEA's credential helper
//! ([`crate::git_credential`]), over SSH a private key through a private agent and a relay that
//! allows one signature ([`crate::ssh_key`]).

use zeroize::Zeroizing;

use crate::VaultError;
use crate::git_credential::{Helper, Outcome, Remote, Session};
use crate::ssh_client::{self, ClientCheck};
use crate::ssh_key::{SshRemote, SshSession};

/// Why Git takes no vault value on a system without a private local channel.
pub const NO_CHANNEL: &str = "Git and SSH take no vault value on this system: the helper and the SSH relay need a private local channel, and there is none here; nothing was asked or used";

/// The remote of a Git URL that may take a vault credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitRemote {
    /// `https://`, or `http://` to this machine.
    Https(Remote),
    /// `ssh://` or `[user@]host:path`, and the OpenSSH client that must be used for it on Windows
    /// ([`crate::ssh_client`]; `None` elsewhere: the one of the shared options).
    Ssh(SshRemote, Option<String>),
}

impl GitRemote {
    /// The remote of `url`, or why it takes no vault credential. Without a private local channel
    /// that has run on this system every URL is refused before the vault is asked (`SPEC-0353`
    /// behaviours 12g and 12h), and on Windows an SSH URL also without a client that passes
    /// `check` (v13 behaviour 12h step 3).
    pub fn from_url(url: &str, check: ClientCheck) -> Result<Self, VaultError> {
        Self::from_url_for(url, crate::channel::OFFERED, || ssh_client::find(check))
    }

    fn from_url_for(
        url: &str,
        private_channel: bool,
        client: impl FnOnce() -> Result<Option<String>, VaultError>,
    ) -> Result<Self, VaultError> {
        if !private_channel {
            return Err(VaultError::Refused(NO_CHANNEL.into()));
        }
        if SshRemote::is_ssh(url) {
            let remote = SshRemote::from_url(url)?;
            Ok(Self::Ssh(remote, client()?))
        } else {
            Remote::from_url(url).map(Self::Https)
        }
    }

    /// `host:port`, the destination of the use (`SPEC-0353` behaviour 8).
    pub fn destination(&self) -> String {
        match self {
            Self::Https(r) => r.destination(),
            Self::Ssh(r, _) => r.destination(),
        }
    }
}

/// Takes the process id of a started Git command.
pub type GitStarted = std::sync::Arc<dyn Fn(u32) -> std::io::Result<()> + Send + Sync>;

/// The credential of one Git command; dropping it ends the helper or the agent.
pub enum GitCredential {
    /// A password answered once through the helper.
    Https(Session),
    /// A key in a private agent behind a one-signature relay, and the client of [`GitRemote::Ssh`].
    Ssh(SshSession, Option<String>),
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
            GitRemote::Ssh(_, client) => {
                SshSession::start(value).map(|session| Self::Ssh(session, client))
            }
        }
    }

    /// The `-c` options of the Git command.
    pub fn config(&self) -> Vec<String> {
        match self {
            Self::Https(s) => s.config(),
            Self::Ssh(..) => Vec::new(),
        }
    }

    /// The environment of the Git command.
    pub fn env(&self) -> Vec<(String, String)> {
        match self {
            Self::Https(s) => s.env(),
            Self::Ssh(..) => vec![("GIT_TRACE_REDACT".to_owned(), "1".to_owned())],
        }
    }

    /// The `-o` options of the Git command's `ssh`.
    pub fn identity_options(&self) -> Vec<String> {
        match self {
            Self::Https(_) => Vec::new(),
            Self::Ssh(s, _) => s.identity_options(),
        }
    }

    /// The OpenSSH client the Git command must use, or `None` for the one of the shared options
    /// (`SPEC-0353` v13 behaviour 12h step 3).
    pub fn ssh_program(&self) -> Option<String> {
        match self {
            Self::Https(_) => None,
            Self::Ssh(_, client) => client.clone(),
        }
    }

    /// To be told the process id of the Git command as soon as it runs, while its handle is held:
    /// on Windows the relay answers only that command and what it starts (`SPEC-0353` v12
    /// behaviour 12h). A command that cannot be told must not go on.
    pub fn git_started(&self) -> Option<GitStarted> {
        match self {
            Self::Https(_) => None,
            Self::Ssh(s, _) => Some(s.git_started()),
        }
    }

    /// What became of the credential so far.
    pub fn outcome(&self) -> Outcome {
        match self {
            Self::Https(s) => s.outcome(),
            Self::Ssh(s, _) => s.outcome(),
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
            let refused = GitRemote::from_url_for(url, false, || panic!("no client is looked for"))
                .unwrap_err()
                .to_string();
            assert!(
                refused.contains("private local channel") && refused.contains("nothing was asked"),
                "{refused}"
            );
        }
        assert!(matches!(
            GitRemote::from_url_for("git@example.test:a.git", true, || Ok(None)),
            Ok(GitRemote::Ssh(_, None))
        ));
        assert!(matches!(
            GitRemote::from_url_for("https://example.test/a.git", true, || panic!(
                "only for SSH"
            )),
            Ok(GitRemote::Https(_))
        ));
        assert_eq!(
            GitRemote::from_url_for("ssh://git@example.test:2222/a", true, || Ok(None))
                .unwrap()
                .destination(),
            "example.test:2222"
        );
    }

    /// SPEC-0353 v13 AK-17 (behaviours 12g and 12h): macOS, Linux and Windows have the private local
    /// channel, so Git takes a vault value there over HTTPS and SSH.
    #[test]
    #[cfg(any(unix, windows))]
    fn git_takes_a_vault_value_where_the_channel_has_run() {
        assert!(matches!(
            GitRemote::from_url("https://example.test/a.git", &|_| Err("not asked".into())),
            Ok(GitRemote::Https(_))
        ));
        // On Windows a client must be there too; which one is `ssh_client`'s part.
        #[cfg(unix)]
        assert!(matches!(
            GitRemote::from_url("git@example.test:a.git", &|_| Err("not asked".into())),
            Ok(GitRemote::Ssh(_, None))
        ));
    }

    /// SPEC-0353 v13 AK-17 (behaviour 12h step 3): without a client that fits, an SSH address is refused
    /// where the remote is read, which is before the vault or the person is asked.
    #[test]
    fn without_a_fitting_client_an_ssh_address_is_refused() {
        let none = || Err(VaultError::Refused("no client".into()));
        let refused = GitRemote::from_url_for("git@example.test:a.git", true, none).unwrap_err();
        assert!(refused.to_string().contains("no client"), "{refused}");
        let found =
            GitRemote::from_url_for("git@example.test:a.git", true, || Ok(Some("s".into())));
        assert!(matches!(found, Ok(GitRemote::Ssh(_, Some(p))) if p == "s"));
    }
}
