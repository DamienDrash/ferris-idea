//! A credential for the window's own Git commands from a source this crate does not know
//! (`SPEC-0353` v6 behaviour 12e): the vault offers one for a remote, the window asks the person,
//! and the Git command runs with the source's [`NetworkAuth`]. The source is set once by the
//! application; without one, every Git command runs as before. No value passes through here.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::{GitError, NetworkAuth, Repo};

/// The person's answer to an offered credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialAnswer {
    /// Run the Git command without it; not asked again in this session.
    Deny,
    /// Use it for this one Git command.
    Once,
    /// Use it, and for the same entry and remote without asking again in this session.
    Session,
}

/// A credential the source offers for one Git command: what the question names, never a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialOffer {
    /// The source's reference of the credential (a vault handle).
    pub handle: String,
    /// The name the person knows it by.
    pub name: String,
    /// The URL of the remote the Git command contacts.
    pub url: String,
    /// `host:port` of that URL.
    pub destination: String,
    /// Whether the person must be asked; `false` when it was allowed earlier in this session, and
    /// when the use is refused.
    pub ask: bool,
    /// Why this credential cannot be used here, for the person to read; then nobody is asked and
    /// [`CredentialSource::take`] refuses (`SPEC-0353` v13 behaviour 12h).
    pub refused: Option<String>,
}

/// What the source keeps alive while Git runs (the vault's helper session).
pub trait LeaseState: Send {
    /// What became of the credential: `given`, `not asked` or why it was refused.
    fn outcome(&self) -> String;
}

/// The credential of one Git command: the options to start Git with, and the source's state,
/// which ends when the lease is dropped.
pub struct CredentialLease {
    /// The Git options and environment.
    pub auth: NetworkAuth,
    state: Box<dyn LeaseState>,
}

impl CredentialLease {
    /// A lease with `auth`, kept alive by `state`.
    pub fn new(auth: NetworkAuth, state: Box<dyn LeaseState>) -> Self {
        Self { auth, state }
    }

    /// What became of the credential so far.
    pub fn outcome(&self) -> String {
        self.state.outcome()
    }
}

/// Where the window's Git commands find a credential.
pub trait CredentialSource: Send + Sync {
    /// The credential for a Git command of the project `project` that contacts `url`, if
    /// exactly one fits; never asks anybody, and never touches a key store when there is
    /// nothing stored.
    fn offer(&self, project: &Path, url: &str) -> Option<CredentialOffer>;

    /// Records the person's `answer` to `offer` for the action `action` (`Push`, `Fetch`, …) and,
    /// unless it is [`CredentialAnswer::Deny`], starts the credential for one Git command.
    fn take(
        &self,
        project: &Path,
        offer: &CredentialOffer,
        answer: CredentialAnswer,
        action: &str,
    ) -> Result<Option<CredentialLease>, String>;
}

static SOURCE: Mutex<Option<Arc<dyn CredentialSource>>> = Mutex::new(None);

/// Sets the source of the window's Git credentials for this process (`None` removes it).
pub fn set_credential_source(source: Option<Arc<dyn CredentialSource>>) {
    *SOURCE.lock().unwrap_or_else(|e| e.into_inner()) = source;
}

/// The source set with [`set_credential_source`].
pub fn credential_source() -> Option<Arc<dyn CredentialSource>> {
    SOURCE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

impl Repo {
    /// The URL a push of `branch` (default the current one) contacts when `push`, else the one
    /// its pull fetches: the remote of the branch's upstream, else `origin`.
    pub fn network_url(&self, branch: Option<&str>, push: bool) -> Result<String, GitError> {
        let (_, name) = self.push_target(branch, None)?;
        let remote = self
            .remotes()?
            .into_iter()
            .find(|r| r.name == name)
            .ok_or_else(|| GitError::Rejected(format!("no remote {name}")))?;
        Ok(if push {
            remote.push_url
        } else {
            remote.fetch_url
        })
    }

    /// The URL a fetch of every remote contacts, when the repository has exactly one remote; with
    /// several, no single credential fits the command.
    pub fn only_remote_url(&self) -> Result<Option<String>, GitError> {
        let remotes = self.remotes()?;
        Ok(match remotes.as_slice() {
            [one] => Some(one.fetch_url.clone()),
            _ => None,
        })
    }
}
