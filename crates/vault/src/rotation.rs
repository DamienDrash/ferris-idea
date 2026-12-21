//! Rotating a database role's password from the vault (`SPEC-0370`, ADR-0033 D6 and the decision
//! of 2026-12-10 on question 7).
//!
//! This module holds what does not need a connection: the new value, and the one statement that
//! changes the password of the role the connection is logged in as. The order — the target first,
//! then the vault, the target set back when the vault cannot be written — is the caller's
//! (`ferris-idea-mcp`, `vault_rotate`).

use data_encoding::BASE64;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::VaultError;
use crate::generate::{Charset, Policy};

/// Length of a rotated value: 32 letters and digits, about 190 bits.
pub const ROTATED_LENGTH: usize = 32;
/// PBKDF2 iterations of the SCRAM verifier, PostgreSQL's default.
pub const SCRAM_ITERATIONS: u32 = 4096;

/// The database engines whose role password Ferris IDEA can change (behaviour 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleEngine {
    /// PostgreSQL 10 and later.
    PostgreSql,
    /// MySQL 5.7.6 and later, MariaDB 10.2 and later.
    MySql,
}

/// A new value for a rotation: letters and digits only, so no statement needs to escape it.
pub fn new_value() -> Result<Zeroizing<String>, VaultError> {
    crate::generate::generate(Policy {
        length: ROTATED_LENGTH,
        charset: Charset::Alphanumeric,
    })
}

/// Whether `value` can be written into the statement for `engine` without depending on the
/// server's settings; the current value must pass too, since a failed vault write sets it back
/// (behaviour 5). PostgreSQL gets a verifier and takes any value; MySQL's backslash handling
/// depends on `sql_mode`, so a value with `\` or `'` is refused there.
pub fn check_settable(engine: RoleEngine, value: &str) -> Result<(), VaultError> {
    if value.contains('\0') || value.chars().any(char::is_control) {
        return Err(VaultError::Refused(
            "the value holds a control character, which no password statement takes".into(),
        ));
    }
    if engine == RoleEngine::MySql && value.contains(['\\', '\'']) {
        return Err(VaultError::Refused(
            "the current value holds `\\` or `'`, which MySQL reads differently under different \
             sql_mode settings, so it could not be set back safely"
                .into(),
        ));
    }
    Ok(())
}

/// The statement that sets the password of the logged-in role to `value` (behaviour 3). For
/// PostgreSQL it carries a SCRAM-SHA-256 verifier made here, so the value itself never reaches the
/// server or its statement log; MySQL takes the value and masks it in its own logs.
pub fn set_own_password(engine: RoleEngine, value: &str) -> Result<Zeroizing<String>, VaultError> {
    check_settable(engine, value)?;
    Ok(Zeroizing::new(match engine {
        RoleEngine::PostgreSql => {
            let salt = crate::crypto::random::<16>()?;
            format!(
                "ALTER ROLE CURRENT_USER PASSWORD '{}'",
                scram_verifier(value, &salt, SCRAM_ITERATIONS).as_str()
            )
        }
        RoleEngine::MySql => format!("ALTER USER CURRENT_USER() IDENTIFIED BY '{value}'"),
    }))
}

/// PostgreSQL's stored form of a SCRAM-SHA-256 password (RFC 5802, RFC 7677):
/// `SCRAM-SHA-256$<iterations>:<salt>$<StoredKey>:<ServerKey>`, base64.
pub fn scram_verifier(password: &str, salt: &[u8], iterations: u32) -> Zeroizing<String> {
    let salted = pbkdf2_sha256(password.as_bytes(), salt, iterations);
    let client_key = hmac(salted.as_ref(), b"Client Key");
    let stored_key = Sha256::digest(client_key.as_ref());
    let server_key = hmac(salted.as_ref(), b"Server Key");
    Zeroizing::new(format!(
        "SCRAM-SHA-256${iterations}:{}${}:{}",
        BASE64.encode(salt),
        BASE64.encode(&stored_key),
        BASE64.encode(server_key.as_ref())
    ))
}

fn hmac(key: &[u8], msg: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut mac =
        <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(msg);
    Zeroizing::new(mac.finalize().into_bytes().into())
}

/// PBKDF2-HMAC-SHA-256 with one block of output (RFC 8018 section 5.2).
fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> Zeroizing<[u8; 32]> {
    let mut first = salt.to_vec();
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac(password, &first);
    let mut out = u.clone();
    for _ in 1..iterations {
        u = hmac(password, u.as_ref());
        for (o, b) in out.iter_mut().zip(u.iter()) {
            *o ^= b;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A verifier computed independently (Python's `hashlib.pbkdf2_hmac` and `hmac`) for a
    /// made-up password and salt.
    #[test]
    fn the_verifier_matches_an_independent_computation() {
        assert_eq!(
            scram_verifier("pencil", b"0123456789abcdef", 4096).as_str(),
            "SCRAM-SHA-256$4096:MDEyMzQ1Njc4OWFiY2RlZg==$nQpbZ77WudtqufPwikHXGRt6g2QJ4zns8bZLw273DRM=:jn2amWP1q1h+jgjy0YTO14S6/F02SV7taipOeB7ef20="
        );
    }

    #[test]
    fn statements_change_only_the_logged_in_role_and_hide_the_value_from_postgres() {
        let value = new_value().unwrap();
        assert_eq!(value.len(), ROTATED_LENGTH);
        assert!(value.chars().all(|c| c.is_ascii_alphanumeric()));
        let pg = set_own_password(RoleEngine::PostgreSql, &value).unwrap();
        assert!(pg.starts_with("ALTER ROLE CURRENT_USER PASSWORD 'SCRAM-SHA-256$4096:"));
        assert!(
            !pg.contains(value.as_str()),
            "PostgreSQL never gets the value"
        );
        assert_ne!(
            *pg,
            *set_own_password(RoleEngine::PostgreSql, &value).unwrap(),
            "a fresh salt each time"
        );
        assert_eq!(
            set_own_password(RoleEngine::MySql, "Abc123def456")
                .unwrap()
                .as_str(),
            "ALTER USER CURRENT_USER() IDENTIFIED BY 'Abc123def456'"
        );
        // A current value that MySQL could read two ways cannot be set back: refused up front.
        for bad in ["it's-a-value", r"back\slash-value"] {
            assert!(check_settable(RoleEngine::MySql, bad).is_err(), "{bad}");
            assert!(check_settable(RoleEngine::PostgreSql, bad).is_ok(), "{bad}");
        }
        assert!(check_settable(RoleEngine::PostgreSql, "line\nbreak-value").is_err());
    }
}
