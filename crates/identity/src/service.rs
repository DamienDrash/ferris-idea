//! One handle on the identity data of a running server (`SPEC-0385` behaviours 49–51): what the
//! MCP tools read and do, without subjects, e-mail addresses, session or credential ids. The
//! server that owns the state folder creates it and hands it to the tools.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use data_encoding::HEXLOWER;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::at_rest;
use crate::audit::{self, AuditLog, Head, Record, Verification};
use crate::passkeys::{Desk, Who};
use crate::people::{Passkey, People, Person, Rule, Stamp};
use crate::rooms::{Rooms, places};
use crate::sessions::{Method, Sessions};
use crate::webauthn::RelyingParty;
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

/// Why the only passkey of a person stays unless its removal is confirmed.
pub const LAST_PASSKEY: &str = "this is the person's only usable passkey; without it they need a new \
                            enrolment code to sign in with a passkey again";

/// Why the last administrator keeps the role and stays (behaviour 30).
pub const LAST_ADMIN: &str =
    "this is the organisation's last administrator; name another one first";

fn last_admin(people: &People, person: &Person) -> bool {
    let mut others = people.people.iter().filter(|p| p.id != person.id);
    person.admin && !others.any(|p| p.active && p.admin)
}

/// Does `change` once its audit entry is written; a change that then fails gets a second entry,
/// `failed`.
fn recorded<T>(
    target: &str,
    record: &dyn Fn(&str, &str) -> bool,
    change: impl FnOnce() -> Result<T, IdentityError>,
) -> Result<T, IdentityError> {
    if !record(target, "ok") {
        return Err(IdentityError::Io(
            "the audit log could not take the entry; nothing was changed".into(),
        ));
    }
    change().inspect_err(|_| {
        record(target, "failed");
    })
}

/// The identity data of one state folder.
pub struct Identity {
    root: PathBuf,
    keys: KeyRing,
    audit: AuditLog,
    sessions: Arc<Sessions>,
    providers: Mutex<Vec<ProviderInfo>>,
    verified: Mutex<Option<(u64, Verification)>>,
    /// The people store the live sessions were last held against.
    reviewed: Mutex<Option<Option<Stamp>>>,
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
            reviewed: Mutex::default(),
        }
    }

    /// Ends the live sessions the people store no longer carries (behaviours 17, 22): of a removed
    /// person, signed in with a passkey that is gone or marked as copied, and all that began
    /// before the person lost a passkey or a role ([`Person::ended`]). The store is read only when its file changed, whichever process
    /// changed it, so this can be asked several times a second. When a changed store cannot be
    /// read every session ends, since nobody can be told to be still welcome.
    pub fn review_sessions(&self) {
        let mut reviewed = self.reviewed.lock().unwrap_or_else(|e| e.into_inner());
        let stamp = People::stamp(&self.root);
        if *reviewed == Some(stamp) {
            return;
        }
        // Under the lock the file is not between two states; the stamp is taken again there.
        let read = People::locked(&self.root, self.keys.clone())
            .map(|(_lock, people)| (People::stamp(&self.root), people));
        let Ok((stamp, people)) = read else {
            self.sessions.retain(|_| false);
            *reviewed = None;
            return;
        };
        self.sessions.retain(|s| {
            let Some(person) = people.get(&s.person).filter(|p| p.active) else {
                return s.method == Method::Owner;
            };
            let has_key = match &s.method {
                Method::Passkey(id) => {
                    let id = HEXLOWER.encode(id);
                    person.passkeys.iter().any(|k| k.id == id && !k.cloned)
                }
                Method::Oidc(_) | Method::Owner => true,
            };
            has_key && person.ended.is_none_or(|at| s.signed_in > at)
        });
        *reviewed = Some(stamp);
    }

    /// The server's live sessions.
    pub fn sessions(&self) -> Arc<Sessions> {
        Arc::clone(&self.sessions)
    }

    /// The passkey desk of the relying party `rp` over this server's people and sessions
    /// (behaviours 11 to 17).
    pub fn desk(&self, rp: RelyingParty) -> Desk {
        Desk::new(rp, &self.root, self.keys.clone(), self.sessions())
    }

    /// The people store as it is on disk now.
    pub fn people(&self) -> Result<People, IdentityError> {
        People::load(&self.root, self.keys.clone())
    }

    /// Adds a person who may enrol a passkey (behaviour 53) and answers their id. `record` gets the
    /// target and the outcome of the audit entry and answers whether it is written: it runs before
    /// the person is stored, and without the entry nobody is added.
    pub fn add_person(
        &self,
        name: &str,
        now: u64,
        record: &dyn Fn(&str, &str) -> bool,
    ) -> Result<String, IdentityError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 128 || name.chars().any(char::is_control) {
            return Err(IdentityError::Refused(
                "a name has 1 to 128 characters and no control characters".into(),
            ));
        }
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let person = Person::new(name, false, now)?;
        let target = Who::of(&person).actor();
        recorded(&target, record, || people.insert(person))
    }

    /// Signs in the person of the verified `id` of `provider` (behaviours 9, 19 and 28) and answers
    /// them with the session cookie's value. `record` gets the person, the action and the outcome of
    /// an audit entry and answers whether it is written; a new record (`person.add`) and the
    /// session (`action`) exist only after their entry.
    pub fn sign_in_oidc(
        &self,
        id: &crate::oidc::Identity,
        provider: &crate::oidc::ProviderConfig,
        rules: &[Rule],
        now: u64,
        record: &dyn Fn(&Who, &str, &str) -> bool,
    ) -> Result<(Who, Zeroizing<String>), IdentityError> {
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let (person, new) = people.admitted(id, rules, now)?;
        let who = Who::of(&person);
        if new {
            let added = |_: &str, outcome: &str| record(&who, "person.add", outcome);
            recorded(&who.id, &added, || people.insert(person))?;
        }
        let signed = |_: &str, outcome: &str| record(&who, provider.audit_action(), outcome);
        let cookie = recorded(&who.id, &signed, || {
            let method = Method::Oidc(provider.id.clone());
            self.sessions.create(&who.id, method, now)
        })?;
        Ok((who, cookie))
    }

    /// An enrolment secret of the active person `id` that works once and for `seconds`
    /// (behaviours 12, 53); `record` as for [`Identity::add_person`]. The secret is in no record.
    pub fn enrolment(
        &self,
        id: &str,
        seconds: u64,
        now: u64,
        record: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Zeroizing<String>, IdentityError> {
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let person = people
            .get(id)
            .filter(|p| p.active)
            .ok_or_else(|| IdentityError::Refused("no such person".into()))?;
        let target = Who::of(person).actor();
        recorded(&target, record, || {
            people.create_enrolment_for(id, seconds, now)
        })
    }

    /// Takes an enrolment secret back that could not be handed over; done even when `record`
    /// cannot write its entry, since it takes access away.
    pub fn withdraw_enrolment(
        &self,
        secret: &str,
        now: u64,
        record: &dyn Fn(&str, &str) -> bool,
    ) -> Result<(), IdentityError> {
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let id = people.use_enrolment(secret, now)?;
        let target = people.get(&id).map(|p| Who::of(p).actor());
        record(&target.unwrap_or(id), "ok");
        Ok(())
    }

    /// Removes the passkey `label` ([`Passkey::label`]) of the active person `id` and with it
    /// every session of the person (behaviours 17, 53); answers the person and whether another
    /// passkey is left. Their only usable one goes only when `last` allows it, so nobody is locked
    /// out by accident. `record` as for [`Identity::add_person`], but since this takes access away
    /// it is done even when the entry cannot be written.
    pub fn remove_passkey(
        &self,
        id: &str,
        label: &str,
        last: bool,
        now: u64,
        record: &dyn Fn(&str, &str) -> bool,
    ) -> Result<(Person, bool), IdentityError> {
        let refused = |what: &str| IdentityError::Refused(what.into());
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let person = people.get(id).filter(|p| p.active).cloned();
        let person = person.ok_or_else(|| refused("no such person"))?;
        let labelled = |k: &&Passkey| k.label() == label;
        let key = person.passkeys.iter().find(labelled);
        let key = key.ok_or_else(|| refused("the person has no such passkey"))?;
        let left = person.passkeys.iter().any(|k| k.id != key.id && !k.cloned);
        if !left && !last {
            return Err(refused(LAST_PASSKEY));
        }
        let credential = HEXLOWER
            .decode(key.id.as_bytes())
            .map_err(|_| refused("the passkey's id is damaged"))?;
        let target = format!("{} {label}", Who::of(&person).actor());
        record(&target, "ok");
        people
            .remove_passkey(id, &credential, now)
            .inspect_err(|_| {
                record(&target, "failed");
            })?;
        Ok((person, left))
    }

    /// Removes the active person `id`: their passkeys, codes and sessions work no more (behaviours
    /// 22, 53); `record` as for [`Identity::remove_passkey`].
    pub fn remove_person(
        &self,
        id: &str,
        now: u64,
        record: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Person, IdentityError> {
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let person = people.get(id).filter(|p| p.active).cloned();
        let person = person.ok_or_else(|| IdentityError::Refused("no such person".into()))?;
        if last_admin(&people, &person) {
            return Err(IdentityError::Refused(LAST_ADMIN.into()));
        }
        let target = Who::of(&person).actor();
        record(&target, "ok");
        people.remove(id, now).inspect_err(|_| {
            record(&target, "failed");
        })?;
        Ok(person)
    }

    /// Makes the active person `id` an administrator of the organisation, or with `admin` false no
    /// longer one, which ends their sessions (behaviours 22, 30, 53); answers the person as they
    /// were. The last administrator stays one. `record` as for [`Identity::add_person`] when the
    /// role is given and as for [`Identity::remove_passkey`] when it is taken; a person who is
    /// what `admin` says already is left alone, without an entry.
    pub fn set_admin(
        &self,
        id: &str,
        admin: bool,
        now: u64,
        record: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Person, IdentityError> {
        let (_lock, mut people) = People::locked(&self.root, self.keys.clone())?;
        let person = people.get(id).filter(|p| p.active).cloned();
        let person = person.ok_or_else(|| IdentityError::Refused("no such person".into()))?;
        let target = Who::of(&person).actor();
        if person.admin == admin {
            return Ok(person);
        }
        if admin {
            recorded(&target, record, || people.set_admin(id, true, now))?;
            return Ok(person);
        }
        if last_admin(&people, &person) {
            return Err(IdentityError::Refused(LAST_ADMIN.into()));
        }
        record(&target, "ok");
        people.set_admin(id, false, now).inspect_err(|_| {
            record(&target, "failed");
        })?;
        Ok(person)
    }

    /// The display name of the active person `id`.
    pub fn person_name(&self, id: &str) -> Option<String> {
        let people = self.people().ok()?;
        people.get(id).filter(|p| p.active).map(|p| p.name.clone())
    }

    /// The audit log.
    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }

    /// Replaces what is known about the providers.
    pub fn set_providers(&self, providers: Vec<ProviderInfo>) {
        *self.providers.lock().unwrap_or_else(|e| e.into_inner()) = providers;
    }

    /// Replaces what is known about the provider `info` names.
    pub fn set_provider(&self, info: ProviderInfo) {
        let mut all = self.providers.lock().unwrap_or_else(|e| e.into_inner());
        match all.iter_mut().find(|p| p.id == info.id) {
            Some(known) => *known = info,
            None => all.push(info),
        }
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
        let people = self.people()?;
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

    /// The state folder this identity belongs to.
    fn state(&self) -> &Path {
        self.root.parent().unwrap_or(&self.root)
    }

    /// The rooms of the state folder under these keys (behaviours 46a to 46g).
    pub fn rooms(&self) -> Rooms {
        Rooms::new(self.state(), self.keys.clone())
    }

    /// The locks under which the identity folder's protected files are written.
    fn exclusive(&self) -> Result<(File, File), IdentityError> {
        Ok((People::lock(&self.root)?, self.audit.writer_lock()?))
    }

    /// The upkeep of behaviour 44, at a start and once a day: a rotation or rekey cut short is
    /// finished, files under an older KEK are moved to the current one, a due KEK is rotated.
    pub fn maintain(&self, now: u64) -> Result<at_rest::Upkeep, IdentityError> {
        let _locks = self.exclusive()?;
        at_rest::maintain(&self.keys, &self.root, &places(self.state()), now)
    }

    /// Behaviour 44 on request: rotates the KEK and answers the new version.
    pub fn rotate(&self, now: u64) -> Result<u32, IdentityError> {
        let _locks = self.exclusive()?;
        let version = at_rest::rotate(&self.keys, &self.root, &places(self.state()))?;
        self.keys.created(version, now)?;
        Ok(version)
    }

    /// Behaviour 45: a new KEK where the provider makes keys, then new data keys for every
    /// protected file. Answers the KEK version, whether it is new, and how many files there were.
    pub fn rekey(&self, now: u64) -> Result<(u32, bool, usize), IdentityError> {
        let _locks = self.exclusive()?;
        let files = at_rest::rekey(&self.keys, &self.root, &places(self.state()))?;
        let (version, _) = self.keys.current()?;
        self.keys.created(version, now)?;
        Ok((version, self.keys.makes_keys(), files))
    }
}

#[cfg(test)]
mod tests;
