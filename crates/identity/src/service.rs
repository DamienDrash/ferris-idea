//! One handle on the identity data of a running server (`SPEC-0385` behaviours 49–51): what the
//! MCP tools read and do, without subjects, e-mail addresses, session or credential ids. The
//! server that owns the state folder creates it and hands it to the tools.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::at_rest;
use crate::audit::{self, AuditLog, Head, Record, Verification};
use crate::people::People;
use crate::sessions::Sessions;
use crate::{IdentityError, KeyRing};

/// At most this many records per query (behaviour 49).
pub const QUERY_LIMIT: usize = 500;

/// A configured identity provider as `identity_status` shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderInfo {
    /// Its id in the configuration.
    pub id: String,
    /// Its issuer.
    pub issuer: String,
    /// `ready`, or why it is not.
    pub state: String,
    /// The last discovery, Unix seconds.
    pub last_discovery: Option<u64>,
}

/// The answer of `identity_status` (behaviour 49).
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    /// The providers.
    pub providers: Vec<ProviderInfo>,
    /// Active people.
    pub people: usize,
    /// Their passkeys.
    pub passkeys: usize,
    /// Of those, marked possibly cloned (behaviour 14).
    pub passkeys_possibly_cloned: usize,
    /// Live sessions by kind: `oidc`, `passkey`, `owner`.
    pub sessions: BTreeMap<&'static str, usize>,
    /// The key provider.
    pub key_provider: String,
    /// The KEK version in use.
    pub kek_version: u32,
    /// Its age in days.
    pub kek_age_days: u64,
    /// When the KEK in use took over (Unix seconds); `None` while it is the first.
    pub last_rotation: Option<u64>,
    /// The audit log: the last verification and when it ran.
    pub audit: Option<(u64, Verification)>,
    /// Logs set aside after a finding (behaviour 38), by folder name.
    pub audit_set_aside: Vec<String>,
}

/// Filter of `audit_query`.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// From this time on, Unix seconds.
    pub since: Option<u64>,
    /// Up to this time, Unix seconds.
    pub until: Option<u64>,
    /// This actor exactly.
    pub actor: Option<String>,
    /// This action, or every action under it when it ends in `.` (`signin.`).
    pub action: Option<String>,
    /// This outcome exactly.
    pub outcome: Option<String>,
    /// At most this many, at most [`QUERY_LIMIT`].
    pub limit: Option<usize>,
}

/// The identity data of one state folder.
pub struct Identity {
    root: PathBuf,
    keys: KeyRing,
    audit: AuditLog,
    sessions: Arc<Sessions>,
    providers: Mutex<Vec<ProviderInfo>>,
    verified: Mutex<Option<(u64, Verification)>>,
}

impl Identity {
    /// The identity folder `root` (`<state>/identity`), its keys and the server's live sessions.
    pub fn new(root: &Path, keys: KeyRing, sessions: Arc<Sessions>) -> Self {
        Self {
            audit: AuditLog::new(root.join("audit"), keys.clone()),
            root: root.to_path_buf(),
            keys,
            sessions,
            providers: Mutex::default(),
            verified: Mutex::default(),
        }
    }

    /// The audit log.
    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }

    /// Replaces what is known about the providers.
    pub fn set_providers(&self, providers: Vec<ProviderInfo>) {
        *self.providers.lock().unwrap_or_else(|e| e.into_inner()) = providers;
    }

    /// Writes one record (behaviour 51); `actor` is for example `agent:<name>`.
    pub fn record(
        &self,
        actor: &str,
        action: &str,
        target: &str,
        outcome: &str,
        now: u64,
    ) -> Result<Head, IdentityError> {
        let record = Record {
            actor: actor.into(),
            action: action.into(),
            target: target.into(),
            outcome: outcome.into(),
            ..Record::default()
        };
        self.audit.append(record, now)
    }

    /// Behaviour 49 `identity_status`.
    pub fn status(&self, now: u64) -> Result<Status, IdentityError> {
        let people = People::load(&self.root, self.keys.clone())?;
        let active = people.people.iter().filter(|p| p.active);
        let passkeys: Vec<_> = active.clone().flat_map(|p| &p.passkeys).collect();
        let (version, _) = self.keys.current()?;
        let created = self.keys.created(version, now)?;
        Ok(Status {
            providers: self
                .providers
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
            people: active.count(),
            passkeys: passkeys.len(),
            passkeys_possibly_cloned: passkeys.iter().filter(|k| k.cloned).count(),
            sessions: self.sessions.counts(now),
            key_provider: self.keys.provider_name(),
            kek_version: version,
            kek_age_days: now.saturating_sub(created) / 86_400,
            last_rotation: (version > 1).then_some(created),
            audit: self
                .verified
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
            audit_set_aside: self
                .audit
                .broken()
                .iter()
                .filter_map(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .collect(),
        })
    }

    /// Behaviours 36 and 37; the result is kept for [`Identity::status`].
    pub fn verify(&self, expected: Option<&Head>, now: u64) -> Result<Verification, IdentityError> {
        let v = audit::verify(&self.keys, &self.root.join("audit"), expected)?;
        *self.verified.lock().unwrap_or_else(|e| e.into_inner()) = Some((now, v.clone()));
        Ok(v)
    }

    /// Behaviour 49 `audit_query`: matching records, newest first.
    pub fn query(&self, q: &Query) -> Result<Vec<Record>, IdentityError> {
        let limit = q.limit.unwrap_or(100).clamp(1, QUERY_LIMIT);
        let action = |a: &str| {
            q.action
                .as_deref()
                .is_none_or(|want| a == want || (want.ends_with('.') && a.starts_with(want)))
        };
        Ok(self
            .audit
            .records()?
            .into_iter()
            .rev()
            .filter(|r| q.since.is_none_or(|t| r.time >= t))
            .filter(|r| q.until.is_none_or(|t| r.time <= t))
            .filter(|r| q.actor.as_deref().is_none_or(|a| r.actor == a))
            .filter(|r| q.outcome.as_deref().is_none_or(|o| r.outcome == o))
            .filter(|r| action(&r.action))
            .take(limit)
            .collect())
    }

    /// Behaviour 44 on request: rotates the KEK and answers the new version.
    pub fn rotate(&self, now: u64) -> Result<u32, IdentityError> {
        let version = at_rest::rotate(&self.keys, &self.root)?;
        self.keys.created(version, now)?;
        Ok(version)
    }
}

#[cfg(test)]
mod tests;
