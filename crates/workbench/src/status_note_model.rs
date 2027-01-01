//! What the workbench answers in its status bar, toolkit-free (`SPEC-0070` v16 behaviours 4d and
//! 4e): an answer carries its kind as data; only a plain sentence is still judged by its words.

pub use ferris_idea_core::notifications::{Kind, NoteButton as AnswerButton};

/// What the workbench answers in its status bar (`SPEC-0070` v15 behaviour 4e). A plain sentence
/// becomes one through `From`, its kind guessed from its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusAnswer {
    /// Failure, or outcome and hint.
    pub kind: Kind,
    /// The sentence, in the language of the interface.
    pub text: String,
    /// What the user can do about it, if anything.
    pub button: Option<AnswerButton>,
}

impl StatusAnswer {
    /// Something did not happen; `text` says what and why.
    pub fn failure(text: impl Into<String>) -> Self {
        Self::new(Kind::Error, text)
    }

    /// Something happened, or a hint.
    pub fn outcome(text: impl Into<String>) -> Self {
        Self::new(Kind::Info, text)
    }

    fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            button: None,
        }
    }

    /// The answer with a button `label` that runs `action`.
    pub fn with_button(mut self, label: impl Into<String>, action: impl Into<String>) -> Self {
        self.button = Some(AnswerButton {
            label: label.into(),
            action: action.into(),
        });
        self
    }
}

impl From<String> for StatusAnswer {
    fn from(text: String) -> Self {
        let kind = if is_failure(&text) {
            Kind::Error
        } else {
            Kind::Info
        };
        Self::new(kind, text)
    }
}

impl From<&str> for StatusAnswer {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

/// Whether the words of the plain sentence `note` report a failure: what did not happen and why.
fn is_failure(note: &str) -> bool {
    let n = note.to_lowercase();
    // not-shown-from: words searched for in a sentence, never shown
    [
        "cannot",
        "can't",
        "could not",
        "couldn't",
        "failed",
        "failure",
        "error",
        "not found",
        "refused",
        "denied",
        "not granted",
        "invalid",
        "unknown",
        "no such",
        "nothing was",
        "not saved",
        "not allowed",
        "timed out",
        "no statement",
        "no connection",
    ]
    .iter()
    // not-shown-to-here
    .any(|w| n.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0070 behaviour 4e: the kind of a plain sentence is guessed from its English words.
    #[test]
    fn a_plain_sentence_is_judged_by_its_words() {
        for failure in [
            "No statement at the caret",
            "Cannot open /tmp/x: No such file or directory",
            "Push failed: rejected",
            "The clone timed out; nothing was kept.",
        ] {
            assert_eq!(StatusAnswer::from(failure).kind, Kind::Error, "{failure}");
        }
        for note in [
            "Saved",
            "Copied 3 lines",
            "Cloned shop",
            "Committed 2 files",
        ] {
            assert_eq!(StatusAnswer::from(note).kind, Kind::Info, "{note}");
        }
    }

    /// SPEC-0070 v15 AK-14: the kind is what the place said, in every language; a plain sentence
    /// is judged by its English words.
    #[test]
    fn an_answer_keeps_the_kind_it_was_given() {
        for failure in [
            "Not started: could not save a.js",
            "Nicht gestartet: a.js wurde nicht gespeichert",
        ] {
            let said = StatusAnswer::failure(failure);
            assert_eq!(said.kind, Kind::Error, "{failure}");
        }
        for outcome in ["Checked out error-page", "Zweig error-page ausgecheckt"] {
            let said = StatusAnswer::outcome(outcome);
            assert_eq!(said.kind, Kind::Info, "{outcome}");
        }
        assert_eq!(
            StatusAnswer::from("Push failed: rejected").kind,
            Kind::Error
        );
        assert_eq!(StatusAnswer::from("Saved".to_owned()).kind, Kind::Info);
        let refused = StatusAnswer::failure("Nicht vertraut").with_button("Vertrauen…", "Trust");
        let button = refused.button.expect("the button stays with the answer");
        assert_eq!((&*button.label, &*button.action), ("Vertrauen…", "Trust"));
    }
}
