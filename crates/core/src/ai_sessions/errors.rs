//! Errors of a session in words (`SPEC-0363` behaviour 33): every failure of an agent, of the
//! protocol or of its program becomes one plain sentence that names the session, one line what to
//! do, one primary fix and at most one secondary action. The agent's raw text is never the
//! heading; it stays behind Details. Unknown errors fall back to "<name> stopped this turn with an
//! error." and the first sentence of the agent's message, never to raw JSON.
//!
//! The words of the agent are untrusted; masking them is the caller's.

use regex::Regex;

use super::{Problem, clean};

/// What the person can do about an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Open the agent's own settings file in the editor (never parsed or changed here).
    OpenAgentSettings,
    /// Choose another model of the agent's list.
    ChooseModel,
    /// Send the failed prompt again.
    TryAgain,
    /// Sign in through the agent.
    SignIn,
    /// Start the same configured agent again as a new session, in its safest mode.
    RestartSession,
    /// Give the Claude Agent its sign-in token (`SPEC-0368` behaviour 39).
    ConnectClaude,
    /// Open the session's agent log.
    ShowAgentLog,
    /// Open the agent configuration (`agent-host.toml`).
    EditAgentConfiguration,
}

impl Fix {
    /// The button's words; `name` is the session's name.
    pub fn label(self, name: &str) -> String {
        match self {
            Fix::OpenAgentSettings => format!("Open {name} settings"),
            Fix::ChooseModel => "Choose another model".into(),
            Fix::TryAgain => "Try again".into(),
            Fix::SignIn => "Sign in".into(),
            Fix::RestartSession => "Restart session".into(),
            Fix::ConnectClaude => "Connect…".into(),
            Fix::ShowAgentLog => "Show agent log".into(),
            Fix::EditAgentConfiguration => "Edit agent configuration".into(),
        }
    }

    /// The name over MCP and in test ids.
    pub fn id(self) -> &'static str {
        match self {
            Fix::OpenAgentSettings => "open_agent_settings",
            Fix::ChooseModel => "choose_model",
            Fix::TryAgain => "try_again",
            Fix::SignIn => "sign_in",
            Fix::RestartSession => "restart_session",
            Fix::ConnectClaude => "connect_claude",
            Fix::ShowAgentLog => "show_agent_log",
            Fix::EditAgentConfiguration => "edit_agent_configuration",
        }
    }
}

/// An error in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explained {
    /// `no_token`, `model_not_in_plan`, `unknown_model`, `quota`, `rate_limit`, `not_signed_in`,
    /// `unreachable`, `no_local_model`, `crashed`, `not_started`, `protocol`, `limit`, `refusal`
    /// or `other`.
    pub kind: &'static str,
    /// The heading: the session's name and what happened.
    pub sentence: String,
    /// One line what to do.
    pub todo: String,
    /// The one primary fix.
    pub fix: Fix,
    /// At most one secondary action.
    pub secondary: Option<Fix>,
    /// The muted line the transcript keeps ("Codex couldn't answer (model not available)").
    pub line: String,
    /// What the sentence names, for a view that words the card by `kind`.
    pub values: Values,
}

/// The values in the sentence of an [`Explained`] card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Values {
    /// The exit code of a crashed agent; `None` when a signal ended it.
    pub code: Option<i32>,
    /// The limit that stopped the turn.
    pub limit: Option<String>,
    /// The model the plan or the server does not have, if the error names it.
    pub model: Option<String>,
    /// Whether the plan is a ChatGPT account.
    pub chatgpt: bool,
    /// The address of a model server on this computer.
    pub at: Option<String>,
    /// When a used-up quota resets.
    pub reset: Option<String>,
}

/// The model named by an agent's error that the person's plan does not include (`SPEC-0357`
/// behaviour 33): Codex answers `model_not_in_accessible_catalog` or "The 'x' model is not
/// supported when using Codex with a ChatGPT account". `Some("")` when the model is not named.
pub fn plan_model_error(text: &str) -> Option<String> {
    let t = clean(text);
    let lower = t.to_lowercase();
    let catalog = lower.contains("model_not_in_accessible_catalog");
    let account = lower.contains("not supported when using") && lower.contains("account");
    if !catalog && !account {
        return None;
    }
    let patterns = [
        r"model_not_in_accessible_catalog[:\s]+([A-Za-z0-9][\w.:/-]{0,79})",
        r"['`‘]([A-Za-z0-9][\w.:/-]{0,79})['`’] model",
        r#"[Mm]odel \\?["'`‘]?([A-Za-z0-9][\w.:/-]{0,79})\\?["'`’]? is not"#,
    ];
    let name = patterns.iter().find_map(|p| first_capture(p, &t));
    Some(name.unwrap_or_default())
}

fn first_capture(pattern: &'static str, text: &str) -> Option<String> {
    compiled(pattern)?
        .captures(text)
        .map(|c| c[1].trim_end_matches(['.', ':', ',']).to_owned())
}

/// `pattern` compiled once for the process. The window asks for these words on every frame it
/// draws a session (`plan_model_error` for the options row); compiling the patterns each time
/// made one frame take about 230 ms in a debug build.
fn compiled(pattern: &'static str) -> Option<Regex> {
    static COMPILED: std::sync::LazyLock<
        std::sync::Mutex<std::collections::HashMap<&'static str, Option<Regex>>>,
    > = std::sync::LazyLock::new(Default::default);
    COMPILED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(pattern)
        .or_insert_with(|| Regex::new(pattern).ok())
        .clone()
}

/// A local address the text names (`localhost:11434`).
fn address(text: &str) -> Option<String> {
    first_capture(
        r"((?:localhost|127\.0\.0\.1|\[::1\]|0\.0\.0\.0)(?::\d{1,5})?)",
        text,
    )
}

/// The first sentence of the agent's message: the `message` of JSON when there is one, cut at
/// the first full stop, one line, at most 160 characters.
pub fn first_sentence(text: &str) -> String {
    let t = clean(text);
    let message = first_capture(r#""message"\s*:\s*"((?:[^"\\]|\\.)*)""#, &t)
        .map(|m| m.replace("\\\"", "\"").replace("\\n", " "))
        .unwrap_or_else(|| t.clone());
    let line = message
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let end = line.find(". ").map_or(line.len(), |i| i + 1);
    let cut = &line[..end];
    let mut out: String = cut.chars().take(160).collect();
    if out.len() < cut.len() {
        out.push('…');
    }
    out
}

/// The error of `problem` in words for the session `name`. `log_error` is the newest ERROR line
/// of its log, cleaned (a crash shows it); `models` says the agent offers a model list.
pub fn explain(name: &str, problem: &Problem, log_error: Option<&str>, models: bool) -> Explained {
    let e = |kind, sentence: String, todo: &str, fix, secondary, why: &str| Explained {
        kind,
        sentence,
        todo: todo.to_owned(),
        fix,
        secondary,
        line: format!("{name} couldn't answer ({why})"),
        values: Values::default(),
    };
    let text = match problem {
        Problem::Exited(code) => {
            let how = code.map_or_else(
                || "it was ended by a signal".to_owned(),
                |c| format!("exit code {c}"),
            );
            let todo =
                log_error.map_or_else(|| "Restart the session to go on.".into(), first_sentence);
            return Explained {
                line: format!("{name} ended unexpectedly"),
                values: Values {
                    code: *code,
                    ..Values::default()
                },
                ..e(
                    "crashed",
                    format!("{name} stopped unexpectedly ({how})."),
                    &todo,
                    Fix::RestartSession,
                    Some(Fix::ShowAgentLog),
                    "",
                )
            };
        }
        Problem::Limit(l) => {
            return Explained {
                values: Values {
                    limit: Some(l.to_string()),
                    ..Values::default()
                },
                ..e(
                    "limit",
                    format!("{name} stopped at {l}."),
                    "Send a shorter prompt or split the task.",
                    Fix::TryAgain,
                    None,
                    "limit reached",
                )
            };
        }
        Problem::Refusal => {
            return e(
                "refusal",
                format!("{name} refused to go on."),
                "Rephrase the prompt or start a new session.",
                Fix::TryAgain,
                None,
                "refused",
            );
        }
        Problem::Turn(t) | Problem::Protocol(t) => clean(t),
    };
    let lower = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    // The adapter's code, command and variable stay behind Details (`SPEC-0368` v2.5 behaviour 39).
    if has(&["no_sign_in_token"]) {
        return e(
            "no_token",
            "The Claude Agent needs its own sign-in token.".to_owned(),
            "It works in a sandbox that cannot open your keychain.",
            Fix::ConnectClaude,
            None,
            "no sign-in token",
        );
    }
    if let Some(model) = plan_model_error(&text) {
        let account = if has(&["chatgpt"]) {
            "your ChatGPT account"
        } else {
            "your plan"
        };
        let named = (!model.is_empty()).then(|| model.clone());
        let model = if model.is_empty() {
            "this model".to_owned()
        } else {
            model
        };
        let (fix, todo) = if models {
            (Fix::ChooseModel, "Choose a model your plan includes.")
        } else {
            (
                Fix::OpenAgentSettings,
                "Set a model your plan includes in the agent's own settings.",
            )
        };
        return Explained {
            values: Values {
                model: named,
                chatgpt: has(&["chatgpt"]),
                ..Values::default()
            },
            ..e(
                "model_not_in_plan",
                format!("{name} can't use {model} with {account}."),
                todo,
                fix,
                None,
                "model not available",
            )
        };
    }
    let local = address(&text);
    let model_missing = has(&["model"]) && has(&["not found", "does not exist", "no such model"]);
    if let (Some(at), true) = (&local, model_missing) {
        let model = first_capture(r#"model\s+\\?["'`]?([A-Za-z0-9][\w.:/-]{0,79})"#, &text)
            .filter(|m| !matches!(m.as_str(), "not" | "does" | "is"));
        let values = Values {
            at: Some(at.to_string()),
            model: model.clone(),
            ..Values::default()
        };
        return Explained {
            values,
            ..e(
                "no_local_model",
                match model {
                    Some(m) => format!("{at} has no model named {m}."),
                    None => format!("{at} has no such model."),
                },
                "Choose a model the server has, or pull it there.",
                Fix::ChooseModel,
                None,
                "model not found",
            )
        };
    }
    if has(&[
        "connection refused",
        "econnrefused",
        "could not connect",
        "failed to connect",
        "connect error",
    ]) {
        return Explained {
            values: Values {
                at: local.clone(),
                ..Values::default()
            },
            ..e(
                "unreachable",
                match &local {
                    Some(at) => format!("Nothing answers at {at}. Is the model server running?"),
                    None => format!("{name} can't reach its model server."),
                },
                "Start the server or check the network, then try again.",
                Fix::TryAgain,
                None,
                "nothing answers",
            )
        };
    }
    if model_missing || has(&["unknown model", "invalid model", "model_not_found"]) {
        return e(
            "unknown_model",
            format!("{name} doesn't know the model it was asked to use."),
            "Choose another model.",
            if models {
                Fix::ChooseModel
            } else {
                Fix::OpenAgentSettings
            },
            None,
            "unknown model",
        );
    }
    if has(&[
        "insufficient_quota",
        "quota",
        "usage limit",
        "credit balance",
    ]) {
        let reset = first_capture(
            r"(?i)(?:resets?|try again)\s+(?:at|in|after)\s+([^,;\n]{1,40}?)(?:\.\s|\.$|$)",
            &text,
        );
        return Explained {
            values: Values {
                reset: reset.clone(),
                ..Values::default()
            },
            ..e(
                "quota",
                match &reset {
                    Some(r) => format!("{name} has used up its quota until {r}."),
                    None => format!("{name} has used up its quota."),
                },
                "Wait for the quota to reset, or change the plan.",
                Fix::TryAgain,
                None,
                "quota used up",
            )
        };
    }
    if has(&["rate limit", "rate_limit", "too many requests"]) || lower.starts_with("429") {
        return e(
            "rate_limit",
            format!("{name} is asked too often right now."),
            "Wait a moment, then try again.",
            Fix::TryAgain,
            None,
            "rate limited",
        );
    }
    if has(&[
        "not signed in",
        "not logged in",
        "unauthorized",
        "unauthenticated",
        "authentication required",
        "auth_required",
        "login required",
        "invalid api key",
    ]) {
        return e(
            "not_signed_in",
            format!("{name} is not signed in."),
            "Sign in to go on.",
            Fix::SignIn,
            None,
            "not signed in",
        );
    }
    if matches!(problem, Problem::Protocol(_)) {
        if has(&[
            "cannot be started",
            "no such file",
            "not found",
            "permission denied",
        ]) {
            return e(
                "not_started",
                format!("{name} could not be started."),
                "Check its command in the agent configuration.",
                Fix::EditAgentConfiguration,
                Some(Fix::ShowAgentLog),
                "not started",
            );
        }
        return e(
            "protocol",
            format!("{name} stopped talking to Ferris IDEA as expected."),
            "Restart the session; the agent log says more.",
            Fix::RestartSession,
            Some(Fix::ShowAgentLog),
            "error",
        );
    }
    e(
        "other",
        format!("{name} stopped this turn with an error."),
        &first_sentence(&text),
        Fix::TryAgain,
        Some(Fix::ShowAgentLog),
        "error",
    )
}

/// The agent's own settings file, for agents known to keep one: Codex `~/.codex/config.toml`,
/// Gemini CLI `~/.gemini/settings.json`. `program` is the configured command or the agent's id.
pub fn own_settings_file(program: &str, home: &std::path::Path) -> Option<std::path::PathBuf> {
    let program = std::path::Path::new(program)
        .file_name()?
        .to_string_lossy()
        .to_lowercase();
    if program.contains("codex") {
        Some(home.join(".codex/config.toml"))
    } else if program.contains("gemini") {
        Some(home.join(".gemini/settings.json"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(t: &str) -> Explained {
        explain("Codex", &Problem::Turn(t.into()), None, false)
    }

    /// SPEC-0368 AK-31: the card for a Claude Agent without a token holds no code, command or
    /// variable, and Connect… is its one fix.
    #[test]
    fn the_card_for_a_missing_claude_token_has_no_code() {
        let wire = crate::agent_host::claude_adapter::NO_TOKEN;
        assert!(wire.contains("setup-token"), "{wire}");
        for (wire, models) in [(wire.to_owned(), false), (format!("Error: {wire}"), true)] {
            let c = explain("Claude Agent", &Problem::Protocol(wire), None, models);
            assert_eq!((c.fix, c.secondary), (Fix::ConnectClaude, None));
            assert_eq!(c.sentence, "The Claude Agent needs its own sign-in token.");
            let card = [&c.sentence, &c.todo, &c.line, &c.fix.label("Claude Agent")];
            for text in card {
                for word in [
                    "no_sign_in_token",
                    "setup-token",
                    "CLAUDE_CODE_",
                    "process-env",
                    "`",
                ] {
                    assert!(!text.contains(word), "{word}: {text}");
                }
            }
        }
        let other = Problem::Protocol("program_exited: 1".into());
        assert_ne!(
            explain("Codex", &other, None, false).fix,
            Fix::ConnectClaude
        );
    }

    /// `SPEC-0363` behaviour 33, AK-21: the known kinds have their sentence and one fix; raw text
    /// is never the heading.
    #[test]
    fn known_errors_map_to_a_sentence_and_one_fix() {
        let plan = turn(
            r#"{"type":"error","status":400,"error":{"message":"The 'gpt-6.2-sol' model is not supported when using Codex with a ChatGPT account."}}"#,
        );
        assert_eq!(plan.kind, "model_not_in_plan");
        assert_eq!(
            plan.sentence,
            "Codex can't use gpt-6.2-sol with your ChatGPT account."
        );
        assert_eq!(plan.fix, Fix::OpenAgentSettings);
        assert_eq!(plan.line, "Codex couldn't answer (model not available)");
        let with_list = explain(
            "Codex",
            &Problem::Turn("model_not_in_accessible_catalog: gpt-x".into()),
            None,
            true,
        );
        assert_eq!(with_list.fix, Fix::ChooseModel);

        let down = turn("error sending request: connection refused (localhost:11434)");
        assert_eq!(down.kind, "unreachable");
        assert_eq!(
            down.sentence,
            "Nothing answers at localhost:11434. Is the model server running?"
        );
        assert_eq!(down.fix, Fix::TryAgain);
        let missing = turn(
            r#"{"error":"model \"llama3.2\" not found, try pulling it first"} at localhost:11434"#,
        );
        assert_eq!(missing.kind, "no_local_model");
        assert_eq!(
            missing.sentence,
            "localhost:11434 has no model named llama3.2."
        );
        assert_eq!(missing.fix, Fix::ChooseModel);

        let quota = turn("insufficient_quota: your usage limit resets at 14:00 UTC.");
        assert_eq!(
            quota.sentence,
            "Codex has used up its quota until 14:00 UTC."
        );
        assert_eq!(quota.values.reset.as_deref(), Some("14:00 UTC"));
        assert_eq!(turn("429 Too Many Requests").kind, "rate_limit");
        let auth = turn("401 Unauthorized: not logged in");
        assert_eq!((auth.kind, auth.fix), ("not_signed_in", Fix::SignIn));

        let crash = explain(
            "Codex",
            &Problem::Exited(Some(3)),
            Some("Error: config file is broken. More text follows"),
            false,
        );
        assert_eq!(crash.sentence, "Codex stopped unexpectedly (exit code 3).");
        assert_eq!(crash.todo, "Error: config file is broken.");
        assert_eq!(
            (crash.fix, crash.secondary),
            (Fix::RestartSession, Some(Fix::ShowAgentLog))
        );
        let start = explain(
            "Codex",
            &Problem::Protocol("the agent's program cannot be started: No such file".into()),
            None,
            false,
        );
        assert_eq!(start.fix, Fix::EditAgentConfiguration);

        let other = turn(r#"{"code":-32000,"message":"the model is busy. Retry later"}"#);
        assert_eq!(other.sentence, "Codex stopped this turn with an error.");
        assert_eq!(other.todo, "the model is busy.");
        assert_eq!(turn("the model is busy").todo, "the model is busy");
        assert_eq!(Fix::OpenAgentSettings.label("Codex"), "Open Codex settings");
    }

    #[test]
    fn agents_keep_their_own_settings_files() {
        let home = std::path::Path::new("/h");
        assert_eq!(
            own_settings_file("/usr/local/bin/codex-acp", home),
            Some(home.join(".codex/config.toml"))
        );
        assert_eq!(own_settings_file("/bin/sh", home), None);
    }
}
