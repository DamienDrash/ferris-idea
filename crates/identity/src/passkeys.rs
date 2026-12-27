//! The passkey ceremonies of the server (`SPEC-0385` behaviours 11–17, 19 and 25): registration
//! options for a signed-in person or an enrolment link, the registration check that stores the
//! passkey, sign-in options, and the sign-in check that records the counter (or the mark of a
//! possible copy) and creates a session. The listener only carries the bytes; everything that
//! decides lives here.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use data_encoding::{BASE64URL_NOPAD, HEXLOWER};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::people::{Passkey, People, Person};
use crate::sessions::{Method, SessionRef, Sessions};
use crate::webauthn::{self, Challenges, RelyingParty};
use crate::{IdentityError, KeyRing};

fn refused(what: &str) -> IdentityError {
    IdentityError::Refused(what.into())
}

/// A base64url field of the JSON the page sends.
fn field(v: &Value, key: &str) -> Result<Vec<u8>, IdentityError> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| BASE64URL_NOPAD.decode(s.as_bytes()).ok())
        .ok_or_else(|| refused("a field of the passkey's answer is missing or not base64url"))
}

/// Who asks for registration options (behaviour 11).
#[derive(Debug, Clone, Copy)]
pub enum Registrant<'a> {
    /// A signed-in person: the value of their session cookie. Only a sign-in with a passkey or the
    /// owner credential of the last 10 minutes counts.
    Session(&'a str),
    /// The secret of an enrolment link (behaviour 12); used up by asking.
    Enrolment(&'a str),
}

/// A registration as the browser sends it (behaviour 13).
#[derive(Debug, Clone, Copy)]
pub struct Registration<'a> {
    /// The user handle of the options, `user.id`.
    pub user: &'a [u8],
    /// `clientDataJSON`.
    pub client_data_json: &'a [u8],
    /// `attestationObject`.
    pub attestation_object: &'a [u8],
    /// The transports the browser named.
    pub transports: &'a [String],
    /// The name the person gives the passkey.
    pub name: &'a str,
}

/// A sign-in as the browser sends it (behaviour 15).
#[derive(Debug, Clone, Copy)]
pub struct Assertion<'a> {
    /// The credential id.
    pub credential_id: &'a [u8],
    /// `clientDataJSON`.
    pub client_data_json: &'a [u8],
    /// `authenticatorData`.
    pub authenticator_data: &'a [u8],
    /// `signature`.
    pub signature: &'a [u8],
    /// `userHandle`, when the browser sent one.
    pub user_handle: Option<&'a [u8]>,
}

/// The fields of a passkey check as the page sends them.
struct Fields {
    id: Vec<u8>,
    client: Vec<u8>,
    data: Vec<u8>,
    signature: Vec<u8>,
    handle: Option<Vec<u8>>,
}

impl Fields {
    fn of(v: &Value) -> Result<Self, IdentityError> {
        Ok(Self {
            id: field(v, "id")?,
            client: field(v, "clientDataJSON")?,
            data: field(v, "authenticatorData")?,
            signature: field(v, "signature")?,
            handle: match v.get("userHandle") {
                None | Some(Value::Null) => None,
                Some(_) => Some(field(v, "userHandle")?),
            },
        })
    }
}

/// A person, as the audit record names them (behaviour 32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    /// The person's id.
    pub id: String,
    /// Their display name.
    pub name: String,
}

impl Who {
    pub(crate) fn of(p: &Person) -> Self {
        Self {
            id: p.id.clone(),
            name: p.name.clone(),
        }
    }

    /// `person:<id> (<name>)`.
    pub fn actor(&self) -> String {
        format!("person:{} ({})", self.id, self.name)
    }
}

/// How an audit record names a passkey (behaviour 32): `passkey:` and the first 16 hex digits of
/// the SHA-256 of its credential id, never the id itself.
pub fn credential_label(credential_id: &[u8]) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, credential_id);
    format!("passkey:{}", &HEXLOWER.encode(d.as_ref())[..16])
}

/// Why a passkey whose audit entry could not be written is not stored.
const UNRECORDED: &str = "the audit log could not take the entry; the passkey was not stored";

/// The server's passkey desk.
pub struct Desk {
    rp: RelyingParty,
    dir: PathBuf,
    keys: KeyRing,
    gate: Mutex<()>,
    challenges: Challenges,
    sessions: Arc<Sessions>,
}

fn handle_of(p: &Person) -> Result<Vec<u8>, IdentityError> {
    HEXLOWER
        .decode(p.handle.as_bytes())
        .map_err(|_| IdentityError::Corrupt("a person record is damaged".into()))
}

impl Desk {
    /// The desk of the relying party `rp` over the people store in `dir` and the server's
    /// `sessions`.
    pub fn new(rp: RelyingParty, dir: &Path, keys: KeyRing, sessions: Arc<Sessions>) -> Self {
        Self {
            rp,
            dir: dir.to_path_buf(),
            keys,
            gate: Mutex::new(()),
            challenges: Challenges::default(),
            sessions,
        }
    }

    /// The people store as it is on disk now, so that a person or an enrolment link another
    /// process added is seen, held under a lock beside it so no other writer's change is lost.
    fn people(&self) -> Result<(MutexGuard<'_, ()>, File, People), IdentityError> {
        let gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        let (lock, people) = People::locked(&self.dir, self.keys.clone())?;
        Ok((gate, lock, people))
    }

    /// Registration options (behaviour 11) for a person who signed in with a passkey just now or
    /// the person of an enrolment link, with their existing passkeys excluded.
    pub fn registration_options(
        &self,
        who: Registrant<'_>,
        now: u64,
    ) -> Result<(Who, Value), IdentityError> {
        let (_gate, _lock, mut people) = self.people()?;
        let (id, session) = match who {
            Registrant::Session(cookie) => {
                let session = self
                    .sessions
                    .check(cookie, now)
                    .ok_or_else(|| refused("sign in first"))?;
                if !session.may_register(now) {
                    return Err(refused(
                        "another passkey needs a sign-in with a passkey in the last 10 minutes, or \
                         an administrator's code",
                    ));
                }
                (session.person, Some(SessionRef::of(cookie)))
            }
            Registrant::Enrolment(secret) => (people.use_enrolment(secret, now)?, None),
        };
        let p = people
            .get(&id)
            .filter(|p| p.active)
            .ok_or_else(|| refused("no such person"))?;
        let exclude = p
            .passkeys
            .iter()
            .filter_map(|k| k.credential().ok().map(|c| c.id))
            .collect::<Vec<_>>();
        let options = self.challenges.registration_options(
            &self.rp,
            &handle_of(p)?,
            &p.name,
            &exclude,
            session,
            now,
        )?;
        Ok((Who::of(p), options))
    }

    /// Checks a registration (behaviour 13) and stores the passkey with the person whose options
    /// issued the challenge; answers the person and the passkey's [`credential_label`]. Options a
    /// session asked for complete only while it is live; this is no use of it.
    ///
    /// `record` writes the audit entry of the person, the label and the outcome (`ok` or
    /// `failed`) and answers whether it is written. It runs before the passkey is stored, so no
    /// stored passkey is without its entry: when it answers `false` nothing is stored, and a
    /// passkey that could not be stored after its entry gets a second one, `failed`.
    pub fn register(
        &self,
        r: &Registration<'_>,
        now: u64,
        record: &dyn Fn(&Who, &str, &str) -> bool,
    ) -> Result<(Who, String), IdentityError> {
        let (_gate, _lock, mut people) = self.people()?;
        let p = people
            .by_handle(r.user)
            .ok_or_else(|| refused("no such person"))?;
        let who = Who::of(p);
        let credential = webauthn::verify_registration(
            &self.rp,
            &self.challenges,
            &handle_of(p)?,
            r.client_data_json,
            r.attestation_object,
            |id| people.credential_taken(id),
            |session| self.sessions.keeps(session, false, now),
            now,
        )?;
        let key = Passkey::new(&credential, r.name, r.transports, now);
        let label = credential_label(&credential.id);
        if !record(&who, &label, "ok") {
            return Err(IdentityError::Io(UNRECORDED.into()));
        }
        if let Err(e) = people.add_passkey(&who.id, key, now) {
            record(&who, &label, "failed");
            return Err(e);
        }
        Ok((who, label))
    }

    /// Whether the refused start of `address` is to be recorded ([`Sessions::newly_limited`]).
    pub fn newly_limited(&self, address: &str) -> bool {
        self.sessions.newly_limited(address)
    }

    /// Sign-in options (behaviour 14); more than 10 starts a minute from `address` are refused
    /// (behaviour 25).
    pub fn sign_in_options(&self, address: &str, now: u64) -> Result<Value, IdentityError> {
        self.sessions.allow_start(address, now)?;
        self.challenges.sign_in_options(&self.rp, now)
    }

    /// Checks a sign-in (behaviours 15, 16), stores the new counter or the mark, and creates a
    /// session (behaviour 19). Answers the person and the cookie's value.
    pub fn sign_in(
        &self,
        a: &Assertion<'_>,
        now: u64,
    ) -> Result<(Who, Zeroizing<String>), IdentityError> {
        let (_gate, _lock, mut people) = self.people()?;
        let (p, credential) = people.sign_in_credential(a.credential_id)?;
        let outcome = webauthn::verify_sign_in(
            &self.rp,
            &self.challenges,
            &credential,
            &handle_of(&p)?,
            a.client_data_json,
            a.authenticator_data,
            a.signature,
            a.user_handle,
            now,
        );
        people.record_sign_in(&p.id, a.credential_id, &outcome, now)?;
        outcome.map_err(|e| e.error)?;
        let cookie = self
            .sessions
            .create(&p.id, Method::Passkey(a.credential_id.to_vec()), now)?;
        Ok((Who::of(&p), cookie))
    }

    /// Whether `session` lives and was signed in strongly enough to be released (`SPEC-0323`
    /// behaviour 104); its person.
    fn releasable(&self, session: &SessionRef, now: u64) -> Result<String, IdentityError> {
        let s = self
            .sessions
            .look(session, now)
            .ok_or_else(|| refused("the sign-in is over"))?;
        if !s.strong(now) {
            return Err(refused("the sign-in was made without a passkey"));
        }
        Ok(s.person)
    }

    /// Options of the check with which an admin releases the sign-in `session` for commands in
    /// `room` (`SPEC-0323` behaviour 104); at most 10 a minute.
    pub fn release_options(
        &self,
        session: &SessionRef,
        room: &str,
        now: u64,
    ) -> Result<Value, IdentityError> {
        self.releasable(session, now)?;
        self.sessions
            .allow_start(&format!("release:{}", session.id()), now)?;
        self.challenges
            .release_options(&self.rp, session, room, now)
    }

    /// Checks the answer `v` to [`Desk::release_options`] for the same `session` and `room`: a passkey
    /// of the person who is signed in there, checked as at a sign-in. Answers the person and the
    /// passkey's [`credential_label`].
    pub fn release_json(
        &self,
        session: &SessionRef,
        room: &str,
        v: &Value,
        now: u64,
    ) -> Result<(Who, String), IdentityError> {
        let a = Fields::of(v)?;
        let (_gate, _lock, mut people) = self.people()?;
        let (p, credential) = people.sign_in_credential(&a.id)?;
        let outcome = webauthn::verify_release(
            &self.rp,
            &self.challenges,
            &credential,
            &handle_of(&p)?,
            &webauthn::Assertion {
                client_data_json: &a.client,
                authenticator_data: &a.data,
                signature: &a.signature,
                user_handle: a.handle.as_deref(),
            },
            session,
            room,
            now,
        );
        people.record_sign_in(&p.id, &a.id, &outcome, now)?;
        outcome.map_err(|e| e.error)?;
        // Last: the sign-in may have ended while the person looked at the browser's dialog.
        if self.releasable(session, now)? != p.id {
            return Err(refused("the passkey belongs to another person"));
        }
        Ok((Who::of(&p), credential_label(&a.id)))
    }

    /// [`Desk::register`] for the JSON the page sends: `user`, `clientDataJSON` and
    /// `attestationObject` in base64url, `transports` and `name`.
    pub fn register_json(
        &self,
        v: &Value,
        now: u64,
        record: &dyn Fn(&Who, &str, &str) -> bool,
    ) -> Result<(Who, String), IdentityError> {
        let transports: Vec<String> = v
            .get("transports")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let r = Registration {
            user: &field(v, "user")?,
            client_data_json: &field(v, "clientDataJSON")?,
            attestation_object: &field(v, "attestationObject")?,
            transports: &transports,
            name: v.get("name").and_then(Value::as_str).unwrap_or("Passkey"),
        };
        self.register(&r, now, record)
    }

    /// [`Desk::sign_in`] for the JSON the page sends: `id`, `clientDataJSON`,
    /// `authenticatorData`, `signature` and the optional `userHandle` in base64url. Answers the
    /// passkey's [`credential_label`] too.
    pub fn sign_in_json(
        &self,
        v: &Value,
        now: u64,
    ) -> Result<(Who, Zeroizing<String>, String), IdentityError> {
        let f = Fields::of(v)?;
        let a = Assertion {
            credential_id: &f.id,
            client_data_json: &f.client,
            authenticator_data: &f.data,
            signature: &f.signature,
            user_handle: f.handle.as_deref(),
        };
        let (who, cookie) = self.sign_in(&a, now)?;
        Ok((who, cookie, credential_label(&f.id)))
    }

    /// Sign-out (behaviour 22): ends the session of `cookie`; answers its person when there was
    /// one.
    pub fn sign_out(&self, cookie: &str, now: u64) -> Option<Who> {
        let session = self.sessions.check(cookie, now)?;
        self.sessions.end(cookie);
        let (_gate, _lock, people) = self.people().ok()?;
        Some(people.get(&session.person).map_or_else(
            || Who {
                id: session.person.clone(),
                name: String::new(),
            },
            Who::of,
        ))
    }
}

#[cfg(test)]
mod tests;
