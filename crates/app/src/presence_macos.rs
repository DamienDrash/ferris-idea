//! The macOS adapter of the system presence check (`SPEC-0363` behaviour 30, "Approve with the
//! keyboard" › System check): LocalAuthentication's `LAContext` with the policy
//! `DeviceOwnerAuthentication` (Touch ID, an Apple Watch or the account password), the action as
//! the dialog's reason. Installed as the process-wide check at start-up ([`install`]); the port
//! and its rules are in `ferris_idea_ai::presence_check`.
//!
//! `unsafe` here was allowed by the Project Owner for this one file (ADR-0036 D3, decision of
//! 2026-12-01: "A"); every block states why it holds. Security (rule 12): only a reply with
//! success confirms; a missing or unknown reply, an error and a timeout never do. Each check uses
//! a fresh context, so no earlier confirmation is reused.

#![deny(clippy::undocumented_unsafe_blocks, unsafe_op_in_unsafe_fn)]

use std::sync::{Arc, mpsc};
use std::time::Duration;

use block2::RcBlock;
use ferris_idea_ai::presence_check::{
    PresenceAction, PresenceAvailability, PresenceCheck, PresenceOutcome, install_system,
};
use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;
use objc2::runtime::Bool;
use objc2_foundation::NSError;
use objc2_foundation::NSString;
use objc2_local_authentication::{LAContext, LAError, LAPolicy};

/// How long the system dialog may stay open; then Ferris IDEA closes it and nothing is approved.
const ANSWER_WITHIN: Duration = Duration::from_secs(300);

/// Installs the macOS check as the process-wide presence check (once, at start-up).
pub fn install() {
    install_system(Arc::new(MacPresenceCheck));
}

/// Touch ID or the account password through LocalAuthentication.
struct MacPresenceCheck;

impl PresenceCheck for MacPresenceCheck {
    fn availability(&self) -> PresenceAvailability {
        autoreleasepool(|_| {
            // SAFETY: `new` returns an owned, initialised context and has no preconditions.
            let context = unsafe { LAContext::new() };
            // SAFETY: `DeviceOwnerAuthentication` is a valid policy; the method shows no dialog
            // and writes at most one autoreleased error, which the binding retains.
            match unsafe { context.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication) } {
                Ok(()) => PresenceAvailability::Available,
                Err(error) => PresenceAvailability::Unavailable(reason(
                    error.code(),
                    &error.localizedDescription().to_string(),
                )),
            }
        })
    }

    fn confirm(&self, action: &PresenceAction) -> PresenceOutcome {
        // Waiting below would freeze the window; the port asks for a background thread.
        if MainThreadMarker::new().is_some() {
            return PresenceOutcome::Failed(
                "The system check was asked on the window's thread.".to_owned(),
            );
        }
        let (tx, rx) = mpsc::channel::<PresenceOutcome>();
        // A fresh context per check, its reuse duration left at 0: nothing of an earlier
        // confirmation counts.
        // SAFETY: as in `availability`.
        let context = unsafe { LAContext::new() };
        let reply = RcBlock::new(move |success: Bool, error: *mut NSError| {
            let outcome = if success.as_bool() {
                PresenceOutcome::Confirmed
            } else if error.is_null() {
                PresenceOutcome::Failed("The system check gave no reason.".to_owned())
            } else {
                // SAFETY: on failure LocalAuthentication passes a valid NSError that lives at
                // least for the duration of the reply; it is only read here.
                let error = unsafe { &*error };
                outcome_for(error.code(), &error.localizedDescription().to_string())
            };
            // The receiver is gone after a timeout; the late answer is dropped then.
            let _ = tx.send(outcome);
        });
        autoreleasepool(|_| {
            let reason = NSString::from_str(action.text());
            // SAFETY: the policy is valid and `reason` a non-empty string (`PresenceAction` is
            // never empty). The reply block captures only a `Sender`, which is `Send`, as the
            // method requires of a block it calls on a private queue; the callee copies it.
            unsafe {
                context.evaluatePolicy_localizedReason_reply(
                    LAPolicy::DeviceOwnerAuthentication,
                    &reason,
                    &reply,
                );
            }
        });
        match rx.recv_timeout(ANSWER_WITHIN) {
            Ok(outcome) => outcome,
            Err(_) => {
                // SAFETY: the context is alive (owned here); invalidating closes its dialog and
                // has no effect on an already finished evaluation.
                unsafe { context.invalidate() };
                PresenceOutcome::Cancelled
            }
        }
    }
}

/// The outcome for a failed evaluation's `LAError` code. Only success confirms: every code maps
/// to a non-confirming outcome.
fn outcome_for(code: isize, description: &str) -> PresenceOutcome {
    match LAError(code) {
        LAError::AuthenticationFailed => PresenceOutcome::Refused,
        LAError::UserCancel
        | LAError::SystemCancel
        | LAError::AppCancel
        | LAError::UserFallback => PresenceOutcome::Cancelled,
        _ => PresenceOutcome::Failed(reason(code, description)),
    }
}

/// The reason in words for an `LAError` code.
fn reason(code: isize, description: &str) -> String {
    match LAError(code) {
        LAError::PasscodeNotSet => "This Mac account has no login password.".to_owned(),
        LAError::NotInteractive => "The system check cannot show its dialog now.".to_owned(),
        _ if description.trim().is_empty() => {
            format!("The system check failed (LocalAuthentication {code}).")
        }
        _ => format!("{} (LocalAuthentication {code})", description.trim()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_error_code_confirms() {
        for code in -1100..=0 {
            assert!(!outcome_for(code, "x").allows(), "{code}");
        }
        assert_eq!(
            outcome_for(LAError::AuthenticationFailed.0, ""),
            PresenceOutcome::Refused
        );
        assert_eq!(
            outcome_for(LAError::UserCancel.0, ""),
            PresenceOutcome::Cancelled
        );
        assert_eq!(
            outcome_for(LAError::PasscodeNotSet.0, ""),
            PresenceOutcome::Failed("This Mac account has no login password.".to_owned())
        );
        assert_eq!(
            outcome_for(-4242, " "),
            PresenceOutcome::Failed("The system check failed (LocalAuthentication -4242).".into())
        );
    }

    #[test]
    fn availability_answers_without_a_dialog() {
        // `canEvaluatePolicy` shows nothing; on a Mac without a login password or in a session
        // without a user it reports the reason.
        if let PresenceAvailability::Unavailable(reason) = MacPresenceCheck.availability() {
            assert!(!reason.trim().is_empty());
        }
    }

    /// Hand check of the real dialog (never in automated runs): `cargo test -p ferris-idea
    /// presence_macos -- --ignored --nocapture`, then answer the dialog: a finger or the password
    /// prints `Confirmed`, Cancel `Cancelled`, a wrong finger three times `Refused`.
    #[test]
    #[ignore = "opens the Touch ID or password dialog"]
    fn hand_check_opens_the_system_dialog() {
        let action =
            PresenceAction::new("allow the hand check to print one line once").expect("an action");
        let outcome = std::thread::spawn(move || MacPresenceCheck.confirm(&action))
            .join()
            .expect("the check thread");
        println!("{outcome:?}");
    }
}
