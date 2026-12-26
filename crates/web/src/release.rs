//! The passkey check with which an admin of a project room allows commands in their own sign-in
//! (`SPEC-0323` v27 behaviour 104). It travels on the connection of that sign-in, so there is no
//! route for it; the identity crate's desk decides, and nothing is released without its record.

use ferris_idea_identity::sessions::SessionRef;
use ferris_idea_session::{ErrorCode, RpcError, SignInRelease};
use serde_json::Value;

use crate::passkey::{Passkeys, reason};
use crate::server::unix_now;
use crate::signed_in::SignedIn;

/// The audit action.
const ACTION: &str = "room.release";

/// The check for the sign-in `session` whose connection comes from `address`.
pub(crate) struct Release<F> {
    pub(crate) door: SignedIn,
    pub(crate) passkeys: Passkeys,
    pub(crate) session: SessionRef,
    pub(crate) address: String,
    /// Counts a failed check for the address (`SPEC-0385` behaviour 25).
    pub(crate) failed: F,
}

impl<F: Fn() + Send + Sync> Release<F> {
    /// The person learns that it failed, the audit log why.
    fn refused(&self, why: &impl std::fmt::Display) -> RpcError {
        self.door.refused(ACTION, &reason(why), &self.address);
        RpcError::new(ErrorCode::NotGranted, "the passkey was not accepted")
            .hint("try again with a passkey of your own that is registered here")
    }
}

impl<F: Fn() + Send + Sync> SignInRelease for Release<F> {
    fn challenge(&self, room: &str) -> Result<Value, RpcError> {
        // A session the people store no longer carries asks for nothing (`SPEC-0385` behaviour 22).
        (self.door.review)();
        let options = (self.passkeys.desk).release_options(&self.session, room, unix_now());
        options.map_err(|e| RpcError::new(ErrorCode::NotGranted, reason(&e)))
    }

    fn check(&self, room: &str, answer: &Value) -> Result<String, RpcError> {
        (self.door.review)();
        let desk = &self.passkeys.desk;
        let (who, label) = desk
            .release_json(&self.session, room, answer, unix_now())
            .map_err(|e| {
                (self.failed)();
                self.refused(&e)
            })?;
        let audit = &self.passkeys.audit;
        if !audit(&who.actor(), ACTION, &label, "ok", &self.address) {
            let what = "the audit log could not take the entry, so nothing was released";
            return Err(RpcError::new(ErrorCode::Unavailable, what));
        }
        Ok(label)
    }
}
