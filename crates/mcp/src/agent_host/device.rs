//! A paired device answers a hosted agent's permission request (`SPEC-0324` v11 behaviour 9c): only
//! the request it was shown, only once, never as a standing approval. The host has checked the
//! device's grants.

use ferris_idea_core::Grant;
use ferris_idea_core::agent_host::{Choice, DIFFS_PER_REQUEST, PendingPermission};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::IdeServer;

/// The mark of a request as it is shown: SHA-256 over the agent's id and everything it holds,
/// unmasked, with the time it was asked, so the same number after a new start has another mark.
pub(super) fn seen_mark(id: &str, p: &PendingPermission) -> String {
    let all = json!([id, p]).to_string();
    Sha256::digest(all.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Whether the host holds the whole request: no edit cut, none possibly left out, and the command
/// of a request to run one.
pub(super) fn complete(p: &PendingPermission) -> bool {
    p.diffs.len() < DIFFS_PER_REQUEST
        && p.diffs.iter().all(|d| !d.cut)
        && (p.kind != "execute" || p.command.is_some())
}

/// The answer for `p`: never `allow_always`.
fn choice(p: &PendingPermission, approve: bool) -> Result<Choice, String> {
    let kind = if approve { "allow_once" } else { "reject_once" };
    match p.options.iter().find(|o| o.kind == kind) {
        Some(o) => Ok(Choice::Option(o.option_id.clone())),
        None if approve => Err(
            "the agent offers no approval for this one time; answer it in the Ferris IDEA window"
                .into(),
        ),
        None => Ok(Choice::Cancel),
    }
}

impl IdeServer {
    /// Answers the waiting request `request` of agent `id` for the device `peer` when it still is
    /// the one with the mark `seen`.
    pub async fn answer_for_device(
        &self,
        peer: &str,
        id: &str,
        request: u64,
        seen: &str,
        approve: bool,
    ) -> Result<Value, String> {
        let words = |e: rmcp::ErrorData| e.message.into_owned();
        self.require(Grant::Agents).await.map_err(words)?;
        self.refuse_plan_session(id).map_err(words)?;
        let who = ferris_idea_core::agent_control::client_identity(peer);
        if self.agent_conductors.origin(id).is_some() {
            self.agent_conductors.check_conductor(&who, id)?;
        }
        let snapshot = self.agent_host.snapshot(id)?;
        let p = snapshot
            .pending_approvals
            .iter()
            .find(|p| p.request == request)
            .ok_or("this request no longer waits; nothing was answered")?;
        if seen_mark(id, p) != seen {
            return Err(
                "the request that waits now is not the one that was shown; nothing was answered, look at it again"
                    .into(),
            );
        }
        if approve && !complete(p) {
            return Err(
                "this request is not known in full, so it cannot be approved from a device; answer it in the Ferris IDEA window or refuse it"
                    .into(),
            );
        }
        // A request keeps its number and never changes, so the one checked is the one answered.
        let said =
            self.agent_host
                .respond_as(id, request, choice(p, approve)?, None, Some(&who))?;
        Ok(json!({ "answered": said }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::agent_host::ProposedDiff;

    fn diff(cut: bool) -> ProposedDiff {
        ProposedDiff {
            path: "a.rs".into(),
            old_text: None,
            new_text: "x".into(),
            cut,
        }
    }

    // A private field keeps the struct from being written out here.
    #[allow(clippy::field_reassign_with_default)]
    #[test]
    fn a_request_is_complete_only_when_all_of_it_is_there() {
        let mut base = PendingPermission::default();
        base.kind = "execute".into();
        base.command = Some("ls".into());
        assert!(complete(&base));
        let with = |f: fn(&mut PendingPermission)| {
            let mut p = base.clone();
            f(&mut p);
            p
        };
        assert!(!complete(&with(|p| p.command = None)));
        assert!(!complete(&with(|p| p.diffs = vec![diff(true)])));
        assert!(!complete(&with(
            |p| p.diffs = vec![diff(false); DIFFS_PER_REQUEST]
        )));
        // Any change, also of the time, is another mark.
        let mark = seen_mark("a", &base);
        assert_eq!(mark, seen_mark("a", &base));
        assert_ne!(mark, seen_mark("b", &base));
        assert_ne!(mark, seen_mark("a", &with(|p| p.asked_at = 1)));
        assert_ne!(
            mark,
            seen_mark("a", &with(|p| p.command = Some("rm".into())))
        );
        assert!(choice(&base, true).is_err());
        assert_eq!(choice(&base, false).unwrap(), Choice::Cancel);
    }
}
