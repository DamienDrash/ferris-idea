//! The AI relay (`SPEC-0386` behaviours 13–16 and 68 to 68f): an agent in a workspace reaches its
//! provider only through the server, with a credential that is worthless elsewhere. The provider's
//! key stays in the server's memory. No text of a request or an answer is logged or repeated in an
//! error.
//!
//! - [`pass`]: the credentials, what they are bound to, when they end, and the limits.
//! - [`provider`]: the providers, what of them an agent may ask for, and the one way to them.
//! - [`body`]: bodies without their framing, and the guard for the key.
//! - [`units`]: what a request may cost and what it did.
//! - [`hub`]: the relay itself, with the keys in memory and the ledger.
//! - [`gate`]: the way out of the workspace, over the [`channel`] of its gateway.

pub mod body;
mod bounded;
pub mod channel;
mod forward;
pub mod gate;
pub mod hub;
pub mod pass;
pub mod provider;
pub mod units;

/// A key in memory, overwritten when it is dropped.
pub use zeroize::Zeroizing;

/// Why the relay does not do what was asked: a fixed code and a text that holds neither content,
/// credential nor key (behaviour 68d).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The HTTP status.
    pub status: u16,
    /// The text, which starts with its code.
    pub text: String,
}

impl Refusal {
    pub(crate) fn new(status: u16, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
        }
    }

    /// The one answer to an unknown, ended, expired or foreign credential, so nobody learns which
    /// exist elsewhere (behaviour 68b).
    pub(crate) fn token() -> Self {
        Self::new(401, "ai_token: this credential is not valid here")
    }

    /// The code at the start of the text, for records.
    pub fn code(&self) -> &str {
        self.text.split(':').next().unwrap_or_default()
    }

    /// The body of the answer, in the form of the providers' own errors.
    pub fn body(&self) -> String {
        let error = serde_json::json!({"type": self.code(), "message": self.text});
        serde_json::json!({"type": "error", "error": error}).to_string()
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
