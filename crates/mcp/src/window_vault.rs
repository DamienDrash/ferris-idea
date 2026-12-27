//! The vault's Git credential for the window's own Git actions (`SPEC-0353` v6 behaviour 12e):
//! Fetch, Update Project, Reset, Push and Clone of the window take the one vault entry of the
//! project whose scope allows `git` for the remote's `host:port`, after the person allows it in
//! the window, through the same one-shot helper as the agents' Git tools (behaviour 12c). The
//! window asks; this module checks, records and starts the helper. No value leaves it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ferris_idea_vault::git_auth::{GitCredential, GitRemote};
use ferris_idea_vault::git_credential::Helper;
use ferris_idea_vault::ssh_key::SshRemote;

/// The vault's rule for entry names, for the window that makes one.
pub use ferris_idea_vault::is_entry_name;
use ferris_idea_vault::{
    Agent, AuditRecord, EntryMeta, KeyStore, Kind, NewEntry, Scope, Use, UseRequest, Vault,
};
use ferris_idea_vcs::{
    CredentialAnswer, CredentialLease, CredentialOffer, CredentialSource, LeaseState,
};

/// How long *Allow for This Session* holds at most (`SPEC-0353` behaviour 9).
const GRANT_SECONDS: u64 = 30 * 86_400;

/// The identity the audit log names for the window's own Git actions.
pub const WINDOW_CLIENT: &str = "the person in the Ferris IDEA window";

/// Where the Claude Agent's sign-in token goes (`SPEC-0368` v2.4 behaviour 39a).
pub const CLAUDE_DESTINATION: &str = "the Claude Agent in its sandbox";

/// The approval the audit log names for it: the person assigned the entry and started the agent.
pub const CLAUDE_APPROVAL: &str = "window: assigned to the Claude Agent";

/// The remote of `url` for a Git command that takes a vault value, or why it takes none: no private
/// channel, no such address, or on Windows no OpenSSH client with a post-quantum key exchange that only
/// administrators can change (`SPEC-0353` v13 behaviours 12g and 12h). Before anybody is asked.
pub fn vault_remote(url: &str) -> Result<GitRemote, ferris_idea_vault::VaultError> {
    GitRemote::from_url(url, &|program| {
        ferris_idea_remote::SshCommand::check_client(program).map_err(|e| e.to_string())
    })
}

/// The vault as the window's Git actions use it; the person's answers live in memory for the
/// life of the process (behaviours 9 and 11).
pub struct WindowVault {
    vault: Vault,
    agent: Agent,
    /// Answers by `handle|destination`: `Some(until)` allowed, `None` denied.
    answers: Mutex<HashMap<String, Option<u64>>>,
}

impl WindowVault {
    /// The vault in the folder `vault` of the settings folder `settings`, with its key in the
    /// platform's key store (behaviours 4 and 6).
    pub fn in_settings(settings: &Path) -> Self {
        Self::new(
            settings.join("vault"),
            Arc::new(crate::vault_tools::PlatformKeys),
        )
    }

    /// The vault in `dir` with its key in `keys` (tests).
    pub fn new(dir: impl Into<PathBuf>, keys: Arc<dyn KeyStore>) -> Self {
        let mut bytes = [0u8; 8];
        let _ = getrandom::fill(&mut bytes);
        Self {
            vault: Vault::new(dir, keys),
            agent: Agent {
                session: bytes.iter().map(|b| format!("{b:02x}")).collect(),
                client: WINDOW_CLIENT.into(),
            },
            answers: Mutex::default(),
        }
    }

    fn request(project: &Path, destination: &str) -> UseRequest {
        UseRequest {
            project: std::fs::canonicalize(project)
                .unwrap_or_else(|_| project.to_path_buf())
                .to_string_lossy()
                .into_owned(),
            form: Use::Git,
            destination: Some(destination.to_owned()),
        }
    }

    fn record(
        &self,
        request: &UseRequest,
        meta: &EntryMeta,
        action: &str,
        result: &str,
        approval: &str,
    ) -> Result<(), String> {
        self.vault
            .record(AuditRecord {
                time: crate::unix_time(),
                project: request.project.clone(),
                handle: meta.handle.clone(),
                entry: meta.name.clone(),
                agent: self.agent.to_string(),
                tool: format!("window: {action}"),
                form: Use::Git.name().into(),
                destination: request.destination.clone().unwrap_or_default(),
                result: result.into(),
                approval: approval.into(),
                ..AuditRecord::default()
            })
            .map_err(|e| e.to_string())
    }

    /// The entries of `project` whose scope allows `process-env` now, as handle and name, for the
    /// Claude Agent's sign-in token (`SPEC-0368` v2.4 behaviour 39a); never a value. Without a
    /// vault file nothing is read.
    pub fn process_env_entries(&self, project: &Path) -> Result<Vec<(String, String)>, String> {
        if !self.vault.exists() {
            return Ok(Vec::new());
        }
        let request = Self::process_request(project);
        let now = crate::unix_time();
        Ok(self
            .vault
            .list()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|m| ferris_idea_vault::check_use(m, &request, now).is_ok())
            .map(|m| (m.handle, m.name))
            .collect())
    }

    /// The value of `handle` for one start of the Claude Agent of `project`, which the person
    /// assigned and started in the window (`SPEC-0368` v2.4 behaviour 39a): the scope is checked
    /// now, the value registered for redaction and the use recorded; a use that cannot be
    /// recorded does not happen.
    pub fn claude_agent_token(
        &self,
        project: &Path,
        handle: &str,
    ) -> Result<zeroize::Zeroizing<String>, String> {
        if !ferris_idea_vault::is_handle(handle) {
            return Err(format!("`{handle}` is no vault handle (vlt_…)"));
        }
        let request = Self::process_request(project);
        let now = crate::unix_time();
        let meta = self.vault.entry(handle).map_err(|e| e.to_string())?;
        let action = "Claude Agent start";
        match self.vault.value_for_use(handle, &request, now) {
            Ok((meta, value)) => {
                ferris_idea_vault::redact::register(&meta.name, &value);
                self.record_use(&request, &meta, action, "used", CLAUDE_APPROVAL)?;
                Ok(value)
            }
            Err(e) => {
                let result = if matches!(e, ferris_idea_vault::VaultError::Expired(_)) {
                    "expired"
                } else {
                    "refused"
                };
                self.record_use(&request, &meta, action, result, "")?;
                Err(e.to_string())
            }
        }
    }

    /// Stores the sign-in token the person pasted into the window's card as a new entry of
    /// `project` named `name`, usable only as `process-env`, created by the person and never held
    /// by an agent (`SPEC-0368` v2.4 behaviour 39a); answers its handle and name. The value is
    /// registered for redaction; the store is recorded in the audit log.
    pub fn store_claude_token(
        &self,
        project: &Path,
        name: &str,
        value: &str,
    ) -> Result<(String, String), String> {
        let request = Self::process_request(project);
        let scope = Scope {
            projects: vec![request.project.clone()],
            uses: vec![Use::ProcessEnv],
            hosts: Vec::new(),
        };
        let new = NewEntry {
            name: name.to_owned(),
            kind: Kind::Token,
            scope,
            created_by: self.agent.clone(),
            expires_in_days: None,
        };
        let meta = self
            .vault
            .put_by_person(new, value, crate::unix_time())
            .map_err(|e| e.to_string())?;
        ferris_idea_vault::redact::register(&meta.name, value);
        self.record_use(
            &request,
            &meta,
            "Claude Agent token stored",
            "stored",
            "window: pasted by the person",
        )?;
        Ok((meta.handle, meta.name))
    }

    fn process_request(project: &Path) -> UseRequest {
        UseRequest {
            project: std::fs::canonicalize(project)
                .unwrap_or_else(|_| project.to_path_buf())
                .to_string_lossy()
                .into_owned(),
            form: Use::ProcessEnv,
            destination: Some(CLAUDE_DESTINATION.into()),
        }
    }

    fn record_use(
        &self,
        request: &UseRequest,
        meta: &EntryMeta,
        action: &str,
        result: &str,
        approval: &str,
    ) -> Result<(), String> {
        self.vault
            .record(AuditRecord {
                time: crate::unix_time(),
                project: request.project.clone(),
                handle: meta.handle.clone(),
                entry: meta.name.clone(),
                agent: self.agent.to_string(),
                tool: format!("window: {action}"),
                form: request.form.name().into(),
                destination: request.destination.clone().unwrap_or_default(),
                result: result.into(),
                approval: approval.into(),
                ..AuditRecord::default()
            })
            .map_err(|e| e.to_string())
    }

    fn remember(&self, key: String, until: Option<u64>) {
        self.answers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key, until);
    }
}

struct HelperLease(GitCredential);

impl LeaseState for HelperLease {
    fn outcome(&self) -> String {
        self.0.outcome().label()
    }
}

impl CredentialSource for WindowVault {
    fn offer(&self, project: &Path, url: &str) -> Option<CredentialOffer> {
        // Without a vault file nothing is read and no key store is asked.
        if !self.vault.exists() {
            return None;
        }
        let destination = if SshRemote::is_ssh(url) {
            SshRemote::from_url(url).ok()?.destination()
        } else {
            vault_remote(url).ok()?.destination()
        };
        let request = Self::request(project, &destination);
        let now = crate::unix_time();
        let mut fitting = self.vault.list().ok()?.into_iter().filter(|m| {
            m.scope.uses.contains(&Use::Git)
                && ferris_idea_vault::check_use(m, &request, now).is_ok()
        });
        let meta = fitting.next()?;
        // Several fitting entries: the window does not choose one for the person.
        if fitting.next().is_some() {
            return None;
        }
        let key = format!("{}|{destination}", meta.handle);
        let ask = match self
            .answers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
        {
            Some(None) => return None,
            Some(Some(until)) => now >= *until,
            None => true,
        };
        // Nobody is asked for a use that cannot happen; the window says why (v13 behaviour 12h).
        let refused = vault_remote(url).err().map(|e| e.to_string());
        Some(CredentialOffer {
            handle: meta.handle,
            name: meta.name,
            url: url.to_owned(),
            destination,
            ask: ask && refused.is_none(),
            refused,
        })
    }

    fn take(
        &self,
        project: &Path,
        offer: &CredentialOffer,
        answer: CredentialAnswer,
        action: &str,
    ) -> Result<Option<CredentialLease>, String> {
        let remote = vault_remote(&offer.url).map_err(|e| e.to_string())?;
        let request = Self::request(project, &remote.destination());
        let now = crate::unix_time();
        let meta = self.vault.entry(&offer.handle).map_err(|e| e.to_string())?;
        let key = format!("{}|{}", offer.handle, remote.destination());
        let approval = match answer {
            CredentialAnswer::Deny => {
                self.remember(key, None);
                self.record(&request, &meta, action, "denied", "window: deny")?;
                return Ok(None);
            }
            CredentialAnswer::Once if offer.ask => "window: once".to_owned(),
            CredentialAnswer::Session if offer.ask => {
                let until = meta
                    .expires_at
                    .map_or(now + GRANT_SECONDS, |t| t.min(now + GRANT_SECONDS));
                self.remember(key, Some(until));
                format!("window: session grant until {until}")
            }
            // Allowed earlier in this session: the offer did not ask.
            _ => "session grant".to_owned(),
        };
        // The scope is checked again at the moment the value is taken (behaviour 8).
        let (meta, value) = match self.vault.value_for_use(&offer.handle, &request, now) {
            Ok(found) => found,
            Err(e) => {
                let result = if matches!(e, ferris_idea_vault::VaultError::Expired(_)) {
                    "expired"
                } else {
                    "refused"
                };
                self.record(&request, &meta, action, result, "")?;
                return Err(e.to_string());
            }
        };
        ferris_idea_vault::redact::register(&meta.name, &value);
        let session =
            GitCredential::start(remote, value, Helper::own).map_err(|e| e.to_string())?;
        // A use that cannot be recorded does not happen (behaviour 20).
        self.record(&request, &meta, action, "used", &approval)?;
        Ok(Some(CredentialLease::new(
            crate::git_tools::network_auth(&session),
            Box::new(HelperLease(session)),
        )))
    }
}
