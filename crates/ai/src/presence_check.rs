//! The operating system's presence check for keyboard approval (`SPEC-0363` behaviour 30, setting
//! "Approve with the keyboard" › System check): Space on an armed Allow once or sign-in method opens
//! the system's own dialog naming the action (macOS: Touch ID or the account password; Windows:
//! Windows Hello; Linux: polkit), and only a confirmed check presses the button. The dialog is
//! outside the semantic tree, so neither the UI driver nor an agent can answer it.
//!
//! This module is the port: [`PresenceCheck`] with its outcome, the action text the system shows
//! ([`PresenceAction`], masked and limited), [`ask`] (the one way the window asks), a scripted
//! implementation for window tests ([`ScriptedPresenceCheck`]) and the process-wide check
//! ([`system`]), which a platform adapter installs at start-up ([`install_system`]). Without one,
//! the system check reports itself unavailable with the reason, and the setting's third choice is
//! shown disabled with it.
//!
//! Security (rule 12): only [`PresenceOutcome::Confirmed`] allows; an unavailable, failing or
//! unknown check never does. A confirmation is never cached or reused: every approval asks again.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::context::mask_secrets;

/// Most characters of the action text the system dialog shows; longer text ends in "…".
pub const ACTION_MAX_CHARS: usize = 150;

/// Whether the system check can be offered on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresenceAvailability {
    /// The platform has a check and it can be asked now.
    Available,
    /// It cannot; the reason in words, shown beside the disabled setting.
    Unavailable(String),
}

impl PresenceAvailability {
    /// Whether the check can be offered.
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }
}

/// How one system check ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresenceOutcome {
    /// The person confirmed (Touch ID, the account password, Windows Hello, polkit).
    Confirmed,
    /// The check was answered but not passed (a wrong finger or password).
    Refused,
    /// The person, the system or Ferris IDEA closed the dialog without an answer.
    Cancelled,
    /// The check could not run; the reason in words.
    Failed(String),
}

impl PresenceOutcome {
    /// Whether this outcome presses the button: only [`PresenceOutcome::Confirmed`] does.
    pub fn allows(&self) -> bool {
        matches!(self, Self::Confirmed)
    }
}

/// The action the system dialog names, e.g. "Allow codex-1 to edit src/parser.rs once": secrets
/// masked, control, format and line-break characters replaced (they could make the dialog say
/// something other than the action, e.g. by reordering text), runs of white space joined, and at
/// most [`ACTION_MAX_CHARS`] characters.
#[derive(Clone, PartialEq, Eq)]
pub struct PresenceAction(String);

impl PresenceAction {
    /// The action for `text`, or `None` when nothing is left to name (a dialog without an action
    /// is never shown).
    pub fn new(text: &str) -> Option<Self> {
        // Masking first: it reads line structure (private key blocks), and a secret cut by the
        // length limit would no longer be recognised.
        let (masked, _) = mask_secrets(text);
        let mut clean = String::with_capacity(masked.len());
        let mut space = false;
        for c in masked.chars() {
            if c.is_whitespace() || is_hidden(c) {
                space = !clean.is_empty();
                continue;
            }
            if space {
                clean.push(' ');
                space = false;
            }
            clean.push(c);
        }
        if clean.is_empty() {
            return None;
        }
        if clean.chars().count() > ACTION_MAX_CHARS {
            let mut cut: String = clean.chars().take(ACTION_MAX_CHARS - 1).collect();
            cut.truncate(cut.trim_end().len());
            cut.push('…');
            clean = cut;
        }
        Some(Self(clean))
    }

    /// The text the system dialog shows.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PresenceAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PresenceAction").field(&self.0).finish()
    }
}

/// Characters that draw nothing or change how the text around them is drawn: control
/// characters, zero-width characters, bidirectional controls, the byte-order mark.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}')
}

/// The operating system's presence check. An implementation keeps no confirmation: each
/// [`PresenceCheck::confirm`] opens a new dialog (on macOS a fresh `LAContext` without a reuse
/// duration).
pub trait PresenceCheck: Send + Sync {
    /// Whether the check can be offered now. Cheap and without a dialog; may be called on the UI
    /// thread.
    fn availability(&self) -> PresenceAvailability;

    /// Opens the system dialog naming `action` and waits for its answer. Blocks: call it off the
    /// UI thread (the window runs it on its background executor). An implementation returns
    /// [`PresenceOutcome::Confirmed`] only for a passed check.
    fn confirm(&self, action: &PresenceAction) -> PresenceOutcome;
}

/// Asks `check` to confirm `action`: the one way the window asks. Never asks an unavailable
/// check (the outcome is then [`PresenceOutcome::Failed`] with its reason), and asks again on
/// every call.
pub fn ask(check: &dyn PresenceCheck, action: &PresenceAction) -> PresenceOutcome {
    match check.availability() {
        PresenceAvailability::Available => check.confirm(action),
        PresenceAvailability::Unavailable(reason) => PresenceOutcome::Failed(reason),
    }
}

// ---------------------------------------------------------------------------------------------
// The process-wide check
// ---------------------------------------------------------------------------------------------

static SYSTEM: OnceLock<Arc<dyn PresenceCheck>> = OnceLock::new();

/// Installs the platform adapter for the process (once, at start-up, by the binary that has one).
/// Returns `false` when one was installed already; the first stays.
pub fn install_system(check: Arc<dyn PresenceCheck>) -> bool {
    SYSTEM.set(check).is_ok()
}

/// The process-wide check: the installed platform adapter, or one that reports why the system
/// check is not offered here.
pub fn system() -> Arc<dyn PresenceCheck> {
    SYSTEM
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(NotOffered::for_this_platform()))
}

/// A check that is never available, with the reason in words. Used where the platform has no
/// adapter (yet) or none was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotOffered {
    reason: String,
}

impl NotOffered {
    /// Not offered for `reason`.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }

    /// The reason on the platform this was built for.
    pub fn for_this_platform() -> Self {
        Self::new(platform_reason())
    }
}

impl PresenceCheck for NotOffered {
    fn availability(&self) -> PresenceAvailability {
        PresenceAvailability::Unavailable(self.reason.clone())
    }

    fn confirm(&self, _action: &PresenceAction) -> PresenceOutcome {
        PresenceOutcome::Failed(self.reason.clone())
    }
}

/// Why the system check is not offered on this platform without an installed adapter.
fn platform_reason() -> &'static str {
    if cfg!(target_os = "macos") {
        "The Touch ID and password check is not available in this version of Ferris IDEA yet."
    } else if cfg!(target_os = "windows") {
        "Windows Hello is not available in this version of Ferris IDEA yet."
    } else if cfg!(target_os = "linux") {
        "The polkit check is not available in this version of Ferris IDEA yet."
    } else {
        "This system has no presence check Ferris IDEA can use."
    }
}

// ---------------------------------------------------------------------------------------------
// Scripted check for window tests
// ---------------------------------------------------------------------------------------------

/// A check with scripted answers, for window and unit tests: each [`PresenceCheck::confirm`]
/// takes the next answer in order and records the action it was asked for. With no answer left
/// it fails (never confirms), so a test that asks once more than it scripted sees no approval.
#[derive(Debug)]
pub struct ScriptedPresenceCheck {
    availability: PresenceAvailability,
    state: Mutex<Scripted>,
}

#[derive(Debug, Default)]
struct Scripted {
    answers: VecDeque<PresenceOutcome>,
    asked: Vec<String>,
}

impl ScriptedPresenceCheck {
    /// An available check answering `answers` in order.
    pub fn new(answers: impl IntoIterator<Item = PresenceOutcome>) -> Self {
        Self::with_availability(PresenceAvailability::Available, answers)
    }

    /// A check reporting `availability` and answering `answers` in order.
    pub fn with_availability(
        availability: PresenceAvailability,
        answers: impl IntoIterator<Item = PresenceOutcome>,
    ) -> Self {
        Self {
            availability,
            state: Mutex::new(Scripted {
                answers: answers.into_iter().collect(),
                asked: Vec::new(),
            }),
        }
    }

    /// Adds an answer at the end.
    pub fn push(&self, answer: PresenceOutcome) {
        self.lock().answers.push_back(answer);
    }

    /// The action texts the check was asked for, in order.
    pub fn asked(&self) -> Vec<String> {
        self.lock().asked.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Scripted> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl PresenceCheck for ScriptedPresenceCheck {
    fn availability(&self) -> PresenceAvailability {
        self.availability.clone()
    }

    fn confirm(&self, action: &PresenceAction) -> PresenceOutcome {
        let mut state = self.lock();
        state.asked.push(action.text().to_owned());
        state
            .answers
            .pop_front()
            .unwrap_or_else(|| PresenceOutcome::Failed("no scripted answer left".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::MASK;

    fn action(text: &str) -> PresenceAction {
        PresenceAction::new(text).expect("an action")
    }

    #[test]
    fn only_a_confirmed_check_allows() {
        assert!(PresenceOutcome::Confirmed.allows());
        for other in [
            PresenceOutcome::Refused,
            PresenceOutcome::Cancelled,
            PresenceOutcome::Failed("no".into()),
        ] {
            assert!(!other.allows(), "{other:?}");
        }
    }

    #[test]
    fn every_approval_asks_again() {
        let check = ScriptedPresenceCheck::new([PresenceOutcome::Confirmed]);
        let a = action("Allow codex-1 to edit src/parser.rs once");
        assert_eq!(ask(&check, &a), PresenceOutcome::Confirmed);
        // The same action right after: a new dialog, no reuse of the first confirmation.
        let second = ask(&check, &a);
        assert!(!second.allows(), "{second:?}");
        assert_eq!(
            check.asked(),
            vec![a.text().to_owned(), a.text().to_owned()]
        );
        check.push(PresenceOutcome::Refused);
        check.push(PresenceOutcome::Cancelled);
        assert_eq!(ask(&check, &a), PresenceOutcome::Refused);
        assert_eq!(ask(&check, &a), PresenceOutcome::Cancelled);
        assert_eq!(check.asked().len(), 4);
    }

    #[test]
    fn an_unavailable_check_is_never_asked_and_never_confirms() {
        let check = ScriptedPresenceCheck::with_availability(
            PresenceAvailability::Unavailable("no login password is set".into()),
            [PresenceOutcome::Confirmed],
        );
        let outcome = ask(&check, &action("Allow codex-1 to run cargo test once"));
        assert_eq!(
            outcome,
            PresenceOutcome::Failed("no login password is set".into())
        );
        assert!(!outcome.allows());
        assert!(check.asked().is_empty());

        let none = NotOffered::for_this_platform();
        assert!(!none.availability().is_available());
        assert!(!none.confirm(&action("Allow it once")).allows());
        assert!(!ask(&none, &action("Allow it once")).allows());
    }

    #[test]
    fn without_an_installed_adapter_the_system_check_is_not_offered() {
        // Unit tests install none; the reason is a sentence naming the platform's check.
        let PresenceAvailability::Unavailable(reason) = system().availability() else {
            panic!("available without an adapter");
        };
        assert!(reason.ends_with('.'), "{reason}");
        assert!(!ask(system().as_ref(), &action("Allow it once")).allows());
    }

    #[test]
    fn the_action_text_is_masked() {
        let a = action("Allow codex-1 to run curl -H 'x: sk-ant-api03-FAKEFAKEFAKEFAKEFAKE' once");
        assert_eq!(
            a.text(),
            format!("Allow codex-1 to run curl -H 'x: {MASK}' once")
        );
        assert!(!format!("{a:?}").contains("FAKEFAKE"));
        // A private key block is masked before its lines are joined.
        let a = action(
            "Allow codex-1 to write\n-----BEGIN OPENSSH PRIVATE KEY-----\nRkFLRUZBS0U=\n-----END OPENSSH PRIVATE KEY-----",
        );
        assert!(!a.text().contains("RkFLRUZBS0U"), "{}", a.text());
        assert!(a.text().contains(MASK), "{}", a.text());
    }

    #[test]
    fn hidden_characters_and_line_breaks_cannot_reshape_the_dialog() {
        let a = action("Allow codex-1\nto edit\t\u{202E}sr.pmt\u{202C} \u{200B}once\r\n\u{0007}");
        assert_eq!(a.text(), "Allow codex-1 to edit sr.pmt once");
        assert_eq!(PresenceAction::new(" \n\u{200B}\u{202E} "), None);
        assert_eq!(PresenceAction::new(""), None);
    }

    #[test]
    fn the_action_text_is_limited() {
        let long = format!("Allow codex-1 to run {} once", "x".repeat(400));
        let a = action(&long);
        assert_eq!(a.text().chars().count(), ACTION_MAX_CHARS);
        assert!(a.text().starts_with("Allow codex-1 to run xxx"));
        assert!(a.text().ends_with('…'));
        let exact = "y".repeat(ACTION_MAX_CHARS);
        assert_eq!(action(&exact).text(), exact);
        // Multi-byte characters count as characters and are never cut in half.
        let wide = "ä".repeat(ACTION_MAX_CHARS + 5);
        assert_eq!(action(&wide).text().chars().count(), ACTION_MAX_CHARS);
    }
}
