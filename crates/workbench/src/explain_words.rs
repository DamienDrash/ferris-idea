//! The words of an agent's error card in the window's language, by the kind that
//! `ferris_idea_core::ai_sessions::errors::explain` gives (SPEC-0369 behaviour 14). The crate's
//! English sentences stay for the log.

use ferris_idea_core::ai_sessions::errors::{Explained, Fix};
use ferris_idea_i18n::t;

/// The button that does `fix`; `name` is the agent's.
pub(crate) fn fix_label(fix: Fix, name: &str) -> String {
    match fix {
        Fix::OpenAgentSettings => t!("agent-error-fix-settings", name = name),
        Fix::ChooseModel => t!("agent-error-fix-model"),
        Fix::TryAgain => t!("agent-error-fix-again"),
        Fix::SignIn => t!("agent-error-fix-sign-in"),
        Fix::RestartSession => t!("agent-error-fix-restart"),
        Fix::ConnectClaude => t!("agent-error-fix-connect"),
        Fix::ShowAgentLog => t!("agent-error-fix-log"),
        Fix::EditAgentConfiguration => t!("agent-error-fix-configuration"),
    }
}

/// Puts the sentence, what to do and the transcript line of `card` into the window's language.
/// What the agent or its log said stays in its words.
pub(crate) fn word(card: &mut Explained, name: &str) {
    let v = card.values.clone();
    let why = |reason: String| t!("agent-error-no-answer", name = name, why = reason);
    let (sentence, todo, line) = match card.kind {
        "crashed" => {
            let how = match v.code {
                Some(code) => t!("agent-error-exit-code", code = code),
                None => t!("agent-error-signal"),
            };
            let restart = card.todo == "Restart the session to go on."; // not-shown: the crate's words, compared
            (
                t!("agent-error-crashed", name = name, how = how),
                restart.then(|| t!("agent-error-crashed-do")),
                t!("agent-error-ended", name = name),
            )
        }
        "limit" => (
            t!(
                "agent-error-limit",
                name = name,
                limit = v.limit.unwrap_or_default()
            ),
            Some(t!("agent-error-limit-do")),
            why(t!("agent-error-why-limit")),
        ),
        "refusal" => (
            t!("agent-error-refusal", name = name),
            Some(t!("agent-error-refusal-do")),
            why(t!("agent-error-why-refused")),
        ),
        "no_token" => (
            t!("agent-error-token"),
            Some(t!("agent-error-token-do")),
            why(t!("agent-error-why-token")),
        ),
        "model_not_in_plan" => {
            let account = if v.chatgpt {
                t!("agent-error-account-chatgpt")
            } else {
                t!("agent-error-account-plan")
            };
            let model = v.model.unwrap_or_else(|| t!("agent-error-this-model"));
            let todo = if card.fix == Fix::ChooseModel {
                t!("agent-error-plan-do-choose")
            } else {
                t!("agent-error-plan-do-set")
            };
            (
                t!(
                    "agent-error-plan",
                    name = name,
                    model = model,
                    account = account
                ),
                Some(todo),
                why(t!("agent-error-why-model-unavailable")),
            )
        }
        "no_local_model" => {
            let at = v.at.unwrap_or_default();
            let sentence = match v.model {
                Some(model) => t!("agent-error-local-named", at = at, model = model),
                None => t!("agent-error-local", at = at),
            };
            (
                sentence,
                Some(t!("agent-error-local-do")),
                why(t!("agent-error-why-model-missing")),
            )
        }
        "unreachable" => {
            let sentence = match v.at {
                Some(at) => t!("agent-error-nothing-at", at = at),
                None => t!("agent-error-unreachable", name = name),
            };
            (
                sentence,
                Some(t!("agent-error-unreachable-do")),
                why(t!("agent-error-why-nothing")),
            )
        }
        "unknown_model" => (
            t!("agent-error-unknown-model", name = name),
            Some(t!("agent-error-unknown-model-do")),
            why(t!("agent-error-why-unknown-model")),
        ),
        "quota" => {
            let sentence = match v.reset {
                Some(until) => t!("agent-error-quota-until", name = name, until = until),
                None => t!("agent-error-quota", name = name),
            };
            (
                sentence,
                Some(t!("agent-error-quota-do")),
                why(t!("agent-error-why-quota")),
            )
        }
        "rate_limit" => (
            t!("agent-error-rate", name = name),
            Some(t!("agent-error-rate-do")),
            why(t!("agent-error-why-rate")),
        ),
        "not_signed_in" => (
            t!("agent-error-signed-out", name = name),
            Some(t!("agent-error-signed-out-do")),
            why(t!("agent-error-why-signed-out")),
        ),
        "not_started" => (
            t!("agent-error-not-started", name = name),
            Some(t!("agent-error-not-started-do")),
            why(t!("agent-error-why-not-started")),
        ),
        "protocol" => (
            t!("agent-error-protocol", name = name),
            Some(t!("agent-error-protocol-do")),
            why(t!("agent-error-why-error")),
        ),
        "other" => (
            t!("agent-error-other", name = name),
            None,
            why(t!("agent-error-why-error")),
        ),
        _ => return,
    };
    card.sentence = sentence;
    card.line = line;
    if let Some(todo) = todo {
        card.todo = todo;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::ai_sessions::Problem;
    use ferris_idea_core::ai_sessions::errors::explain;

    /// In English the words are the crate's own, so a changed sentence there is seen here.
    #[test]
    fn the_english_words_are_the_crates() {
        let turns = [
            "no_sign_in_token",
            "model_not_in_accessible_catalog: gpt-x",
            "model 'qwen' not found at localhost:11434",
            "connection refused (localhost:11434)",
            "unknown model",
            "usage limit, resets at 5 pm. ",
            "rate limit",
            "not signed in",
            "something else",
        ];
        let mut problems: Vec<Problem> = turns.iter().map(|t| Problem::Turn((*t).into())).collect();
        problems.extend([
            Problem::Exited(Some(2)),
            Problem::Exited(None),
            Problem::Limit("max turns".into()),
            Problem::Refusal,
            Problem::Protocol("no such file".into()),
            Problem::Protocol("garbled".into()),
        ]);
        for problem in problems {
            let english = explain("Codex", &problem, None, true);
            let mut worded = english.clone();
            word(&mut worded, "Codex");
            assert_eq!(worded, english, "{}", english.kind);
            assert_eq!(fix_label(english.fix, "Codex"), english.fix.label("Codex"));
        }
    }
}
