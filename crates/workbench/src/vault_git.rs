//! The vault's Git credential for the window's own Git actions (`SPEC-0353` v6 behaviour 12e):
//! before Fetch, Update Project, Reset, Push or Clone starts Git, the credential source set by
//! the application offers the one vault entry of the project that fits the remote; the window
//! asks the person (Deny is the default) and Git then runs with the source's helper options.
//! Without a source, an entry or a window, Git runs as before. The value never reaches the window.

use std::path::{Path, PathBuf};

use crate::git_ops_model::GitOp;

use ferris_idea_i18n::{protected, t};
use ferris_idea_vcs::{CredentialAnswer, CredentialLease, CredentialOffer, Repo};
use gpui::AsyncApp;

/// The remote a Git action contacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VaultTarget {
    /// Fetch of every remote: only when there is exactly one.
    FetchAll,
    /// The current branch's upstream (Update Project, Reset).
    Upstream,
    /// A push of the branch (default the current one).
    Push(Option<String>),
    /// A clone of this address.
    Url(String),
}

impl VaultTarget {
    fn url(&self, root: &Path) -> Option<String> {
        if let Self::Url(url) = self {
            return Some(url.clone());
        }
        let repo = Repo::discover(root).ok()?;
        match self {
            Self::FetchAll => repo.only_remote_url().ok().flatten(),
            Self::Upstream => repo.network_url(None, false).ok(),
            Self::Push(branch) => repo.network_url(branch.as_deref(), true).ok(),
            Self::Url(_) => None,
        }
    }
}

/// The question's buttons, in the order of [`answer_of`]: Deny first, the default and safe one.
/// The buttons as they are named in English, for the tests.
#[cfg(test)]
pub(crate) const ANSWERS: [&str; 3] = ["Deny", "Allow Once", "Allow for This Session"]; // not-shown: what the tests expect

/// The question's buttons: Deny is the named safe answer, so it holds the keyboard focus and Space
/// never lets the vault's token go (`SPEC-0281` v3 behaviour 8).
pub(crate) fn question_buttons() -> Vec<gpui::PromptButton> {
    let deny = protected!("git-vault-deny").to_string();
    let grants = [
        protected!("git-vault-once").to_string(),
        protected!("git-vault-session").to_string(),
    ];
    std::iter::once(gpui::PromptButton::safe(deny))
        .chain(grants.map(gpui::PromptButton::new))
        .collect()
}

/// The answer of button `index`; closing the question without one denies.
pub(crate) fn answer_of(index: Option<usize>) -> CredentialAnswer {
    match index {
        Some(1) => CredentialAnswer::Once,
        Some(2) => CredentialAnswer::Session,
        _ => CredentialAnswer::Deny,
    }
}

/// The question and its detail for `offer` before the Git action `action`; never a value.
pub(crate) fn question(offer: &CredentialOffer, action: &GitOp) -> (String, String) {
    let op = action.kind;
    (
        protected!("git-vault-question", name = &offer.name, op = op).into(),
        protected!(
            "git-vault-detail",
            destination = &offer.destination,
            op = op
        )
        .into(),
    )
}

/// The note for an entry that fits but cannot be used here, instead of the question.
fn refusal(offer: &CredentialOffer) -> Option<String> {
    let why = offer.refused.as_ref()?;
    Some(t!("git-vault-unused", why = why.to_string()))
}

/// The credential of the Git action `action` of the project `root` towards `target`, after the
/// person allowed it, with a note for the status bar when the vault could not give one.
pub(crate) async fn lease(
    root: PathBuf,
    target: VaultTarget,
    action: GitOp,
    cx: &mut AsyncApp,
) -> (Option<CredentialLease>, Option<String>) {
    let Some(source) = ferris_idea_vcs::credential_source() else {
        return (None, None);
    };
    let (found_root, found_source) = (root.clone(), source.clone());
    let offer = cx
        .background_executor()
        .spawn(async move {
            target
                .url(&found_root)
                .and_then(|url| found_source.offer(&found_root, &url))
        })
        .await;
    let Some(offer) = offer else {
        return (None, None);
    };
    if let Some(note) = refusal(&offer) {
        return (None, Some(note));
    }
    let answer = if offer.ask {
        let (message, detail) = question(&offer, &action);
        let detail = crate::language::asked(detail);
        let shown = cx.update(|cx| {
            let target =
                crate::project_windows::project_window(&root, cx).or_else(|| cx.active_window())?;
            let buttons = question_buttons();
            target
                .update(cx, |_, window, cx| {
                    window.activate_window();
                    window.prompt(
                        gpui::PromptLevel::Warning,
                        &message,
                        Some(&detail),
                        &buttons,
                        cx,
                    )
                })
                .ok()
        });
        match shown {
            Some(prompt) => answer_of(prompt.await.ok()),
            // Nobody can be asked: Git runs without the vault, and nothing is recorded as denied.
            None => return (None, None),
        }
    } else {
        CredentialAnswer::Once
    };
    cx.background_executor()
        .spawn(async move {
            match source.take(&root, &offer, answer, action.english()) {
                Ok(lease) => (lease, None),
                Err(e) => (None, Some(t!("git-vault-unused", why = e.to_string()))),
            }
        })
        .await
}

/// `report` with the vault's part: what became of the credential, or why none was used.
pub(crate) fn with_note(
    report: String,
    lease: Option<&CredentialLease>,
    note: Option<String>,
) -> String {
    match (lease, note) {
        (Some(lease), _) => {
            let outcome = lease.outcome().to_string();
            t!("git-vault-outcome", report = report, outcome = outcome)
        }
        (None, Some(note)) => format!("{report} · {note}"),
        (None, None) => report,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0281` v3 behaviour 8, AK-7: the focused answer, the one Space gives, denies; the two
    /// answers that let the token go are neither focused nor named safe.
    #[test]
    fn the_vault_question_focuses_deny() {
        let buttons = question_buttons();
        assert_eq!(buttons.len(), ANSWERS.len());
        let focused = gpui::prompt_focused_answer(&buttons);
        assert_eq!(answer_of(focused), CredentialAnswer::Deny);
        assert_eq!(focused, Some(0));
        assert!(
            buttons[1..]
                .iter()
                .all(|b| !b.is_safe() && !matches!(b, gpui::PromptButton::Cancel(_)))
        );
    }

    /// SPEC-0353 v6 behaviour 12e: the question names the entry, the action and the remote,
    /// never a value; Deny is first and closing the question denies.
    #[test]
    fn the_question_names_the_entry_and_denies_by_default() {
        let offer = CredentialOffer {
            handle: "vlt_aaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            name: "git-token".into(),
            url: "https://git.example.test/a.git".into(),
            destination: "git.example.test:443".into(),
            ask: true,
            refused: None,
        };
        assert_eq!(refusal(&offer), None);
        let (message, detail) = question(&offer, &GitOp::new("push"));
        assert_eq!(
            message,
            "Use the vault entry \u{201c}git-token\u{201d} for Push?"
        );
        assert!(detail.contains("git.example.test:443"));
        assert!(detail.contains("Deny runs Push without it"));
        assert!(!detail.contains("vlt_") && !message.contains("vlt_"));
        assert_eq!(ANSWERS[0], "Deny");
        assert_eq!(answer_of(None), CredentialAnswer::Deny);
        assert_eq!(answer_of(Some(0)), CredentialAnswer::Deny);
        assert_eq!(answer_of(Some(1)), CredentialAnswer::Once);
        assert_eq!(answer_of(Some(2)), CredentialAnswer::Session);
        assert_eq!(with_note("Pushed".into(), None, None), "Pushed");
        assert_eq!(
            with_note("Pushed".into(), None, Some("vault not used: x".into())),
            "Pushed · vault not used: x"
        );
        // SPEC-0353 v13 behaviour 12h: no question for a use that cannot happen, its reason instead.
        let cannot = CredentialOffer {
            ask: false,
            refused: Some("install a newer client".into()),
            ..offer
        };
        assert_eq!(
            refusal(&cannot).as_deref(),
            Some("vault not used: install a newer client")
        );
    }
}
