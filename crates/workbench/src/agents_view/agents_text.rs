//! Agent text in words and the safe start mode of the Agents tab (`SPEC-0357` v4 behaviours 29
//! and 30, IMP-0589, IMP-0590): JSON an agent hands over is summarised (an error by its message, a
//! model list by its count and names), long text is shortened, and the rest stays behind
//! Details; a new session starts in the agent's mode that asks before changes.

use ferris_idea_core::agent_host::Offer;

/// Longest summary before it is shortened (behaviour 29).
pub const SUMMARY_CHARS: usize = 800;
/// Most lines of a summary (behaviour 29).
pub const SUMMARY_LINES: usize = 12;
/// Model names a summary names (behaviour 29).
const MODEL_NAMES: usize = 5;

/// Agent text as shown: the summary, and whether Details has more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readable {
    /// What is shown.
    pub summary: String,
    /// The summary left something out; Details shows the whole text.
    pub shortened: bool,
}

/// `text` in words (behaviour 29).
pub fn readable(text: &str) -> Readable {
    let mut summary = String::new();
    let mut replaced = false;
    let mut rest = text;
    while let Some((before, value, after)) = next_json(rest) {
        summary.push_str(before);
        summary.push_str(&describe(&value));
        replaced = true;
        rest = drop_debug(after);
    }
    summary.push_str(rest);
    let summary = summary.trim().to_owned();
    let (summary, cut) = shorten(&summary);
    Readable {
        summary,
        shortened: replaced || cut,
    }
}

/// The first JSON object or array in `text` with at least one field or item, and the text
/// around it.
fn next_json(text: &str) -> Option<(&str, serde_json::Value, &str)> {
    let mut from = 0;
    while let Some(at) = text[from..].find(['{', '[']).map(|i| i + from) {
        let mut stream =
            serde_json::Deserializer::from_str(&text[at..]).into_iter::<serde_json::Value>();
        if let Some(Ok(value)) = stream.next() {
            let end = at + stream.byte_offset();
            let rich = match &value {
                serde_json::Value::Object(m) => !m.is_empty(),
                serde_json::Value::Array(a) => !a.is_empty(),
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
            format!("{n} models: {shown} and {} more", n - MODEL_NAMES)
        } else {
            format!("{n} model{}: {shown}", if n == 1 { "" } else { "s" })
        };
    }
    match v {
        serde_json::Value::Object(m) => format!("data from the agent ({} fields)", m.len()),
        serde_json::Value::Array(a) => format!("data from the agent ({} items)", a.len()),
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

/// The words of a mode: lowercase, `-` and `_` as spaces, camel case split.
fn words(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = ch.is_lowercase();
        out.extend(ch.to_lowercase());
    }
    out.replace(['-', '_'], " ").replace('\'', "")
}

/// Whether mode `o` lets the agent edit or run commands without asking (behaviour 30).
pub fn without_questions(o: &Offer) -> bool {
    let w = format!("{} {}", words(&o.id), words(&o.name));
    [
        "full access",
        "bypass",
        "yolo",
        "dont ask",
        "auto edit",
        "accept edits",
    ]
    .iter()
    .any(|k| w.contains(k))
}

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
