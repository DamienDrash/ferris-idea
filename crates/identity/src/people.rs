//! People and membership (`SPEC-0385` behaviours 12, 15–17, 27, 28, 30, 47): person records with
//! their identities, passkeys and enrolment links in one store encrypted at rest with a rollback
//! counter, and the membership rules that decide who an OIDC sign-in admits. A provider without a
//! rule admits nobody; someone no rule admits leaves no record.

use std::fs::File;
use std::path::{Path, PathBuf};

use data_encoding::{BASE32_NOPAD, BASE64URL_NOPAD, HEXLOWER};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::oidc::Identity;
use crate::webauthn::{Credential, SignInRefused};
use crate::{IdentityError, KeyRing, at_rest, eq_secret, private, random};

const KIND: &str = "people";
const FILE: &str = "people.bin";

/// Time, length and number of the store's file; every write replaces the file.
pub(crate) type Stamp = (Option<std::time::SystemTime>, u64, u64);

/// The longest an enrolment link may work, in seconds (behaviour 12).
pub const ENROLMENT_SECONDS: u64 = 24 * 3600;

fn refused(what: impl Into<String>) -> IdentityError {
    IdentityError::Refused(what.into())
}

/// A passkey of a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passkey {
    /// Credential id, hex.
    pub id: String,
    /// COSE algorithm.
    pub alg: i64,
    /// Public key, hex.
    pub key: String,
    /// Signature counter.
    pub counter: u32,
    /// Backup eligible and backed up.
    pub backup: (bool, bool),
    /// The name the person gave it.
    pub name: String,
    /// Created and last used, Unix seconds.
    pub created: u64,
    /// Last used.
    pub last_used: u64,
    /// Marked as possibly cloned (behaviour 16).
    pub cloned: bool,
    /// The transports the browser named, for display.
    #[serde(default)]
    pub transports: Vec<String>,
}

impl Passkey {
    /// The stored form of a verified registration.
    pub fn new(c: &Credential, name: &str, transports: &[String], now: u64) -> Self {
        Self {
            id: HEXLOWER.encode(&c.id),
            alg: c.alg,
            key: HEXLOWER.encode(&c.key),
            counter: c.counter,
            backup: (c.backup_eligible, c.backed_up),
            name: name.chars().take(64).collect(),
            created: now,
            last_used: now,
            cloned: false,
            transports: transports
                .iter()
                .take(8)
                .map(|t| t.chars().take(16).collect())
                .collect(),
        }
    }

    /// The credential for a sign-in check.
    pub fn credential(&self) -> Result<Credential, IdentityError> {
        let hex = |s: &str| {
            HEXLOWER
                .decode(s.as_bytes())
                .map_err(|_| IdentityError::Corrupt("a passkey record is damaged".into()))
        };
        Ok(Credential {
            id: hex(&self.id)?,
            alg: self.alg,
            key: hex(&self.key)?,
            counter: self.counter,
            backup_eligible: self.backup.0,
            backed_up: self.backup.1,
        })
    }
}

/// A person (behaviour 27).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// `prs_` and 26 base32 characters.
    pub id: String,
    /// Display name.
    pub name: String,
    /// The WebAuthn user handle, 16 random bytes, hex.
    pub handle: String,
    /// `(iss, sub)` pairs.
    pub identities: Vec<(String, String)>,
    /// Passkeys.
    pub passkeys: Vec<Passkey>,
    /// Active, or removed.
    pub active: bool,
    /// Administrator of the organisation (behaviour 30).
    pub admin: bool,
    /// Created, Unix seconds.
    pub created: u64,
    /// Changed, Unix seconds.
    pub changed: u64,
    /// Every session that began at this second or before has ended (behaviours 17, 22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u64>,
}

impl Passkey {
    /// How the audit log and the command line name it ([`crate::passkeys::credential_label`]).
    pub fn label(&self) -> String {
        let id = HEXLOWER.decode(self.id.as_bytes()).unwrap_or_default();
        crate::passkeys::credential_label(&id)
    }
}

impl Person {
    /// A new active person with a fresh id and user handle, not stored yet.
    pub fn new(name: &str, admin: bool, now: u64) -> Result<Self, IdentityError> {
        Ok(Self {
            id: new_id()?,
            name: name.chars().take(128).collect(),
            handle: HEXLOWER.encode(random::<16>()?.as_ref()),
            identities: Vec::new(),
            passkeys: Vec::new(),
            active: true,
            admin,
            created: now,
            changed: now,
            ended: None,
        })
    }
}

/// A membership rule of a provider (behaviour 28).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// These subjects.
    Subjects(Vec<String>),
    /// Verified e-mail addresses of these domains, with the tenant claim when named.
    EmailDomains {
        /// Domains, lower case.
        domains: Vec<String>,
        /// A claim (`tid`, `hd`) and the value it must have.
        tenant: Option<(String, String)>,
    },
    /// A claim with this value, or an array claim that contains it.
    Claim {
        /// Claim name.
        name: String,
        /// Required value.
        value: String,
    },
}

impl Rule {
    /// Whether the rule admits `id`.
    pub fn admits(&self, id: &Identity) -> bool {
        match self {
            Rule::Subjects(subs) => subs.contains(&id.sub),
            Rule::EmailDomains { domains, tenant } => {
                let domain = id
                    .email
                    .as_deref()
                    .and_then(|e| e.rsplit_once('@'))
                    .map(|(_, d)| d.to_ascii_lowercase());
                let tenant_ok = tenant.as_ref().is_none_or(|(claim, value)| {
                    id.claims.get(claim).and_then(Value::as_str) == Some(value.as_str())
                });
                id.email_verified && tenant_ok && domain.is_some_and(|d| domains.contains(&d))
            }
            Rule::Claim { name, value } => match id.claims.get(name) {
                Some(Value::String(s)) => s == value,
                Some(Value::Array(a)) => a.iter().any(|v| v.as_str() == Some(value.as_str())),
                _ => false,
            },
        }
    }
}

/// The name a new record gets from the provider's claims: `name`, else the e-mail address, without
/// control characters and at most 128 characters long.
fn display_name(id: &Identity) -> String {
    [&id.name, &id.email]
        .into_iter()
        .flatten()
        .map(|n| {
            let clean: String = n.chars().filter(|c| !c.is_control()).take(128).collect();
            clean.trim().to_owned()
        })
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| "Member".into())
}

/// An enrolment link as stored: only the SHA-256 of its secret (behaviour 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enrolment {
    /// SHA-256 of the link's secret, hex.
    pub digest: String,
    /// The person it lets register a passkey.
    pub person: String,
    /// Until when it works, Unix seconds.
    pub expires: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    people: Vec<Person>,
    enrolments: Vec<Enrolment>,
}

/// The people store, encrypted at rest.
pub struct People {
    path: PathBuf,
    keys: KeyRing,
    /// Everyone, removed people included.
    pub people: Vec<Person>,
    /// Enrolment links not yet used.
    pub enrolments: Vec<Enrolment>,
}

fn digest(secret: &str) -> String {
    HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, secret.as_bytes()).as_ref())
}

/// A new person id.
pub fn new_id() -> Result<String, IdentityError> {
    let b = random::<17>()?;
    Ok(format!(
        "prs_{}",
        &BASE32_NOPAD.encode(b.as_ref()).to_ascii_lowercase()[..26]
    ))
}

impl People {
    /// The store in `dir` (behaviour 47: an older copy is refused).
    pub fn load(dir: &Path, keys: KeyRing) -> Result<Self, IdentityError> {
        let path = dir.join(FILE);
        let stored: Stored = match at_rest::read(&keys, &path, KIND, true)? {
            Some(b) => serde_json::from_slice(&b)
                .map_err(|_| IdentityError::Corrupt("the people store is damaged".into()))?,
            None => Stored::default(),
        };
        Ok(Self {
            path,
            keys,
            people: stored.people,
            enrolments: stored.enrolments,
        })
    }

    /// The store in `dir` as it is on disk now, for a change: the lock file beside it is held
    /// until the answered file is dropped, so no other process's change is lost.
    pub fn locked(dir: &Path, keys: KeyRing) -> Result<(File, Self), IdentityError> {
        let lock = Self::lock(dir)?;
        Ok((lock, Self::load(dir, keys)?))
    }

    /// The lock of [`People::locked`] alone, for work that rewrites the store as a file (a
    /// rotation of the keys).
    pub fn lock(dir: &Path) -> Result<File, IdentityError> {
        private::create_dir_all(dir)
            .and_then(|()| private::append(&dir.join("people.lock")))
            .and_then(|f| f.lock().map(|()| f))
            .map_err(crate::io)
    }

    /// What tells one state of the store in `dir` from the next without opening it; `None` when
    /// there is none yet.
    pub(crate) fn stamp(dir: &Path) -> Option<Stamp> {
        let meta = std::fs::metadata(dir.join(FILE)).ok()?;
        #[cfg(unix)]
        let file = std::os::unix::fs::MetadataExt::ino(&meta);
        #[cfg(not(unix))]
        let file = 0;
        Some((meta.modified().ok(), meta.len(), file))
    }

    /// Writes the store.
    pub fn save(&self) -> Result<(), IdentityError> {
        let text = zeroize::Zeroizing::new(
            serde_json::to_vec(&serde_json::json!({
                "people": self.people,
                "enrolments": self.enrolments,
            }))
            .map_err(|e| IdentityError::Io(e.to_string()))?,
        );
        at_rest::write(&self.keys, &self.path, KIND, true, &text)
    }

    /// The person with `id`.
    pub fn get(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    /// Adds a person by hand (the owner credential, behaviour 30).
    pub fn add(&mut self, name: &str, admin: bool, now: u64) -> Result<String, IdentityError> {
        self.insert(Person::new(name, admin, now)?)
    }

    /// Stores a [`Person::new`] and answers their id.
    pub fn insert(&mut self, person: Person) -> Result<String, IdentityError> {
        let id = person.id.clone();
        self.people.push(person);
        self.save()?;
        Ok(id)
    }

    /// The person an OIDC sign-in with the provider's `rules` is, and whether their record is new
    /// (behaviour 28). The rules decide at every sign-in, so someone they no longer admit is
    /// refused although a record exists. Nothing is stored here.
    pub fn admitted(
        &self,
        id: &Identity,
        rules: &[Rule],
        now: u64,
    ) -> Result<(Person, bool), IdentityError> {
        let pair = (id.iss.clone(), id.sub.clone());
        let known = self.people.iter().find(|p| p.identities.contains(&pair));
        if known.is_some_and(|p| !p.active) {
            return Err(refused("this person was removed"));
        }
        if !rules.iter().any(|r| r.admits(id)) {
            return Err(refused(
                "no membership rule of the provider admits this account",
            ));
        }
        if let Some(p) = known {
            return Ok((p.clone(), false));
        }
        let mut person = Person::new(&display_name(id), false, now)?;
        person.identities.push(pair);
        Ok((person, true))
    }

    /// [`People::admitted`], and stores a new record.
    pub fn admit(
        &mut self,
        id: &Identity,
        rules: &[Rule],
        now: u64,
    ) -> Result<String, IdentityError> {
        match self.admitted(id, rules, now)? {
            (person, true) => self.insert(person),
            (person, false) => Ok(person.id),
        }
    }

    /// Removes a person (behaviour 22); their record stays, inactive.
    pub fn remove(&mut self, id: &str, now: u64) -> Result<(), IdentityError> {
        let p = self
            .people
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| refused("no such person"))?;
        p.active = false;
        p.changed = now;
        self.enrolments.retain(|e| e.person != id);
        self.save()
    }

    /// Makes a person an administrator or not; whoever no longer is one has to sign in again
    /// (behaviour 22).
    pub fn set_admin(&mut self, id: &str, admin: bool, now: u64) -> Result<(), IdentityError> {
        let p = self
            .people
            .iter_mut()
            .find(|p| p.id == id && p.active)
            .ok_or_else(|| refused("no such person"))?;
        if p.admin && !admin {
            p.ended = Some(now);
        }
        p.admin = admin;
        p.changed = now;
        self.save()
    }

    /// The active person and passkey of a credential id.
    pub fn by_credential(&self, credential_id: &[u8]) -> Option<(&Person, &Passkey)> {
        let hex = HEXLOWER.encode(credential_id);
        self.people
            .iter()
            .filter(|p| p.active)
            .find_map(|p| p.passkeys.iter().find(|k| k.id == hex).map(|k| (p, k)))
    }

    /// The active person with the WebAuthn user handle `handle` (behaviour 11).
    pub fn by_handle(&self, handle: &[u8]) -> Option<&Person> {
        let hex = HEXLOWER.encode(handle);
        self.people
            .iter()
            .find(|p| p.active && eq_secret(p.handle.as_bytes(), hex.as_bytes()))
    }

    /// Stores a verified registration of the active person `id` (behaviour 13); a credential id
    /// that anyone has already is refused.
    pub fn add_passkey(&mut self, id: &str, key: Passkey, now: u64) -> Result<(), IdentityError> {
        if self
            .people
            .iter()
            .any(|p| p.passkeys.iter().any(|k| k.id == key.id))
        {
            return Err(refused("the credential is registered already"));
        }
        let p = self
            .people
            .iter_mut()
            .find(|p| p.id == id && p.active)
            .ok_or_else(|| refused("no such person"))?;
        p.passkeys.push(key);
        p.changed = now;
        self.save()
    }

    /// Whether any person has this credential id (behaviour 13).
    pub fn credential_taken(&self, credential_id: &[u8]) -> bool {
        let hex = HEXLOWER.encode(credential_id);
        self.people
            .iter()
            .any(|p| p.passkeys.iter().any(|k| k.id == hex))
    }

    /// Creates an enrolment link for the active person `id` (behaviour 12) and answers its secret,
    /// shown once; only its digest is kept.
    pub fn create_enrolment(
        &mut self,
        id: &str,
        now: u64,
    ) -> Result<Zeroizing<String>, IdentityError> {
        self.create_enrolment_for(id, ENROLMENT_SECONDS, now)
    }

    /// [`People::create_enrolment`] for `seconds`, at most [`ENROLMENT_SECONDS`].
    pub fn create_enrolment_for(
        &mut self,
        id: &str,
        seconds: u64,
        now: u64,
    ) -> Result<Zeroizing<String>, IdentityError> {
        if !self.get(id).is_some_and(|p| p.active) {
            return Err(refused("no such person"));
        }
        let secret = Zeroizing::new(BASE64URL_NOPAD.encode(random::<32>()?.as_ref()));
        self.enrolments.retain(|e| e.expires > now);
        self.enrolments.push(Enrolment {
            digest: digest(&secret),
            person: id.into(),
            expires: now + seconds.min(ENROLMENT_SECONDS),
        });
        self.save()?;
        Ok(secret)
    }

    /// Uses an enrolment link (behaviour 12): it is gone afterwards, whatever follows. Answers the
    /// person who may now register a passkey; it signs nobody in.
    pub fn use_enrolment(&mut self, secret: &str, now: u64) -> Result<String, IdentityError> {
        let d = digest(secret);
        let at = self
            .enrolments
            .iter()
            .position(|e| eq_secret(e.digest.as_bytes(), d.as_bytes()));
        let e = at
            .map(|i| self.enrolments.remove(i))
            .ok_or_else(|| refused("the enrolment link is unknown or was used"))?;
        self.save()?;
        if e.expires <= now {
            return Err(refused("the enrolment link expired"));
        }
        match self.get(&e.person) {
            Some(p) if p.active => Ok(p.id.clone()),
            _ => Err(refused("this person was removed")),
        }
    }

    /// The person and credential for a passkey sign-in (behaviours 15, 16): an active person's
    /// passkey that is not marked as possibly cloned.
    pub fn sign_in_credential(
        &self,
        credential_id: &[u8],
    ) -> Result<(Person, Credential), IdentityError> {
        let (p, k) = self
            .by_credential(credential_id)
            .ok_or_else(|| refused("the passkey is not registered"))?;
        if k.cloned {
            return Err(refused(
                "the passkey is marked as possibly copied; remove it or ask an administrator to clear the mark",
            ));
        }
        Ok((p.clone(), k.credential()?))
    }

    /// Stores the outcome of a passkey sign-in check (behaviour 16): the new counter and time, or
    /// the mark when the counter did not increase.
    pub fn record_sign_in(
        &mut self,
        id: &str,
        credential_id: &[u8],
        outcome: &Result<u32, SignInRefused>,
        now: u64,
    ) -> Result<(), IdentityError> {
        match outcome {
            Ok(counter) => self.update_passkey(id, credential_id, |k| {
                k.counter = *counter;
                k.last_used = now;
            }),
            Err(e) if e.cloned => self.update_passkey(id, credential_id, |k| k.cloned = true),
            Err(_) => Ok(()),
        }
    }

    /// Removes a passkey (behaviour 17). Every session of the person ends, not only those signed in
    /// with it: a lost device may hold one that was signed in another way.
    pub fn remove_passkey(
        &mut self,
        id: &str,
        credential_id: &[u8],
        now: u64,
    ) -> Result<(), IdentityError> {
        let hex = HEXLOWER.encode(credential_id);
        let p = self
            .people
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| refused("no such person"))?;
        let before = p.passkeys.len();
        p.passkeys.retain(|k| k.id != hex);
        if p.passkeys.len() == before {
            return Err(refused("no such passkey"));
        }
        p.changed = now;
        p.ended = Some(now);
        self.save()
    }

    /// Applies `change` to the passkey `credential_id` of person `id` and saves.
    pub fn update_passkey(
        &mut self,
        id: &str,
        credential_id: &[u8],
        change: impl FnOnce(&mut Passkey),
    ) -> Result<(), IdentityError> {
        let hex = HEXLOWER.encode(credential_id);
        let key = self
            .people
            .iter_mut()
            .find(|p| p.id == id)
            .and_then(|p| p.passkeys.iter_mut().find(|k| k.id == hex))
            .ok_or_else(|| refused("no such passkey"))?;
        change(key);
        self.save()
    }
}

#[cfg(test)]
mod tests;
