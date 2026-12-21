//! Sessions of the server (`SPEC-0385` behaviours 19–25): 256-bit ids given to the browser as a
//! `__Host-` cookie and kept only as SHA-256 in memory, idle and absolute limits, at most 16 per
//! person, ending by person or passkey, the step-up that caps `runner` and `admin`, and the rate
//! limit on starting sign-ins.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use data_encoding::{BASE64URL_NOPAD, HEXLOWER};
use zeroize::Zeroizing;

use crate::{IdentityError, random};

/// The cookie's name.
pub const COOKIE: &str = "__Host-ferris-sid";
/// A session ends after this many seconds without a request…
pub const IDLE_SECONDS: u64 = 30 * 60;
/// …and this many seconds after its sign-in.
pub const ABSOLUTE_SECONDS: u64 = 12 * 3600;
/// A passkey sign-in is strong for this many seconds (behaviour 24).
pub const STRONG_SECONDS: u64 = 12 * 3600;
/// The most sessions of one person.
pub const PER_PERSON: usize = 16;
/// The most sign-in starts per address and minute (behaviour 25).
pub const STARTS_PER_MINUTE: usize = 10;

/// How a session was signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    /// OIDC through the provider with this id.
    Oidc(String),
    /// A passkey; the credential id.
    Passkey(Vec<u8>),
    /// The owner credential of SPEC-0325.
    Owner,
}

/// What a session knows (behaviour 20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// The person's id.
    pub person: String,
    /// How it was signed in.
    pub method: Method,
    /// When, Unix seconds.
    pub signed_in: u64,
    /// The last request.
    pub last_seen: u64,
}

impl Session {
    /// Whether it may hold `runner` or `admin` at `now` (behaviour 24).
    pub fn strong(&self, now: u64) -> bool {
        match self.method {
            Method::Owner => true,
            Method::Passkey(_) => now < self.signed_in + STRONG_SECONDS,
            Method::Oidc(_) => false,
        }
    }

    /// The room role this session acts with, given the person's role in the room: `runner` and
    /// `admin` become `editor` without a strong sign-in (behaviours 24, 29).
    pub fn cap_role<'a>(&self, role: &'a str, now: u64) -> &'a str {
        match role {
            "runner" | "admin" if !self.strong(now) => "editor",
            other => other,
        }
    }

    /// Refuses a right that needs a strong sign-in in a session without one (behaviour 24).
    pub fn check_right(&self, right: &str, now: u64) -> Result<(), IdentityError> {
        let needs = matches!(right, "run" | "debug" | "agents" | "ports" | "admin");
        if needs && !self.strong(now) {
            return Err(IdentityError::Refused(format!(
                "not_granted: `{right}` needs a sign-in with a passkey in the last 12 hours"
            )));
        }
        Ok(())
    }
}

fn digest(cookie: &str) -> String {
    HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, cookie.as_bytes()).as_ref())
}

/// The live sessions, in memory only.
#[derive(Default)]
pub struct Sessions {
    live: Mutex<BTreeMap<String, Session>>,
    starts: Mutex<HashMap<String, Vec<u64>>>,
}

impl Sessions {
    /// Creates a session (behaviour 19) and answers the cookie's value. A sign-in never reuses
    /// an id the browser sent; a 17th session of the person ends the oldest.
    pub fn create(
        &self,
        person: &str,
        method: Method,
        now: u64,
    ) -> Result<Zeroizing<String>, IdentityError> {
        let value = Zeroizing::new(BASE64URL_NOPAD.encode(random::<32>()?.as_ref()));
        let mut live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        live.retain(|_, s| alive(s, now));
        let mut own: Vec<(u64, String)> = live
            .iter()
            .filter(|(_, s)| s.person == person)
            .map(|(k, s)| (s.signed_in, k.clone()))
            .collect();
        own.sort();
        while own.len() >= PER_PERSON {
            live.remove(&own.remove(0).1);
        }
        let session = Session {
            person: person.into(),
            method,
            signed_in: now,
            last_seen: now,
        };
        live.insert(digest(&value), session);
        Ok(value)
    }

    /// The session of `cookie` at `now`, refreshing its last request; `None` when unknown or
    /// past a limit (behaviour 21).
    pub fn check(&self, cookie: &str, now: u64) -> Option<Session> {
        let mut live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let key = digest(cookie);
        let s = live.get_mut(&key)?;
        if !alive(s, now) {
            live.remove(&key);
            return None;
        }
        s.last_seen = now;
        Some(s.clone())
    }

    /// Sign-out (behaviour 22).
    pub fn end(&self, cookie: &str) -> bool {
        self.live
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&digest(cookie))
            .is_some()
    }

    /// Ends the person's sessions, or only those signed in with `credential`; answers how many.
    /// The caller closes their live connections (behaviours 17, 22).
    pub fn end_person(&self, person: &str, credential: Option<&[u8]>) -> usize {
        let mut live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let before = live.len();
        live.retain(|_, s| {
            let hit = s.person == person
                && credential.is_none_or(|c| matches!(&s.method, Method::Passkey(id) if id == c));
            !hit
        });
        before - live.len()
    }

    /// Live sessions by kind (`oidc`, `passkey`, `owner`), without ids (behaviour 49).
    pub fn counts(&self, now: u64) -> BTreeMap<&'static str, usize> {
        let live = self.live.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = BTreeMap::new();
        for s in live.values().filter(|s| alive(s, now)) {
            let kind = match s.method {
                Method::Oidc(_) => "oidc",
                Method::Passkey(_) => "passkey",
                Method::Owner => "owner",
            };
            *out.entry(kind).or_default() += 1;
        }
        out
    }

    /// Counts a sign-in start from `address`; refused beyond 10 per minute (behaviour 25).
    pub fn allow_start(&self, address: &str, now: u64) -> Result<(), IdentityError> {
        let mut starts = self.starts.lock().unwrap_or_else(|e| e.into_inner());
        starts.retain(|_, v| {
            v.retain(|t| t + 60 > now);
            !v.is_empty()
        });
        let v = starts.entry(address.into()).or_default();
        if v.len() >= STARTS_PER_MINUTE {
            return Err(IdentityError::Refused(
                "too many sign-ins from this address; wait a minute".into(),
            ));
        }
        v.push(now);
        Ok(())
    }
}

fn alive(s: &Session, now: u64) -> bool {
    now < s.last_seen + IDLE_SECONDS && now < s.signed_in + ABSOLUTE_SECONDS
}

/// The `Set-Cookie` value of a session (behaviour 19).
pub fn set_cookie(value: &str) -> String {
    format!("{COOKIE}={value}; Secure; HttpOnly; SameSite=Strict; Path=/")
}

#[cfg(test)]
mod tests;
