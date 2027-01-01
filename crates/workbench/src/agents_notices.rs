//! System notifications for agents without a window (`SPEC-0393` behaviour 18): one when such an
//! agent begins to wait, fails or finishes, saying agent and project and nothing else. It answers
//! nothing: [`Notification`] has no button. Agents of a project with a window are told by its AI
//! Chat window (`SPEC-0363` behaviour 20).

use std::collections::HashMap;
use std::sync::Arc;

use ferris_idea_core::ai_notify::{Notification, Notifier, Settings};
use ferris_idea_core::overview::{ComputerId, Overview, State, Task, TaskKey};
use ferris_idea_i18n::t;
use gpui::Global;

/// Posts through this instead of the system's; set by tests.
pub struct NoticesThrough(pub Arc<dyn Notifier>);

impl Global for NoticesThrough {}

/// What a notice tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Waits,
    Failed,
    Finished,
}

impl What {
    fn of(state: State) -> Option<Self> {
        match state {
            State::Error => Some(Self::Failed),
            s if s.waits() => Some(Self::Waits),
            State::FinishedUnseen => Some(Self::Finished),
            _ => None,
        }
    }

    /// An agent without a window has nobody who sees that it finished: the switch for turns that
    /// end, off at first, is for sessions with one.
    fn wanted(self, settings: Settings) -> bool {
        settings.needs_me || (self == Self::Finished && settings.turn_end)
    }

    fn words(self) -> String {
        match self {
            Self::Waits => t!("agents-notice-waits"),
            Self::Failed => t!("agents-notice-failed"),
            Self::Finished => t!("agents-notice-finished"),
        }
    }
}

/// What was seen of a task at the last look.
struct Seen {
    what: Option<(What, u64)>,
    shown: bool,
}

/// What the person was told of the agents; one per program.
#[derive(Default)]
pub(crate) struct Notices(HashMap<TaskKey, Seen>);

impl Notices {
    /// One look at all tasks. Those with a window are remembered too: what already waited when the
    /// window closed was seen there, and what began in between is told.
    pub(crate) fn update(&mut self, now: &Overview, settings: Settings, notifier: &dyn Notifier) {
        let mut before = std::mem::take(&mut self.0);
        for p in now.projects.iter().map(|p| &p.project) {
            if p.key.computer != ComputerId::This {
                continue;
            }
            for t in &p.tasks {
                let was = before.remove(&t.key);
                let what = What::of(t.state).map(|w| (w, t.since));
                let known = was.as_ref().is_some_and(|w| w.what == what);
                let mut shown = was.is_some_and(|w| w.shown);
                if shown && (p.window || !known) {
                    notifier.withdraw(&id(&t.key));
                    shown = false;
                }
                if let Some((what, _)) = what
                    && !p.window
                    && !known
                    && what.wanted(settings)
                {
                    notifier.post(&notice(t, &p.name, what));
                    shown = true;
                }
                self.0.insert(t.key.clone(), Seen { what, shown });
            }
        }
        for (key, _) in before.into_iter().filter(|(_, was)| was.shown) {
            notifier.withdraw(&id(&key));
        }
    }
}

/// Agents of two projects may have the same number.
fn id(key: &TaskKey) -> String {
    format!("{}#{}", key.project.root.display(), key.session)
}

fn notice(t: &Task, project: &str, what: What) -> Notification {
    Notification {
        session: id(&t.key),
        title: format!("{} · {project}", t.agent_name),
        body: what.words(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overview_model::tests::{overview, project};
    use ferris_idea_core::ai_notify::Recording;

    /// SPEC-0393 behaviour 18: told once when it begins without a window, taken back when it is
    /// over or the window is there; what was seen in the window is not told again.
    #[test]
    fn an_agent_without_a_window_is_told_of_once() {
        let rec = Recording::default();
        let mut notices = Notices::default();
        let mut look = |state, since, window, settings| {
            let mut p = project("shop", state);
            p.window = window;
            p.tasks[0].since = since;
            p.tasks[0].title = Some("rm -rf secret".into());
            p.tasks[0].sentence = "wants to run rm -rf secret".into();
            notices.update(&overview(vec![p]), settings, &rec);
            let shown: Vec<_> = rec.shown().into_iter().map(|n| (n.title, n.body)).collect();
            (shown, rec.calls().len())
        };
        let on = Settings::default();
        let told = |what: &str| vec![("Fake · shop".to_owned(), what.to_owned())];
        // In a window its own notifications tell.
        assert_eq!(look(State::NeedsApproval, 1, true, on).1, 0);
        assert_eq!(look(State::NeedsApproval, 1, false, on).1, 0, "seen there");
        assert_eq!(look(State::Working, 2, false, on).1, 0);
        let waits = told("It waits for your answer.");
        assert_eq!(look(State::NeedsApproval, 3, false, on), (waits.clone(), 1));
        assert_eq!(look(State::NeedsApproval, 3, false, on), (waits.clone(), 1));
        // Another request replaces it.
        assert_eq!(look(State::NeedsInput, 4, false, on).0, waits);
        assert_eq!(look(State::Working, 5, false, on).0, vec![]);
        let finished = told("It has finished.");
        assert_eq!(look(State::FinishedUnseen, 6, false, on).0, finished);
        let failed = told("It has failed.");
        assert_eq!(look(State::Error, 7, false, on).0, failed);
        assert_eq!(look(State::Error, 7, true, on).0, vec![], "the window came");
        let off = Settings {
            needs_me: false,
            turn_end: false,
        };
        look(State::Working, 8, false, off);
        assert_eq!(look(State::NeedsApproval, 9, false, off).0, vec![]);
        look(State::Working, 10, false, on);
        assert_eq!(look(State::Error, 11, false, on).0, failed);
        notices.update(&overview(vec![]), on, &rec);
        assert_eq!(rec.shown(), vec![], "its task is gone");
    }
}
