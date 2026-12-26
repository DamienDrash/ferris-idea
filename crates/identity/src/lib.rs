//! Identity and audit of `ferris-idea serve` (`SPEC-0385`, ADR-0044): OIDC sign-in with PKCE,
//! passkeys, people and the room roles of `SPEC-0323`, a sealed hash-chained audit log and
//! encryption at rest with key rotation. The crate opens no network connection; the caller
//! carries the bytes of every request to an identity provider.

pub mod at_rest;
pub mod audit;
pub mod cbor;
#[cfg(unix)]
pub mod credentials;
pub mod jose;
#[cfg(unix)]
pub mod keyfile;
pub mod keys;
#[cfg(test)]
mod leak_tests;
pub mod log;
pub mod oidc;
pub mod passkeys;
pub mod people;
pub mod platform;
mod private;
pub mod provider;
pub mod rooms;
pub mod service;
pub mod sessions;
#[cfg(test)]
mod testing;
#[cfg(unix)]
pub mod unit_state;
pub mod webauthn;

pub use keys::{Kek, KeyProvider, KeyRing, MemoryProvider};

/// Why an identity operation failed. Messages never hold key material, tokens or plaintext.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    /// A file could not be read or written.
    #[error("{0}")]
    Io(String),
    /// The key provider failed or misses a key.
    #[error("key store: {0}")]
    KeyStore(String),
    /// A protected file does not open: it was changed, cut off or is not ours.
    #[error("{0}")]
    Corrupt(String),
    /// A protected file is older than the counter its key store keeps.
    #[error("{0}")]
    Rollback(String),
    /// A token, document or ceremony failed a check; the message names the check, never the
    /// token.
    #[error("refused: {0}")]
    Refused(String),
}

pub(crate) fn io(e: std::io::Error) -> IdentityError {
    IdentityError::Io(e.to_string())
}

/// `N` bytes from the operating system's random source.
pub(crate) fn random<const N: usize>() -> Result<zeroize::Zeroizing<[u8; N]>, IdentityError> {
    use ring::rand::SecureRandom;
    let mut out = zeroize::Zeroizing::new([0u8; N]);
    ring::rand::SystemRandom::new()
        .fill(out.as_mut())
        .map_err(|_| IdentityError::Io("the system's random source failed".into()))?;
    Ok(out)
}

/// Whether two secrets are equal, without a timing difference that tells anything about them:
/// their SHA-256 digests are compared, so at most a prefix of an unpredictable digest leaks.
pub(crate) fn eq_secret(a: &[u8], b: &[u8]) -> bool {
    let d = |x: &[u8]| ring::digest::digest(&ring::digest::SHA256, x);
    d(a).as_ref() == d(b).as_ref()
}
