//! System notifications of the AI Chat window (`SPEC-0363` behaviour 20): when a session starts
//! needing the person while the project window is not focused, one operating-system notification
//! per session, titled with the session's name and title and saying its status sentence. A new
//! need of the same session replaces it; it is withdrawn once answered. On by default ("Notify
//! when a session needs me"); a turn's end notifies only when the person turns it on.
//!
//! A notification carries **no actions**: [`Notification`] has no field for one, so no adapter
//! can offer Allow, answer or decide anything; a click only brings the project window forward and
//! shows the session as F2 does (the adapter reports the click with the session's id).
//!
//! [`Notifier`] is the port; [`Notify`] decides what to post and withdraw from the sessions of
//! [`crate::ai_sessions`]; [`Recording`] records for tests. Platform adapters (macOS
//! UserNotifications, Windows toasts, freedesktop notifications over D-Bus) live outside `core`
//! and install themselves as the process-wide notifier at start-up ([`install_system`]); the
//! window posts through [`system`] and shows its [`Availability`] beside the setting.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};

use crate::ai_sessions::{Kind, Say, Session, Status};

/// One notification: whose and what, nothing to press (behaviour 20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notification {
    /// The session's id; a notification with the same id replaces the shown one.
    pub session: String,
    /// "<name> · <title>", or the name alone (masked).
    pub title: String,
    /// The status sentence (masked).
    pub body: String,
}

/// The operating system's notifications, as Ferris IDEA uses them.
pub trait Notifier: Send + Sync {
    /// Shows `n`, replacing a shown notification of the same session.
    fn post(&self, n: &Notification);
    /// Withdraws the notification of `session`, if one is shown.
    fn withdraw(&self, session: &str);
    /// Whether notifications reach the person here; never asks the system for permission and
    /// never blocks.
    fn availability(&self) -> Availability {
        Availability::Available
    }
}

/// Whether system notifications reach the person, shown beside "Notify when a session needs me".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "reason", rename_all = "snake_case")]
pub enum Availability {
    /// The system shows them.
    Available,
    /// The system has not been asked yet: it asks the person once, when the first notification
    /// is due. The words say so.
    NotAskedYet(String),
    /// The system does not show them; the reason in words (turned off in the system's settings,
    /// no app bundle, no adapter for this platform).
    Unavailable(String),
}

impl Availability {
    /// The words shown beside the setting, if any.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Availability::Available => None,
            Availability::NotAskedYet(r) | Availability::Unavailable(r) => Some(r),
        }
    }
}

/// Settings › Tools › AI Assistant › Notifications (behaviours 20, 72).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// "Notify when a session needs me" (default on).
    pub needs_me: bool,
    /// "Notify when a turn ends" (default off).
    pub turn_end: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            needs_me: true,
            turn_end: false,
        }
    }
}

/// Why a notification is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Need,
    TurnEnd,
}

/// What has been told per session; one per project window.
#[derive(Debug, Default)]
pub struct Notify {
    /// The need each session is known with: its status and since when.
    needs: HashMap<String, (Status, u64)>,
    /// Turns seen per session.
    turns: HashMap<String, u64>,
    /// Notifications shown, by session.
    shown: HashMap<String, Why>,
}

impl Notify {
    /// Looks at `sessions` (the window does after each poll): posts a notification for a need
    /// that began while the project window is not `focused`, replaces one for a new need of the
    /// same session, and withdraws one that was answered or whose session went away.
    pub fn update(
        &mut self,
        sessions: &[Session],
        focused: bool,
        settings: &Settings,
        say: &Say,
        notifier: &dyn Notifier,
    ) {
        for s in sessions
            .iter()
            .filter(|s| s.kind != Kind::ClaudeCodeEarlier)
        {
            let turns = self.turns.insert(s.id.clone(), s.turns);
            if s.needs_you {
                let need = (s.status, s.since);
                if self.needs.get(&s.id) == Some(&need) {
                    continue;
                }
                self.needs.insert(s.id.clone(), need);
                if !focused && settings.needs_me {
                    notifier.post(&notification(s, say));
                    self.shown.insert(s.id.clone(), Why::Need);
                } else if self.shown.remove(&s.id).is_some() {
                    // The shown one tells of an earlier need.
                    notifier.withdraw(&s.id);
                }
                continue;
            }
            self.needs.remove(&s.id);
            let turn_ended = turns.is_some_and(|t| s.turns > t) && s.unseen;
            if turn_ended && !focused && settings.turn_end {
                notifier.post(&notification(s, say));
                self.shown.insert(s.id.clone(), Why::TurnEnd);
            } else if match self.shown.get(&s.id) {
                Some(Why::Need) => true,
                Some(Why::TurnEnd) => !s.unseen,
                None => false,
            } {
                self.shown.remove(&s.id);
                notifier.withdraw(&s.id);
            }
        }
        let gone: Vec<String> = self
            .shown
            .keys()
            .filter(|id| !sessions.iter().any(|s| s.id == **id))
            .cloned()
            .collect();
        for id in gone {
            self.shown.remove(&id);
            notifier.withdraw(&id);
        }
        self.needs
            .retain(|id, _| sessions.iter().any(|s| s.id == *id));
        self.turns
            .retain(|id, _| sessions.iter().any(|s| s.id == *id));
    }
}

/// The notification of session `s`: name and title, its sentence; agent words masked.
pub fn notification(s: &Session, say: &Say) -> Notification {
    let name = say.words(&s.name);
    Notification {
        session: s.id.clone(),
        title: match s.title.as_deref().map(|t| say.words(t)) {
            Some(t) if !t.is_empty() => format!("{name} · {t}"),
            _ => name,
        },
        body: s.sentence(say),
    }
}

/// What a [`Recording`] notifier was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recorded {
    /// A post.
    Post(Notification),
    /// A withdrawal of a session's notification.
    Withdraw(String),
}

/// A notifier that records, for tests and for a system without notifications.
#[derive(Debug, Default)]
pub struct Recording {
    calls: Mutex<Vec<Recorded>>,
}

impl Recording {
    /// Everything asked so far, oldest first.
    pub fn calls(&self) -> Vec<Recorded> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The notifications shown now: one per session at most.
    pub fn shown(&self) -> Vec<Notification> {
        let mut shown: Vec<Notification> = Vec::new();
        for c in self.calls() {
            match c {
                Recorded::Post(n) => {
                    shown.retain(|o| o.session != n.session);
                    shown.push(n);
                }
                Recorded::Withdraw(id) => shown.retain(|o| o.session != id),
            }
        }
        shown
    }
}

impl Notifier for Recording {
    fn post(&self, n: &Notification) {
        self.calls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Recorded::Post(n.clone()));
    }

    fn withdraw(&self, session: &str) {
        self.calls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Recorded::Withdraw(session.to_owned()));
    }
}

// ---------------------------------------------------------------------------------------------
// The process-wide notifier
// ---------------------------------------------------------------------------------------------

static SYSTEM: OnceLock<Arc<dyn Notifier>> = OnceLock::new();

/// Installs the platform adapter for the process (once, at start-up, by the binary that has one).
/// Returns `false` when one was installed already; the first stays.
pub fn install_system(notifier: Arc<dyn Notifier>) -> bool {
    SYSTEM.set(notifier).is_ok()
}

/// The process-wide notifier: the installed platform adapter, or one that shows nothing and says
/// why.
pub fn system() -> Arc<dyn Notifier> {
    SYSTEM
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(NotOffered(NOT_OFFERED.to_owned())))
}

const NOT_OFFERED: &str = "System notifications are not offered on this system yet.";

/// A notifier that shows nothing, with the reason in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotOffered(pub String);

impl Notifier for NotOffered {
    fn post(&self, _n: &Notification) {}

    fn withdraw(&self, _session: &str) {}

    fn availability(&self) -> Availability {
        Availability::Unavailable(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability_says_why_and_serialises_with_its_state() {
        assert_eq!(Availability::Available.reason(), None);
        assert_eq!(Recording::default().availability(), Availability::Available);
        let off = NotOffered("off".into());
        off.post(&Notification {
            session: "s".into(),
            title: "t".into(),
            body: "b".into(),
        });
        assert_eq!(off.availability().reason(), Some("off"));
        assert_eq!(
            serde_json::to_value(Availability::NotAskedYet("asks once".into())).unwrap(),
            serde_json::json!({"state": "not_asked_yet", "reason": "asks once"})
        );
        assert_eq!(
            serde_json::to_value(Availability::Available).unwrap(),
            serde_json::json!({"state": "available"})
        );
    }

    fn session(status: Status, since: u64) -> Session {
        Session {
            id: "codex-1".into(),
            kind: Kind::Agent,
            name: "Codex".into(),
            subject: "Codex".into(),
            title: Some("fix the parser sk-secret".into()),
            status,
            since,
            step: None,
            step_since: None,
            needs_you: status.needs_you(),
            unseen: false,
            problem: None,
            approval: " to run a command".into(),
            turns: 1,
            mode: None,
            model: None,
            model_source: "agent_list",
            queue_length: 0,
            queue_paused: false,
        }
    }

    fn mask(text: &str) -> String {
        text.replace("sk-secret", "***")
    }

    /// SPEC-0363 AK-10 (behaviour 20) with a recording notifier.
    #[test]
    fn one_named_notification_per_session_without_actions() {
        let say = Say {
            now: 1_000,
            offset: 0,
            mask: &mask,
        };
        let on = Settings::default();
        assert!(on.needs_me && !on.turn_end, "on by default, turn ends off");
        let rec = Recording::default();
        let mut notify = Notify::default();
        let working = session(Status::Working, 900);
        notify.update(std::slice::from_ref(&working), false, &on, &say, &rec);
        assert!(rec.calls().is_empty());
        // Starting to need the person while the window is not focused: one named notification.
        let approval = session(Status::NeedsApproval, 950);
        notify.update(std::slice::from_ref(&approval), false, &on, &say, &rec);
        notify.update(std::slice::from_ref(&approval), false, &on, &say, &rec);
        assert_eq!(
            rec.calls(),
            [Recorded::Post(Notification {
                session: "codex-1".into(),
                title: "Codex · fix the parser ***".into(),
                body: "Codex is waiting for your approval to run a command".into(),
            })]
        );
        // A second need of the same session replaces it: still one shown.
        let question = session(Status::NeedsInput, 960);
        notify.update(std::slice::from_ref(&question), false, &on, &say, &rec);
        let shown = rec.shown();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].body, "Codex asks you a question");
        // Answering withdraws it.
        let mut answered = session(Status::Working, 970);
        notify.update(std::slice::from_ref(&answered), false, &on, &say, &rec);
        assert!(rec.shown().is_empty());
        assert_eq!(
            rec.calls().last(),
            Some(&Recorded::Withdraw("codex-1".into()))
        );
        // A turn's end posts nothing by default.
        let calls = rec.calls().len();
        answered.status = Status::Ready;
        answered.turns = 2;
        answered.unseen = true;
        notify.update(std::slice::from_ref(&answered), false, &on, &say, &rec);
        assert_eq!(rec.calls().len(), calls);
        // With the window focused only the banner and the count tell.
        notify.update(
            &[session(Status::NeedsApproval, 980)],
            true,
            &on,
            &say,
            &rec,
        );
        assert_eq!(rec.calls().len(), calls);
        // With the setting off nothing is posted.
        let off = Settings {
            needs_me: false,
            turn_end: false,
        };
        let mut quiet = Notify::default();
        let silent = Recording::default();
        quiet.update(
            &[session(Status::SignInNeeded, 990)],
            false,
            &off,
            &say,
            &silent,
        );
        assert!(silent.calls().is_empty());
        // With "Notify when a turn ends" on, a turn end notifies and leaves once seen.
        let ends = Settings {
            needs_me: true,
            turn_end: true,
        };
        let mut turns = Notify::default();
        let told = Recording::default();
        let mut s = session(Status::Working, 900);
        turns.update(std::slice::from_ref(&s), false, &ends, &say, &told);
        s.status = Status::Ready;
        s.turns = 2;
        s.unseen = true;
        turns.update(std::slice::from_ref(&s), false, &ends, &say, &told);
        assert_eq!(told.shown().len(), 1);
        s.unseen = false;
        turns.update(std::slice::from_ref(&s), false, &ends, &say, &told);
        assert!(told.shown().is_empty());
        // A session that goes away takes its notification with it.
        turns.update(&[session(Status::Error, 995)], false, &ends, &say, &told);
        assert_eq!(told.shown().len(), 1);
        turns.update(&[], false, &ends, &say, &told);
        assert!(told.shown().is_empty());
    }
}
