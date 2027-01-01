//! The words of the AI Chat window for what `core::ai_sessions` reports by kind (`SPEC-0363`
//! behaviours 7 to 13 and 41, `SPEC-0369`): states, groups, ages, the sentence of a session and the
//! row of a tool call. MCP, the log and the notifications keep the English of `core`; the tests
//! compare both, so the English of the window and of the tools stays the same.

use ferris_idea_core::agent_host::ToolCall;
use ferris_idea_core::ai_sessions::{Group, Kind, Problem, Say, Session, Status, tool_rows};
use ferris_idea_i18n::{protected, t};

/// The word of a state.
pub(crate) fn status_word(status: Status) -> String {
    match status {
        Status::Working => t!("ai-words-working"),
        Status::NoSignOfLife => t!("ai-words-silent"),
        Status::NeedsApproval => t!("ai-words-approval"),
        Status::NeedsInput => t!("ai-words-input"),
        Status::SignInNeeded => t!("ai-words-sign-in"),
        Status::Error => t!("ai-words-error"),
        Status::Ready => t!("ai-words-ready"),
        Status::Done => t!("ai-words-done"),
        Status::Stopped => t!("ai-words-stopped"),
    }
}

/// The heading of a group of the switcher.
pub(crate) fn group_title(group: Group) -> String {
    match group {
        Group::NeedsYou => t!("ai-words-group-needs-you"),
        Group::Running => t!("ai-words-group-running"),
        Group::ChatsAndIdle => t!("ai-words-group-idle"),
        Group::Earlier => t!("ai-words-group-earlier"),
    }
}

/// An age as `core::ai_sessions::age` gives it: seconds, minutes, then the time of day.
pub(crate) fn age(since: u64, say: &Say) -> String {
    let secs = say.now.saturating_sub(since);
    if secs < 60 {
        t!("ai-words-seconds", n = secs)
    } else if secs < 3600 {
        t!("ai-words-minutes", n = secs / 60)
    } else {
        ferris_idea_core::ai_sessions::age(since, say.now, say.offset)
    }
}

/// The sentence of a session (`Session::sentence` in the language of the window).
pub(crate) fn sentence(s: &Session, say: &Say) -> String {
    let n = say.words(&s.subject);
    let terminal = s.kind == Kind::ClaudeCode;
    match s.status {
        Status::Working => match &s.step {
            Some(step) => working(n, &say.words(step)),
            None => t!("ai-words-is-working", name = n),
        },
        Status::NoSignOfLife => {
            let age = age(s.since, say);
            if say.now.saturating_sub(s.since) < 3600 {
                t!("ai-words-silent-for", name = n, age = age)
            } else {
                t!("ai-words-silent-since", name = n, time = age)
            }
        }
        Status::NeedsApproval if terminal => t!("ai-words-answer-terminal", name = n),
        Status::NeedsApproval => {
            // The kinds `Session::approval` knows.
            let what = match s.approval.as_str() {
                // not-shown: chooses the form of the message
                " to run a command" => "command",
                // not-shown: chooses the form of the message
                " to change a file" => "file",
                // not-shown: chooses the form of the message
                _ => "other",
            };
            protected!("ai-sessions-asks-approval", name = n, what = what).into()
        }
        Status::NeedsInput if terminal => t!("ai-words-wait-terminal", name = n),
        Status::NeedsInput => t!("ai-words-asks", name = n),
        Status::SignInNeeded => t!("ai-words-needs-sign-in", name = n),
        Status::Error => match &s.problem {
            Some(Problem::Exited(Some(code))) => {
                t!("ai-words-exit-code", name = n, code = code.to_string())
            }
            Some(Problem::Exited(None)) => t!("ai-words-signal", name = n),
            // The agent's or the service's own report, explained in `core::ai_sessions::errors`.
            Some(Problem::Turn(_) | Problem::Protocol(_)) => s.sentence(say),
            Some(Problem::Limit(l)) => t!("ai-words-limit", name = n, limit = say.words(l)),
            Some(Problem::Refusal) => t!("ai-words-refused", name = n),
            None => t!("ai-words-has-error", name = n),
        },
        Status::Ready if s.kind == Kind::Chat => t!("ai-words-ready-question", name = n),
        Status::Ready if s.turns == 0 => t!("ai-words-ready-first", name = n),
        Status::Ready => t!("ai-words-ready-next", name = n),
        Status::Done if s.kind == Kind::ClaudeCodeEarlier => t!("ai-words-earlier", name = n),
        Status::Done if s.turns > 0 => t!("ai-words-turn-done", name = n, turn = s.turns),
        Status::Done => t!("ai-words-ended", name = n),
        Status::Stopped => t!("ai-words-you-stopped", name = n),
    }
}

/// A working session with its step: `core` passes the step as the English words of
/// `tool_rows::step`, "editing src/parser.rs".
fn working(n: String, step: &str) -> String {
    match step {
        "answering" => return t!("ai-words-is-answering", name = n),
        "starting" => return t!("ai-words-is-starting", name = n),
        "signing in" => return t!("ai-words-is-signing-in", name = n),
        "asking you a question" => return t!("ai-words-is-asking", name = n),
        "using a tool" => return t!("ai-words-step", name = n, kind = "other"),
        _ => {}
    }
    if let Some(target) = step.strip_prefix("using a tool: ") {
        return t!(
            "ai-words-step-on",
            name = n,
            kind = "other",
            target = target
        );
    }
    let (verb, target) = step.split_once(' ').unwrap_or((step, ""));
    let kind = match verb {
        "reading" => "read",
        "editing" => "edit",
        "deleting" => "delete",
        "moving" => "move",
        "searching" => "search",
        "running" => "execute",
        "fetching" => "fetch",
        "thinking" => "think",
        // not-shown: a step this version of the window does not know keeps the words of `core`
        _ => return format!("{n} is {step}"),
    };
    if target.is_empty() {
        t!("ai-words-step", name = n, kind = kind)
    } else {
        t!("ai-words-step-on", name = n, kind = kind, target = target)
    }
}

/// The label of a tool row (`tool_rows::label` in the language of the window).
pub(crate) fn tool_label(call: &ToolCall) -> String {
    if tool_rows::is_question(call) {
        return t!("ai-words-asked");
    }
    let target = tool_rows::shown_target(call);
    let kind = match call.kind.as_str() {
        k @ ("read" | "edit" | "delete" | "move" | "search" | "execute" | "fetch" | "think") => k,
        // not-shown: chooses the form of the message
        _ => "other",
    };
    let running = tool_rows::running(call);
    let failed = call.status == "failed";
    if target.is_empty() || kind == "think" {
        return match (running, failed) {
            (true, _) => t!("ai-words-does", kind = kind),
            (_, true) => t!("ai-words-could-not", kind = kind),
            _ => t!("ai-words-did", kind = kind),
        };
    }
    let words = match (running, failed) {
        (true, _) => t!("ai-words-does-on", kind = kind, target = target),
        (_, true) => t!("ai-words-could-not-on", kind = kind, target = target),
        _ => t!("ai-words-did-on", kind = kind, target = target),
    };
    match call.lines {
        Some((added, removed)) if kind == "edit" => format!("{words} +{added} −{removed}"),
        _ => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(status: Status) -> Session {
        Session {
            id: "agent-1".into(),
            kind: Kind::Agent,
            name: "Codex".into(),
            subject: "Codex".into(),
            title: None,
            status,
            since: 1_000,
            step: None,
            step_since: None,
            needs_you: false,
            unseen: false,
            problem: None,
            approval: String::new(),
            turns: 0,
            mode: None,
            model: None,
            model_source: "agent_list",
            queue_length: 0,
            queue_paused: false,
        }
    }

    /// The window's English is the English agents read (`Session::sentence`, `tool_rows`).
    #[test]
    fn english_is_the_same_as_in_core() {
        let mask = |s: &str| s.to_owned();
        for now in [1_012, 1_200, 9_000] {
            let say = Say {
                now,
                offset: 0,
                mask: &mask,
            };
            assert_eq!(
                age(1_000, &say),
                ferris_idea_core::ai_sessions::age(1_000, now, 0)
            );
            for status in Status::ALL {
                assert_eq!(status_word(status), status.word());
                for kind in [
                    Kind::Agent,
                    Kind::Chat,
                    Kind::ClaudeCode,
                    Kind::ClaudeCodeEarlier,
                ] {
                    for turns in [0, 3] {
                        for approval in ["", " to run a command", " to change a file"] {
                            let s = Session {
                                kind,
                                turns,
                                approval: approval.into(),
                                ..session(status)
                            };
                            assert_eq!(sentence(&s, &say), s.sentence(&say));
                        }
                    }
                }
            }
            for problem in [
                Problem::Exited(Some(2)),
                Problem::Exited(None),
                Problem::Limit("max_tokens".into()),
                Problem::Refusal,
                Problem::Turn("quota".into()),
            ] {
                let s = Session {
                    problem: Some(problem),
                    ..session(Status::Error)
                };
                assert_eq!(sentence(&s, &say), s.sentence(&say));
            }
            for step in [
                "answering",
                "starting",
                "signing in",
                "asking you a question",
            ] {
                let s = Session {
                    step: Some(step.into()),
                    ..session(Status::Working)
                };
                assert_eq!(sentence(&s, &say), s.sentence(&say));
            }
        }
        for group in [
            Group::NeedsYou,
            Group::Running,
            Group::ChatsAndIdle,
            Group::Earlier,
        ] {
            assert_eq!(group_title(group), group.title());
        }
    }

    #[test]
    fn english_of_a_tool_call_is_the_same_as_in_core() {
        let mask = |s: &str| s.to_owned();
        let say = Say {
            now: 1_012,
            offset: 0,
            mask: &mask,
        };
        for kind in [
            "read", "edit", "delete", "move", "search", "execute", "fetch", "think", "other",
        ] {
            for status in ["completed", "failed", "pending", "in_progress"] {
                for target in ["", "src/a b.rs", "AskUserQuestion"] {
                    let call = ToolCall {
                        id: "1".into(),
                        kind: kind.into(),
                        status: status.into(),
                        target: target.into(),
                        lines: Some((6, 2)),
                    };
                    assert_eq!(tool_label(&call), tool_rows::label(&call), "{call:?}");
                    let s = Session {
                        step: Some(tool_rows::step(&call)),
                        ..session(Status::Working)
                    };
                    assert_eq!(sentence(&s, &say), s.sentence(&say));
                }
            }
        }
    }
}
