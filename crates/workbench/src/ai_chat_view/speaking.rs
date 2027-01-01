//! What a screen reader speaks about the sessions (`SPEC-0363` behaviour 68): each change once,
//! never the words as they arrive and never a time that counts on. The window's announcer speaks
//! it, so it is heard whether the AI Chat window is open or not.

use std::collections::HashMap;

use ferris_idea_core::ai_sessions::{Kind, Say, Session, Status};
use ferris_idea_i18n::t;

/// How a sentence of the AI Chat window is spoken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hear {
    /// After what is being read.
    Polite,
    /// At once.
    AtOnce,
    /// At once when the keyboard is in the AI Chat window, else after what is being read.
    AtOnceInside,
    /// Only when the keyboard is in the AI Chat window.
    OnlyInside,
}

/// A sentence and how it is spoken.
pub(super) type Sentence = (String, Hear);

/// What was known of a session at the last look.
#[derive(Default)]
struct Known {
    need: Option<(Status, u64)>,
    silent: bool,
    turns: u64,
    asks_nothing: bool,
}

/// What was spoken about the sessions so far.
#[derive(Default)]
pub(super) struct Speaking {
    /// `None` before the first look: what was there before is no change.
    known: Option<HashMap<String, Known>>,
    /// The request whose buttons were said to be active.
    active: Option<String>,
}

impl Speaking {
    /// The sentences for what changed since the last look. `asks_nothing` tells whether a session
    /// works in a mode without questions, `files` how many files its turn changed, once that is known.
    pub(super) fn changes(
        &mut self,
        sessions: &[Session],
        shown: &str,
        asks_nothing: impl Fn(&str) -> bool,
        files: impl Fn(&str, u64) -> Option<usize>,
        say: &Say,
    ) -> Vec<Sentence> {
        let first = self.known.is_none();
        let known = self.known.get_or_insert_with(HashMap::new);
        known.retain(|id, _| sessions.iter().any(|s| s.id == *id));
        let mut out = Vec::new();
        for s in sessions
            .iter()
            .filter(|s| s.kind != Kind::ClaudeCodeEarlier)
        {
            let mut now = Known {
                need: s.needs_you.then_some((s.status, s.since)),
                silent: s.status == Status::NoSignOfLife,
                turns: s.turns,
                asks_nothing: asks_nothing(&s.id),
            };
            let before = known.entry(s.id.clone()).or_insert_with(|| Known {
                turns: s.turns,
                ..Known::default()
            });
            let name = say.words(&s.subject);
            if now.asks_nothing && !before.asks_nothing {
                out.push((
                    t!("ai-spoken-asks-nothing", name = name.clone()),
                    Hear::AtOnce,
                ));
            }
            if now.need.is_some() && now.need != before.need {
                let hear = if s.id == shown {
                    Hear::AtOnceInside
                } else {
                    Hear::Polite
                };
                out.push((crate::ai_words::sentence(s, say), hear));
            } else if now.silent && !before.silent {
                out.push((crate::ai_words::sentence(s, say), Hear::Polite));
            } else if now.turns > before.turns && now.need.is_none() && s.kind != Kind::Chat {
                let turn = now.turns;
                match files(&s.id, turn) {
                    // The host still compares the files: said at a later look, with their number.
                    None if s.status == Status::Working => now.turns = before.turns,
                    None | Some(0) => {
                        out.push((t!("ai-spoken-turn", name = name, turn = turn), Hear::Polite))
                    }
                    Some(n) => out.push((
                        t!("ai-spoken-turn-files", name = name, turn = turn, n = n),
                        Hear::Polite,
                    )),
                }
            }
            *before = now;
        }
        if first { Vec::new() } else { out }
    }

    /// The buttons of `request` can be pressed now; said once for each request.
    pub(super) fn active(&mut self, request: Option<&str>) -> Option<Sentence> {
        let request = request.filter(|r| self.active.as_deref() != Some(*r))?;
        self.active = Some(request.to_owned());
        Some((t!("ai-spoken-active"), Hear::OnlyInside))
    }
}

/// "Answer complete, 14 lines, 1 code block" for the Markdown `answer`.
pub(super) fn answer_complete(answer: &str) -> Sentence {
    let fences = answer
        .lines()
        .filter(|l| l.trim_start().starts_with("```"))
        .count();
    let lines = answer.lines().count();
    let said = match fences / 2 {
        0 => t!("ai-spoken-answer", lines = lines),
        blocks => t!("ai-spoken-answer-code", lines = lines, blocks = blocks),
    };
    (said, Hear::Polite)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0363` AK-56: the sentence of a finished answer, and the active button once a request.
    #[test]
    fn an_answer_and_an_active_button() {
        let said = |answer: &str| answer_complete(answer).0;
        assert_eq!(said("one\ntwo"), "Answer complete, 2 lines");
        assert_eq!(
            said("Use:\n```rust\nfn a() {}\n```"),
            "Answer complete, lines: 4, code blocks: 1"
        );
        let mut s = Speaking::default();
        assert!(s.active(None).is_none());
        assert!(s.active(Some("a/r1")).is_some());
        assert!(s.active(Some("a/r1")).is_none());
        assert!(s.active(None).is_none() && s.active(Some("a/r1")).is_none());
        assert!(s.active(Some("a/r2")).is_some());
    }
}
