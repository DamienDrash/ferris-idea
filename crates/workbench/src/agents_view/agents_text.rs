//! Agent text in words and the safe start mode of the Agents tab (`SPEC-0357` v4 behaviours 29
//! and 30, v4.1 behaviours 29, 32 and 33, IMP-0589, IMP-0590): terminal control codes are taken
//! out of all agent text, a log line is shown by its level and message, JSON an agent hands over
//! is summarised (an error by its message, a model list by its count and names), long text is
//! shortened, and the full text replaces the summary on request; a model the person's plan does
//! not include is recognised; a new session starts in the agent's mode that asks before changes.

use ferris_idea_core::agent_host::Offer;
use ferris_idea_i18n::t;

/// Longest summary before it is shortened (behaviour 29).
pub const SUMMARY_CHARS: usize = 800;
/// Most lines of a summary (behaviour 29).
pub const SUMMARY_LINES: usize = 12;
/// Model names a summary names (behaviour 29).
const MODEL_NAMES: usize = 5;

/// Agent text as shown: the summary, and the full text Show full text puts in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readable {
    /// What is shown.
    pub summary: String,
    /// The summary left something out; Show full text shows the whole text.
    pub shortened: bool,
    /// The whole text: control codes taken out, JSON laid out on lines (v4.1 behaviour 29).
    pub full: String,
    /// How many more lines the full text has than the summary.
    pub more_lines: usize,
}

/// `text` without terminal control codes (v4.1 behaviour 29), shared with the session sentences
/// of `SPEC-0363`.
pub use ferris_idea_core::ai_sessions::clean;

/// The words of a log level, if `w` is one.
fn level_word(w: &str) -> Option<String> {
    Some(match w {
        "ERROR" => t!("b2-agents-log-error"),
        "WARN" | "WARNING" => t!("b2-agents-log-warning"),
        "INFO" => t!("b2-agents-log-info"),
        "DEBUG" => t!("b2-agents-log-debug"),
        "TRACE" => t!("b2-agents-log-trace"),
        _ => return None,
    })
}

/// Whether `w` is a time stamp of a log line (`2026-12-01T20:15:03.123Z`, `20:15:03`).
fn is_timestamp(w: &str) -> bool {
    w.len() >= 8
        && w.starts_with(|c: char| c.is_ascii_digit())
        && w.contains(':')
        && w.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '-' | ':' | '.' | 'T' | 'Z' | '+'))
}

/// `rest` without the targets and spans a log line names before its message
/// (`session_loop{id=1}: codex_core::codex: `): the first may be a plain name, later ones are
/// paths (`a::b`) or spans (`name{…}`), so a message such as "error: x" is kept.
fn strip_targets(mut rest: &str) -> &str {
    let mut first = true;
    loop {
        let b = rest.as_bytes();
        let mut end = 0;
        let mut path = false;
        loop {
            while end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'_') {
                end += 1;
            }
            if end > 0 && rest[end..].starts_with("::") {
                end += 2;
                path = true;
                continue;
            }
            break;
        }
        if end == 0 || !b[0].is_ascii_alphabetic() {
            return rest;
        }
        let mut span = false;
        if rest[end..].starts_with('{') {
            let mut depth = 0usize;
            let mut close = None;
            for (i, c) in rest[end..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(end + i + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            match close {
                Some(c) => end = c,
                None => return rest,
            }
            span = true;
        }
        match rest[end..].strip_prefix(": ") {
            Some(after) if first || path || span => rest = after,
            _ => return rest,
        }
        first = false;
    }
}

/// A log line of a Rust program (`tracing` or `env_logger`) by its level and message
/// (v4.1 behaviour 29): `Error: the message`.
fn log_line(line: &str) -> Option<String> {
    let t = line.trim_start();
    if let Some(inner) = t.strip_prefix('[') {
        let (head, msg) = inner.split_once(']')?;
        let mut words = head.split_whitespace();
        let level = level_word(words.next().filter(|w| is_timestamp(w)).and(words.next())?)?;
        return Some(format!("{level}: {}", msg.trim()));
    }
    let (first, rest) = t.split_once(char::is_whitespace)?;
    let (level, rest) = if is_timestamp(first) {
        let rest = rest.trim_start();
        let (lvl, rest) = rest.split_once(char::is_whitespace)?;
        (level_word(lvl)?, rest.trim_start())
    } else {
        let level = level_word(first)?;
        let rest = rest.trim_start();
        // Without a time stamp a target must follow, or it is no log line.
        let msg = strip_targets(rest);
        if msg.len() == rest.len() {
            return None;
        }
        (level, rest)
    };
    Some(format!("{level}: {}", strip_targets(rest).trim()))
}

/// `text` in words (behaviour 29).
pub fn readable(text: &str) -> Readable {
    let cleaned = clean(text);
    let mut collapsed = false;
    let lines: Vec<String> = cleaned
        .lines()
        .map(|l| match log_line(l) {
            Some(w) => {
                collapsed = true;
                w
            }
            None => l.to_owned(),
        })
        .collect();
    let joined = lines.join("\n");
    let mut summary = String::new();
    let mut replaced = false;
    let mut rest = joined.as_str();
    while let Some((before, value, after)) = next_json(rest) {
        summary.push_str(before);
        summary.push_str(&describe(&value));
        replaced = true;
        rest = drop_debug(after);
    }
    summary.push_str(rest);
    let summary = summary.trim().to_owned();
    let (summary, cut) = shorten(&summary);
    let full = full_text(&cleaned);
    let more_lines = full.lines().count().saturating_sub(summary.lines().count());
    Readable {
        summary,
        shortened: replaced || cut || collapsed,
        full,
        more_lines,
    }
}

/// The full text of agent text (v4.1 behaviour 29): control codes taken out, each JSON object or
/// array laid out on lines of its own.
pub fn full_text(text: &str) -> String {
    let text = clean(text);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some((before, value, after)) = next_json(rest) {
        let before = before.trim_end_matches([' ', '\t']);
        out.push_str(before);
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&serde_json::to_string_pretty(&value).unwrap_or_default());
        let after = after.trim_start_matches([' ', '\t']);
        if !after.is_empty() && !after.starts_with('\n') {
            out.push('\n');
        }
        rest = after;
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// The model named by an agent's error that the person's plan does not include (v4.1
/// behaviour 33), shared with the error sentences of `SPEC-0363` behaviour 33.
pub use ferris_idea_core::ai_sessions::errors::plan_model_error;

/// The first JSON object with at least one field, or array holding an object or array, in
/// `text`, and the text around it.
fn next_json(text: &str) -> Option<(&str, serde_json::Value, &str)> {
    let mut from = 0;
    while let Some(at) = text[from..].find(['{', '[']).map(|i| i + from) {
        let mut stream =
            serde_json::Deserializer::from_str(&text[at..]).into_iter::<serde_json::Value>();
        if let Some(Ok(value)) = stream.next() {
            let end = at + stream.byte_offset();
            // A list of plain values ("[1]" of "- [1] a.txt", "[a, b]") stays as written: it is
            // text, not data (hand test 221 finding a).
            let rich = match &value {
                serde_json::Value::Object(m) => !m.is_empty(),
                serde_json::Value::Array(a) => a.iter().any(|v| v.is_object() || v.is_array()),
                _ => false,
            };
            if rich {
                return Some((&text[..at], value, &text[end..]));
            }
        }
        from = at + 1;
    }
    None
}

/// Rust debug notation right after a JSON value (`Some(Other)`, `None`) is no message.
fn drop_debug(after: &str) -> &str {
    let t = after.trim_start();
    // not-shown: the marks of Rust debug notation that are cut off
    for word in ["Some(", "Ok(", "Err("] {
        if let Some(inner) = t.strip_prefix(word) {
            let mut depth = 1usize;
            for (i, ch) in inner.char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return &inner[i + 1..];
                        }
                    }
                    _ => {}
                }
            }
            return "";
        }
    }
    match t.strip_prefix("None") {
        Some(rest) => rest,
        None => after,
    }
}

/// One JSON value in words.
fn describe(v: &serde_json::Value) -> String {
    if let Some(message) = error_message(v) {
        return message;
    }
    if let Some(names) = model_names(v) {
        let n = names.len();
        let shown = names
            .iter()
            .take(MODEL_NAMES)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        return if n > MODEL_NAMES {
            t!(
                "b2-agents-models-more",
                n = n,
                shown = shown.as_str(),
                more = n - MODEL_NAMES
            )
        } else {
            t!("b2-agents-models", n = n, shown = shown.as_str())
        };
    }
    match v {
        serde_json::Value::Object(m) => t!("b2-agents-data-fields", n = m.len()),
        serde_json::Value::Array(a) => t!("b2-agents-data-items", n = a.len()),
        other => other.to_string(),
    }
}

/// The message of an error object: `error.message`, `message`, or `error` as text.
fn error_message(v: &serde_json::Value) -> Option<String> {
    let o = v.as_object()?;
    let is_error = o.contains_key("error")
        || o.get("type").and_then(|t| t.as_str()) == Some("error")
        || (o.contains_key("code") && o.contains_key("message"));
    if !is_error {
        return None;
    }
    let text = match o.get("error") {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(e @ serde_json::Value::Object(_)) => {
            error_message(e).or_else(|| e["message"].as_str().map(str::to_owned))
        }
        _ => None,
    }
    .or_else(|| o.get("message").and_then(|m| m.as_str()).map(str::to_owned))?;
    // A message that is itself JSON is described in turn.
    Some(readable(&text).summary)
}

/// The names of a model list: an array, or `models`, `availableModels` or `data` of an object,
/// whose items carry `modelId`, `id` or `name`.
fn model_names(v: &serde_json::Value) -> Option<Vec<String>> {
    let list = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(o) => ["models", "availableModels", "data"]
            .iter()
            .find_map(|k| o.get(*k).and_then(|l| l.as_array()))?,
        _ => return None,
    };
    let names: Vec<String> = list
        .iter()
        .map(|item| {
            ["modelId", "id", "name", "model"]
                .iter()
                .find_map(|k| item.get(*k).and_then(|n| n.as_str()))
                .map(str::to_owned)
        })
        .collect::<Option<_>>()?;
    (!names.is_empty()).then_some(names)
}

/// `text` cut to [`SUMMARY_LINES`] lines and [`SUMMARY_CHARS`] characters.
fn shorten(text: &str) -> (String, bool) {
    let mut out: String = text
        .lines()
        .take(SUMMARY_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    let mut cut = text.lines().count() > SUMMARY_LINES;
    if out.chars().count() > SUMMARY_CHARS {
        out = out.chars().take(SUMMARY_CHARS).collect();
        cut = true;
    }
    if cut {
        out.push_str(" …");
    }
    (out, cut)
}

pub use ferris_idea_core::ai_sessions::modes::{without_questions, words};

/// How safe mode `o` is to start in: 0 the agent's "default", 1 a mode that asks, 2 read-only;
/// `None` for a mode without questions or an unknown one.
fn rank(o: &Offer) -> Option<u8> {
    if without_questions(o) {
        return None;
    }
    let (id, name) = (words(&o.id), words(&o.name));
    let has = |k: &str| id.split(' ').any(|w| w == k) || name.split(' ').any(|w| w == k);
    if id == "default" || name == "default" {
        Some(0)
    } else if has("ask") || has("manual") {
        Some(1)
    } else if id.contains("read only")
        || name.contains("read only")
        || has("readonly")
        || has("plan")
    {
        Some(2)
    } else {
        None
    }
}

/// The mode a new session should be switched to, if the one in force does not ask
/// (behaviour 30): the agent's "default", else one that asks, else a read-only one.
pub fn safe_start_mode(offered: &[Offer], current: Option<&str>) -> Option<String> {
    if let Some(cur) = current.and_then(|c| offered.iter().find(|o| o.id == c))
        && rank(cur).is_some()
    {
        return None;
    }
    offered
        .iter()
        .filter_map(|o| rank(o).map(|r| (r, o)))
        .min_by_key(|(r, _)| *r)
        .map(|(_, o)| o.id.clone())
        .filter(|id| Some(id.as_str()) != current)
}

/// A configured agent's adapter record and limits in words (`SPEC-0348` v9.3 behaviour 59):
/// how it is connected, a headless CLI's or terminal agent's network (v9.5), the features it denies, its tool kinds when
/// restricted and its budget.
pub fn record_words(def: &ferris_idea_core::agent_host::AgentDef) -> String {
    use ferris_idea_core::agent_host::adapter::{self, Connection, Effective};
    let record = adapter::record(def);
    let effective = Effective::of(def);
    let mut parts = vec![match record.connection {
        Connection::HeadlessCli => t!("b2-agents-headless"),
        Connection::ConfinedTerminal => t!("b2-agents-terminal-agent"),
        _ => t!("b2-agents-acp"),
    }];
    if let Some(h) = def.adapter.confined() {
        parts.push(if h.hosts.is_empty() {
            t!("b2-agents-no-network")
        } else {
            t!("b2-agents-https", hosts = h.hosts.join(", "))
        });
    }
    let denied: Vec<String> = record
        .features
        .iter()
        .filter(|f| !effective.allows(**f))
        .map(|f| f.to_string().replace('_', " "))
        .collect();
    if !denied.is_empty() {
        parts.push(t!("b2-agents-without", features = denied.join(", ")));
    }
    if effective.tool_kinds.is_some() {
        let kinds = effective.kinds_words();
        parts.push(if kinds == "no tool calls" {
            kinds
        } else {
            t!("b2-agents-tools", kinds = kinds.as_str())
        });
    }
    if let Some(b) = effective.budget_micros {
        parts.push(t!("b2-agents-budget", amount = dollars(b)));
    }
    parts.join(" · ")
}

/// Millionths of a US dollar as dollars, with at least two decimals and no trailing zeros
/// beyond them.
pub(crate) fn dollars(micros: u64) -> String {
    let mut text = format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000);
    while text.ends_with('0') && text.len() > text.find('.').unwrap_or(0) + 3 {
        text.pop();
    }
    format!("${text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0348` v9.3 AK-27: a configured agent's record and limits in words.
    #[test]
    fn records_and_limits_are_words() {
        use ferris_idea_core::agent_host::adapter::{AdapterSettings, Feature};
        use ferris_idea_core::agent_host::headless::HeadlessSettings;
        let def =
            |command: &str, adapter: AdapterSettings| ferris_idea_core::agent_host::AgentDef {
                id: "a".into(),
                name: None,
                command: command.into(),
                args: vec![],
                env: vec![],
                sandbox: Default::default(),
                env_from_vault: Default::default(),
                worktree: true,
                adapter,
            };
        let headless = |hosts: &[&str]| {
            Some(HeadlessSettings {
                hosts: hosts.iter().map(|h| (*h).to_owned()).collect(),
            })
        };
        let words: Vec<String> = [
            def(
                "/bin/sh",
                AdapterSettings {
                    deny: vec![Feature::Modes, Feature::IdeTools],
                    tool_kinds: Some(vec!["read".into(), "search".into()]),
                    budget_micros: Some(5000),
                    ..Default::default()
                },
            ),
            def(
                "/bin/sh",
                AdapterSettings {
                    tool_kinds: Some(vec![]),
                    budget_micros: Some(2_500_000),
                    ..Default::default()
                },
            ),
            def("/bin/sh", AdapterSettings::default()),
            def(
                "/opt/bin/codex",
                AdapterSettings {
                    headless: headless(&["api.example.com", "auth.example.com"]),
                    ..Default::default()
                },
            ),
            def(
                "/opt/bin/claude",
                AdapterSettings {
                    headless: headless(&[]),
                    ..Default::default()
                },
            ),
            def(
                "/bin/sh",
                AdapterSettings {
                    terminal: headless(&[]),
                    ..Default::default()
                },
            ),
            def(
                "/opt/bin/agent",
                AdapterSettings {
                    terminal: headless(&["api.example.com"]),
                    ..Default::default()
                },
            ),
        ]
        .iter()
        .map(record_words)
        .collect();
        assert_eq!(
            words,
            [
                "ACP agent · without modes, ide tools · tools: read, search · budget $0.005",
                "ACP agent · no tool calls · budget $2.50",
                "ACP agent",
                "Headless CLI, runs one prompt · HTTPS to api.example.com, auth.example.com",
                "Headless CLI, runs one prompt · no network",
                "Terminal agent, in a confined terminal · no network",
                "Terminal agent, in a confined terminal · HTTPS to api.example.com",
            ]
        );
    }

    fn offers(list: &[(&str, &str)]) -> Vec<Offer> {
        list.iter()
            .map(|(id, name)| Offer {
                id: (*id).into(),
                name: (*name).into(),
                description: String::new(),
            })
            .collect()
    }

    /// `SPEC-0357` v4 AK-14: an error object with a debug suffix is shown by its message.
    #[test]
    fn an_error_object_is_shown_by_its_message() {
        let r = readable(
            r#"the agent answered the prompt with an error: {"type":"error","status":400,"error":{"type":"invalid_request_error","message":"model_not_in_accessible_catalog: gpt-x"}} Some(Other)"#,
        );
        assert_eq!(
            r.summary,
            "the agent answered the prompt with an error: model_not_in_accessible_catalog: gpt-x"
        );
        assert!(r.shortened);
        let plain = readable(r#"{"code":-32000,"message":"Authentication required"}"#);
        assert_eq!(plain.summary, "Authentication required");
        // A message that is JSON in turn is described too.
        let nested = readable(r#"failed: {"error":"{\"message\":\"quota used up\",\"code\":1}"}"#);
        assert_eq!(nested.summary, "failed: quota used up");
    }

    /// `SPEC-0357` v4 AK-14: a model list is a count with at most five names.
    #[test]
    fn a_model_list_is_summarised() {
        let r = readable(
            r#"models: {"availableModels":[{"modelId":"a"},{"modelId":"b"},{"modelId":"c"},{"modelId":"d"},{"modelId":"e"},{"modelId":"f"},{"modelId":"g"}]}"#,
        );
        assert_eq!(r.summary, "models: 7 models: a, b, c, d, e and 2 more");
        let two = readable(r#"[{"id":"small"},{"id":"large"}]"#);
        assert_eq!(two.summary, "2 models: small, large");
        let other = readable(r#"got {"a":1,"b":[1,2]} None and more"#);
        assert_eq!(other.summary, "got data from the agent (2 fields) and more");
    }

    /// Hand test 221 finding a: the options of a question keep their numbers.
    #[test]
    fn numbered_options_stay_as_written() {
        let r = readable("Which file name do you want?\n- [1] a.txt\n- [2] b.txt");
        assert_eq!(
            r.summary,
            "Which file name do you want?\n- [1] a.txt\n- [2] b.txt"
        );
        assert!(!r.shortened);
        assert_eq!(full_text("- [1] a.txt"), "- [1] a.txt");
        assert_eq!(readable("[1, 2, 3]").summary, "[1, 2, 3]");
    }

    /// `SPEC-0357` v4 AK-14: plain text stays; long text is shortened with Details.
    #[test]
    fn plain_text_stays_and_long_text_is_shortened() {
        let r = readable("echo: hello {not json} [] done");
        assert_eq!(r.summary, "echo: hello {not json} [] done");
        assert!(!r.shortened);
        let long = (0..30)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let r = readable(&long);
        assert!(r.shortened);
        assert_eq!(r.summary.lines().count(), SUMMARY_LINES);
        let wide = "x".repeat(2000);
        assert!(readable(&wide).summary.chars().count() <= SUMMARY_CHARS + 2);
    }

    /// `SPEC-0357` v4 AK-15 (IMP-0590): a new session starts in the mode that asks.
    #[test]
    fn a_new_session_starts_in_the_mode_that_asks() {
        let codex = offers(&[
            ("read-only", "Read Only"),
            ("auto", "Default"),
            ("full-access", "Full Access"),
        ]);
        assert_eq!(
            safe_start_mode(&codex, Some("full-access")).as_deref(),
            Some("auto")
        );
        assert_eq!(safe_start_mode(&codex, Some("auto")), None);
        assert_eq!(safe_start_mode(&codex, Some("read-only")), None);
        let claude = offers(&[
            ("default", "Default"),
            ("acceptEdits", "Accept Edits"),
            ("plan", "Plan Mode"),
            ("bypassPermissions", "Bypass Permissions"),
        ]);
        assert_eq!(
            safe_start_mode(&claude, Some("bypassPermissions")).as_deref(),
            Some("default")
        );
        assert_eq!(
            safe_start_mode(&claude, Some("acceptEdits")).as_deref(),
            Some("default")
        );
        assert_eq!(safe_start_mode(&claude, Some("plan")), None);
        let gemini = offers(&[
            ("default", "Default"),
            ("autoEdit", "Auto Edit"),
            ("yolo", "YOLO"),
        ]);
        assert_eq!(
            safe_start_mode(&gemini, Some("yolo")).as_deref(),
            Some("default")
        );
        let two = offers(&[("read-only", "Read Only"), ("full-access", "Full Access")]);
        assert_eq!(
            safe_start_mode(&two, Some("full-access")).as_deref(),
            Some("read-only")
        );
        let ask = offers(&[("ask", "Ask"), ("code", "Code")]);
        assert_eq!(safe_start_mode(&ask, Some("ask")), None);
        assert_eq!(safe_start_mode(&ask, Some("code")).as_deref(), Some("ask"));
        // Nothing that asks: nothing is chosen.
        let none = offers(&[("full-access", "Full Access"), ("yolo", "YOLO")]);
        assert_eq!(safe_start_mode(&none, Some("full-access")), None);
        assert_eq!(safe_start_mode(&[], None), None);
        assert!(without_questions(&codex[2]) && !without_questions(&codex[1]));
        assert!(without_questions(&claude[3]) && without_questions(&gemini[2]));
        assert!(without_questions(&offers(&[("dontAsk", "Don't ask")])[0]));
    }

    /// `SPEC-0357` v4.1 AK-16: terminal control codes are taken out of agent text; line feeds and
    /// tabs stay.
    #[test]
    fn terminal_control_codes_are_taken_out() {
        assert_eq!(
            clean("\u{1b}[31mred\u{1b}[0m and \u{1b}[1;38;5;208mbold\u{1b}[m"),
            "red and bold"
        );
        assert_eq!(clean("\u{1b}]0;title\u{7}after"), "after");
        assert_eq!(
            clean("\u{1b}]8;;https://example.org\u{1b}\\link\u{1b}]8;;\u{1b}\\"),
            "link"
        );
        assert_eq!(clean("\u{1b}(Bplain\u{1b}=x"), "plainx");
        assert_eq!(clean("\u{9b}2Kgone"), "gone");
        assert_eq!(clean("a\u{7}b\u{0}c\u{8}d\u{7f}e"), "abcde");
        assert_eq!(
            clean("one\r\ntwo\rthree\n\tfour"),
            "one\ntwo\nthree\n\tfour"
        );
        assert_eq!(
            clean("safe\u{202e}txt.exe\u{2066}x\u{2069}"),
            "safetxt.exex"
        );
        assert_eq!(clean("trailing escape \u{1b}"), "trailing escape ");
        // Masking and summarising see the cleaned text.
        let r = readable("\u{1b}[33mwarning\u{1b}[0m: {\"message\":\"x\",\"code\":1}");
        assert_eq!(r.summary, "warning: x");
        assert!(!r.full.contains('\u{1b}'));
    }

    /// `SPEC-0357` v4.1 AK-16: a log line of a Rust program is shown by its level and message.
    #[test]
    fn a_log_line_is_shown_by_level_and_message() {
        let codex = "\u{1b}[2m2026-12-01T20:15:03.123456Z\u{1b}[0m \u{1b}[31mERROR\u{1b}[0m \u{1b}[2mcodex_acp::thread\u{1b}[0m\u{1b}[2m:\u{1b}[0m turn failed: {\"error\":{\"message\":\"The 'gpt-6.2-sol' model is not supported when using Codex with a ChatGPT account.\"}}";
        let r = readable(codex);
        assert_eq!(
            r.summary,
            "Error: turn failed: The 'gpt-6.2-sol' model is not supported when using Codex with a ChatGPT account."
        );
        assert!(r.shortened);
        assert!(
            r.full.starts_with(
                "2026-12-01T20:15:03.123456Z ERROR codex_acp::thread: turn failed:\n{"
            ),
            "{}",
            r.full
        );
        assert!(r.full.contains("\n  \"error\": {\n"), "{}", r.full);
        assert!(r.more_lines > 0);
        assert_eq!(
            readable(
                "2026-12-01T20:15:03Z  WARN session_loop{thread_id=7}: codex_core::codex: slow"
            )
            .summary,
            "Warning: slow"
        );
        assert_eq!(
            readable("[2026-12-01T20:15:03Z INFO  codex_acp] listening").summary,
            "Info: listening"
        );
        assert_eq!(
            readable("DEBUG codex_acp::agent: hello").summary,
            "Debug: hello"
        );
        // Not log lines: kept as they are.
        for plain in [
            "ERROR: disk full",
            "INFO is not a target",
            "12:00 meeting",
            "[x] done",
        ] {
            let r = readable(plain);
            assert_eq!(r.summary, plain);
            assert!(!r.shortened, "{plain}");
        }
    }

    /// `SPEC-0357` v4.1 AK-17: the full text has every line, JSON laid out, and says how many
    /// lines more than the summary it has.
    #[test]
    fn the_full_text_has_every_line_and_json_laid_out() {
        let long = (0..30)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let r = readable(&long);
        assert_eq!(r.full, long);
        assert_eq!(r.more_lines, 30 - SUMMARY_LINES);
        let j = readable(r#"error: {"code":1,"message":"boom"} Some(Other)"#);
        assert_eq!(j.summary, "error: boom");
        assert_eq!(
            j.full,
            "error:\n{\n  \"code\": 1,\n  \"message\": \"boom\"\n}\nSome(Other)"
        );
        assert_eq!(j.more_lines, 5);
        let plain = readable("just words");
        assert_eq!((plain.full.as_str(), plain.more_lines), ("just words", 0));
    }

    /// `SPEC-0357` v4.1 AK-18: an error about a model the plan does not include names the model.
    #[test]
    fn a_model_outside_the_plan_is_recognised() {
        assert_eq!(
            plan_model_error(
                "The 'gpt-6.2-sol' model is not supported when using Codex with a ChatGPT account."
            )
            .as_deref(),
            Some("gpt-6.2-sol")
        );
        assert_eq!(
            plan_model_error(r#"{"error":{"message":"model_not_in_accessible_catalog: gpt-x"}}"#)
                .as_deref(),
            Some("gpt-x")
        );
        assert_eq!(
            plan_model_error(r#"{"error":{"code":"model_not_in_accessible_catalog","message":"Model \"o9\" is not available"}}"#)
                .as_deref(),
            Some("o9")
        );
        assert_eq!(
            plan_model_error("model_not_in_accessible_catalog").as_deref(),
            Some("")
        );
        assert_eq!(plan_model_error("the model answered: done"), None);
        assert_eq!(plan_model_error("Authentication required"), None);
    }
}
