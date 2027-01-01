//! The words of the Tickets tool window in the window's language (`SPEC-0369`): kinds, states,
//! priorities and fields, whose English names are data in the store, in tools and in test ids.

use ferris_idea_core::tickets::board::EstimateUnit;
use ferris_idea_core::tickets::{Kind, Priority, State};
use ferris_idea_i18n::t;

/// The name of a kind.
pub(crate) fn kind(k: Kind) -> String {
    match k {
        Kind::Task => t!("tickets-kind-task"),
        Kind::Bug => t!("tickets-kind-bug"),
        Kind::Finding => t!("tickets-kind-finding"),
        Kind::Question => t!("tickets-kind-question"),
        Kind::Epic => t!("tickets-kind-epic"),
        Kind::Milestone => t!("tickets-kind-milestone"),
        Kind::Incident => t!("tickets-kind-incident"),
        Kind::Improvement => t!("tickets-kind-improvement"),
    }
}

/// The name of a state, in English as written in files.
pub(crate) fn state(s: State) -> String {
    match s {
        State::Proposed => t!("tickets-state-proposed"),
        State::Ready => t!("tickets-state-ready"),
        State::Assigned => t!("tickets-state-assigned"),
        State::InProgress => t!("tickets-state-in-progress"),
        State::InReview => t!("tickets-state-in-review"),
        State::Done => t!("tickets-state-done"),
        State::Blocked => t!("tickets-state-blocked"),
        State::Failed => t!("tickets-state-failed"),
        State::Cancelled => t!("tickets-state-cancelled"),
    }
}

/// The name of a state as the boards write it.
pub(crate) fn spaced(s: State) -> String {
    state(s).replace('_', " ")
}

/// The name of a priority.
pub(crate) fn priority(p: Priority) -> String {
    match p {
        Priority::Low => t!("tickets-priority-low"),
        Priority::Normal => t!("tickets-priority-normal"),
        Priority::High => t!("tickets-priority-high"),
        Priority::Critical => t!("tickets-priority-critical"),
    }
}

/// An estimate with its unit.
pub(crate) fn estimate(n: u32, unit: EstimateUnit) -> String {
    match unit {
        EstimateUnit::Points => t!("tickets-points", n = n),
        EstimateUnit::Hours => t!("tickets-hours", n = n),
    }
}

/// The label of a field of the detail or the form by its English name.
pub(crate) fn field(name: &str) -> String {
    match name {
        "Title" => t!("tickets-field-title"),
        "Kind" => t!("tickets-field-kind"),
        "State" => t!("tickets-field-state"),
        "Priority" => t!("tickets-field-priority"),
        "Assignee" => t!("tickets-field-assignee"),
        "Labels" => t!("tickets-field-labels"),
        "Description" => t!("tickets-field-description"),
        "Created" => t!("tickets-field-created"),
        "Estimate" => t!("tickets-field-estimate"),
        "Iteration" => t!("tickets-field-iteration"),
        "Start" => t!("tickets-field-start"),
        "Due" => t!("tickets-field-due"),
        "Duration" => t!("tickets-field-duration"),
        "Urgent" => t!("tickets-field-urgent"),
        "Depends on" => t!("tickets-field-depends-on"),
        other => other.to_owned(),
    }
}

/// A field inside a sentence by its name in the store.
pub(crate) fn stored(name: &str) -> String {
    match name {
        "title" => t!("tickets-in-title"),
        "kind" => t!("tickets-in-kind"),
        "state" => t!("tickets-in-state"),
        "priority" => t!("tickets-in-priority"),
        "assignee" => t!("tickets-in-assignee"),
        "labels" => t!("tickets-in-labels"),
        "description" => t!("tickets-in-description"),
        "estimate" => t!("tickets-in-estimate"),
        "iteration" => t!("tickets-in-iteration"),
        "start" => t!("tickets-in-start"),
        "due" => t!("tickets-in-due"),
        "duration" => t!("tickets-in-duration"),
        "urgent" => t!("tickets-in-urgent"),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // SPEC-0369 behaviours 1 to 3: the English words are the names in the store, and every field
    // the model names has words of its own.
    #[test]
    fn english_words_are_the_stored_names() {
        for &k in Kind::ALL {
            assert_eq!(kind(k), k.name());
        }
        for &s in State::ALL {
            assert_eq!(state(s), s.name());
        }
        for &p in Priority::ALL {
            assert_eq!(priority(p), p.name());
        }
        for name in ["Title", "Kind", "State", "Created", "Depends on", "Urgent"] {
            assert_eq!(field(name), name);
        }
        for name in ["title", "kind", "state", "estimate", "due", "urgent"] {
            assert_eq!(stored(name), name);
        }
    }
}
