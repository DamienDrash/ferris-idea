//! Preview tickets and cookie tokens (`SPEC-0387` behaviours 12–13): bound to one preview host and
//! one person, MAC'd with HMAC-SHA-256 under a key the server makes in memory at start, so a
//! restart ends every token. A ticket lives 30 s and is used once; a token lives at most 8 hours.

use std::collections::HashMap;
use std::sync::Mutex;

use data_encoding::BASE64URL_NOPAD;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

/// How long a ticket lives, in seconds.
pub const TICKET_SECONDS: u64 = 30;
/// How long a cookie token lives, in seconds.
pub const TOKEN_SECONDS: u64 = 8 * 60 * 60;
/// The cookie's name: `__Host-` so it is only ever set by and sent to this exact host.
pub const COOKIE: &str = "__Host-ferris-preview";
/// Most tickets that are issued and neither used nor expired at once.
pub const MAX_OPEN_TICKETS: usize = 10_000;

/// Why a ticket or token was refused. The text names no part of the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    /// Not well formed, a wrong tag, or another server key.
    #[error("not a valid preview credential")]
    Invalid,
    /// For another preview host, or a ticket where a token is needed and the other way round.
    #[error("the credential is for something else")]
    Foreign,
    /// Past its time.
    #[error("the credential has expired")]
    Expired,
    /// A ticket used before.
    #[error("the ticket was used already")]
    Used,
    /// Too many open tickets.
    #[error("too many open preview tickets")]
    Busy,
}

#[derive(Serialize, Deserialize)]
struct Claims {
    /// `t` ticket or `c` cookie token.
    k: String,
    /// The preview host.
    h: String,
    /// The person.
    p: String,
    /// Expiry, Unix seconds.
    e: u64,
    /// 128 random bits, hex.
    n: String,
}

/// The server's preview key and the tickets used so far.
pub struct PreviewKeys {
    key: hmac::Key,
    rng: SystemRandom,
    /// Nonces of used tickets, with their expiry.
    used: Mutex<HashMap<String, u64>>,
    /// Nonces of issued tickets not yet used, with their expiry.
    open: Mutex<HashMap<String, u64>>,
}

impl Default for PreviewKeys {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewKeys {
    /// A new random key, in memory only.
    pub fn new() -> Self {
        let rng = SystemRandom::new();
        let key = hmac::Key::generate(hmac::HMAC_SHA256, &rng).expect("the system's random source");
        Self {
            key,
            rng,
            used: Mutex::new(HashMap::new()),
            open: Mutex::new(HashMap::new()),
        }
    }

    fn nonce(&self) -> String {
        let mut n = [0u8; 16];
        self.rng.fill(&mut n).expect("the system's random source");
        n.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn seal(&self, claims: &Claims) -> String {
        let body = serde_json::to_vec(claims).expect("claims serialise");
        let tag = hmac::sign(&self.key, &body);
        format!(
            "{}.{}",
            BASE64URL_NOPAD.encode(&body),
            BASE64URL_NOPAD.encode(tag.as_ref())
        )
    }

    fn open_sealed(
        &self,
        value: &str,
        kind: &str,
        host: &str,
        now: u64,
    ) -> Result<Claims, AuthError> {
        let (body, tag) = value.split_once('.').ok_or(AuthError::Invalid)?;
        let body = BASE64URL_NOPAD
            .decode(body.as_bytes())
            .map_err(|_| AuthError::Invalid)?;
        let tag = BASE64URL_NOPAD
            .decode(tag.as_bytes())
            .map_err(|_| AuthError::Invalid)?;
        hmac::verify(&self.key, &body, &tag).map_err(|_| AuthError::Invalid)?;
        let claims: Claims = serde_json::from_slice(&body).map_err(|_| AuthError::Invalid)?;
        if claims.k != kind || !claims.h.eq_ignore_ascii_case(host) {
            return Err(AuthError::Foreign);
        }
        if now >= claims.e {
            return Err(AuthError::Expired);
        }
        Ok(claims)
    }

    /// A ticket for `person` to open the preview `host`, valid for [`TICKET_SECONDS`] from `now`
    /// (Unix seconds).
    pub fn ticket(&self, host: &str, person: &str, now: u64) -> Result<String, AuthError> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        open.retain(|_, e| *e > now);
        if open.len() >= MAX_OPEN_TICKETS {
            return Err(AuthError::Busy);
        }
        let claims = Claims {
            k: "t".into(),
            h: host.to_ascii_lowercase(),
            p: person.into(),
            e: now + TICKET_SECONDS,
            n: self.nonce(),
        };
        open.insert(claims.n.clone(), claims.e);
        Ok(self.seal(&claims))
    }

    /// Uses a ticket for `host`: answers the person and a cookie token for them, once.
    pub fn redeem(
        &self,
        ticket: &str,
        host: &str,
        now: u64,
    ) -> Result<(String, String), AuthError> {
        let claims = self.open_sealed(ticket, "t", host, now)?;
        {
            let mut used = self.used.lock().unwrap_or_else(|e| e.into_inner());
            used.retain(|_, e| *e > now);
            if used.insert(claims.n.clone(), claims.e).is_some() {
                return Err(AuthError::Used);
            }
        }
        self.open
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&claims.n);
        let token = self.seal(&Claims {
            k: "c".into(),
            h: claims.h,
            p: claims.p.clone(),
            e: now + TOKEN_SECONDS,
            n: self.nonce(),
        });
        Ok((claims.p, token))
    }

    /// Checks a cookie token for `host`: answers the person.
    pub fn check(&self, token: &str, host: &str, now: u64) -> Result<String, AuthError> {
        Ok(self.open_sealed(token, "c", host, now)?.p)
    }

    /// The `Set-Cookie` value for a token (behaviour 13).
    pub fn set_cookie(token: &str) -> String {
        format!("{COOKIE}={token}; Secure; HttpOnly; SameSite=Lax; Path=/; Max-Age={TOKEN_SECONDS}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "p3000-k3x9q2m7ab.preview.example.net";
    const OTHER: &str = "p3001-k3x9q2m7ab.preview.example.net";

    /// SPEC-0387 AK-5: a ticket is used once, for its host, within 30 s.
    #[test]
    fn a_ticket_is_used_once_for_its_host_in_time() {
        let keys = PreviewKeys::new();
        let t = keys.ticket(HOST, "ana", 1000).unwrap();
        assert_eq!(
            keys.redeem(&t, OTHER, 1000).unwrap_err(),
            AuthError::Foreign
        );
        assert_eq!(
            keys.redeem(&t, HOST, 1000 + TICKET_SECONDS).unwrap_err(),
            AuthError::Expired
        );
        let (person, token) = keys.redeem(&t, &HOST.to_ascii_uppercase(), 1010).unwrap();
        assert_eq!(person, "ana");
        assert_eq!(keys.redeem(&t, HOST, 1011).unwrap_err(), AuthError::Used);
        // A ticket is no token, and a token no ticket.
        assert_eq!(keys.check(&t, HOST, 1010).unwrap_err(), AuthError::Foreign);
        assert_eq!(
            keys.redeem(&token, HOST, 1010).unwrap_err(),
            AuthError::Foreign
        );
        assert_eq!(keys.check(&token, HOST, 1010).unwrap(), "ana");
    }

    /// SPEC-0387 AK-5: a token only for its host, until it expires; a changed byte or another
    /// server key is refused.
    #[test]
    fn a_token_is_bound_to_its_host_key_and_time() {
        let keys = PreviewKeys::new();
        let t = keys.ticket(HOST, "ana", 0).unwrap();
        let (_, token) = keys.redeem(&t, HOST, 0).unwrap();
        assert_eq!(
            keys.check(&token, OTHER, 1).unwrap_err(),
            AuthError::Foreign
        );
        assert_eq!(keys.check(&token, HOST, TOKEN_SECONDS - 1).unwrap(), "ana");
        assert_eq!(
            keys.check(&token, HOST, TOKEN_SECONDS).unwrap_err(),
            AuthError::Expired
        );
        let mut bytes = token.clone().into_bytes();
        bytes[3] = if bytes[3] == b'A' { b'B' } else { b'A' };
        let changed = String::from_utf8(bytes).unwrap();
        assert_eq!(
            keys.check(&changed, HOST, 1).unwrap_err(),
            AuthError::Invalid
        );
        assert_eq!(
            PreviewKeys::new().check(&token, HOST, 1).unwrap_err(),
            AuthError::Invalid
        );
        assert_eq!(keys.check("", HOST, 1).unwrap_err(), AuthError::Invalid);
        assert_eq!(
            keys.check("a.b.c", HOST, 1).unwrap_err(),
            AuthError::Invalid
        );
        let cookie = PreviewKeys::set_cookie(&token);
        assert!(cookie.starts_with("__Host-ferris-preview="), "{cookie}");
        for part in ["; Secure", "; HttpOnly", "; SameSite=Lax", "; Path=/"] {
            assert!(cookie.contains(part), "{cookie}");
        }
        assert!(!cookie.contains("Domain="), "{cookie}");
    }

    /// Open tickets are bounded; expired ones make room again.
    #[test]
    fn open_tickets_are_bounded() {
        let keys = PreviewKeys::new();
        for _ in 0..MAX_OPEN_TICKETS {
            keys.ticket(HOST, "ana", 0).unwrap();
        }
        assert_eq!(keys.ticket(HOST, "ana", 0).unwrap_err(), AuthError::Busy);
        assert!(keys.ticket(HOST, "ana", TICKET_SECONDS).is_ok());
    }
}
