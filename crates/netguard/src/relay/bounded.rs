//! What a request may hold under a cap (`SPEC-0386` behaviour 68j): only what its size and its longest
//! answer bound. This is a list of what is known, so a field, a kind of content or a tool that a
//! provider adds later is refused until it is on it. No refusal repeats a text of the request.

use std::cell::Cell;
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};

use super::provider::Style;

/// Most values in a request, so that reading one does not fill the memory.
const VALUES: usize = 200_000;
/// Longest beginning of a text that is kept; no known name is longer.
const TEXT: usize = 64;

/// A request's JSON with only the beginnings of its texts.
#[derive(Debug)]
pub(super) enum Node {
    Number(Option<u64>),
    Bool(bool),
    Null,
    Text(String),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
}

struct Seed<'a>(&'a Cell<usize>);

impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Node;
    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Node, D::Error> {
        let left = self.0.get().checked_sub(1);
        self.0
            .set(left.ok_or_else(|| D::Error::custom("too many values"))?);
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Node;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Node, E> {
        Ok(Node::Bool(v))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Node, E> {
        Ok(Node::Number(Some(v)))
    }
    fn visit_i64<E>(self, _: i64) -> Result<Node, E> {
        Ok(Node::Number(None))
    }
    fn visit_f64<E>(self, _: f64) -> Result<Node, E> {
        Ok(Node::Number(None))
    }
    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }
    fn visit_str<E>(self, v: &str) -> Result<Node, E> {
        Ok(Node::Text(v.chars().take(TEXT + 1).collect()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Node, A::Error> {
        let mut all = Vec::new();
        while let Some(v) = from.next_element_seed(Seed(self.0))? {
            all.push(v);
        }
        Ok(Node::List(all))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Node, A::Error> {
        let mut all = std::collections::BTreeMap::new();
        while let Some(name) = from.next_key::<String>()? {
            let value = from.next_value_seed(Seed(self.0))?;
            // Two readers could take different ones.
            if all.insert(name, value).is_some() {
                return Err(A::Error::custom("a name that stands there twice"));
            }
        }
        Ok(Node::Map(all.into_iter().collect()))
    }
}

/// Reads a request; every name stands once in its object.
pub(super) fn read(body: &[u8]) -> Option<Node> {
    let mut from = serde_json::Deserializer::from_slice(body);
    let node = Seed(&Cell::new(VALUES)).deserialize(&mut from).ok()?;
    from.end().ok().map(|()| node)
}

impl Node {
    pub fn get(&self, name: &str) -> Option<&Node> {
        let Self::Map(all) = self else { return None };
        let found = all.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v).filter(|v| !matches!(v, Self::Null))
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(Self::Text(t)) => Some(t),
            _ => None,
        }
    }

    /// Whether a field is called `name`, also one without a value.
    pub fn names(&self, name: &str) -> bool {
        matches!(self, Self::Map(all) if all.iter().any(|(n, _)| n == name))
    }

    /// The entries of the list called `name`; none when it is not there.
    fn list(&self, name: &str) -> Result<&[Node], &'static str> {
        match self.get(name) {
            None => Ok(&[]),
            Some(Self::List(all)) => Ok(all),
            Some(_) => Err(UNKNOWN),
        }
    }

    /// Refuses an object with a field that is not in `fields`.
    fn only(&self, fields: &[&str]) -> Result<(), &'static str> {
        let Self::Map(all) = self else {
            return Err(UNKNOWN);
        };
        let known = |(name, _): &(String, Node)| fields.contains(&name.as_str());
        if all.iter().all(known) {
            Ok(())
        } else {
            Err(UNKNOWN)
        }
    }
}

const UNKNOWN: &str = "a field or kind of content that this server does not know";
const TOOL: &str = "a tool that runs at the provider or that this server does not know";
const ADDRESS: &str = "a picture or document by its address or number";
const DOCUMENT: &str = "a document other than text";
const MODEL: &str = "a model that searches by itself";
const SEVERAL: &str = "several answers, or one in the background";

/// Units for a picture beyond its bytes: a small file can be a large picture.
fn picture(style: Style) -> u64 {
    if style == Style::Messages {
        5_000
    } else {
        50_000
    }
}

fn fields(style: Style) -> &'static [&'static str] {
    match style {
        Style::Messages => &[
            "model",
            "messages",
            "max_tokens",
            "system",
            "stream",
            "temperature",
            "top_p",
            "top_k",
            "stop_sequences",
            "metadata",
            "tools",
            "tool_choice",
            "thinking",
            "output_config",
            "output_format",
            "service_tier",
            "cache_control",
        ],
        Style::Responses => &[
            "model",
            "input",
            "instructions",
            "max_output_tokens",
            "stream",
            "stream_options",
            "store",
            "tools",
            "tool_choice",
            "parallel_tool_calls",
            "max_tool_calls",
            "reasoning",
            "text",
            "temperature",
            "top_p",
            "top_logprobs",
            "metadata",
            "client_metadata",
            "user",
            "safety_identifier",
            "prompt_cache_key",
            "prompt_cache_retention",
            "include",
            "truncation",
            "service_tier",
            "background",
        ],
        Style::Chat => &[
            "model",
            "messages",
            "max_tokens",
            "max_completion_tokens",
            "stream",
            "stream_options",
            "store",
            "tools",
            "tool_choice",
            "parallel_tool_calls",
            "reasoning_effort",
            "verbosity",
            "response_format",
            "temperature",
            "top_p",
            "stop",
            "seed",
            "frequency_penalty",
            "presence_penalty",
            "logit_bias",
            "logprobs",
            "top_logprobs",
            "metadata",
            "user",
            "safety_identifier",
            "prompt_cache_key",
            "prompt_cache_retention",
            "service_tier",
            "n",
        ],
    }
}

/// The units to add for what `ask` holds beyond its bytes, or what it may not hold.
pub(super) fn check(style: Style, ask: &Node) -> Result<u64, &'static str> {
    // First what has a reason of its own, then whatever else is not known.
    let one = |n: &Node| matches!(n, Node::Number(Some(1)));
    let off = |b: &Node| matches!(b, Node::Bool(false));
    if !ask.get("n").is_none_or(one) || !ask.get("background").is_none_or(off) {
        return Err(SEVERAL);
    }
    let model = ask.text("model").filter(|m| m.len() <= TEXT);
    if model.ok_or("no name of a model")?.contains("search") {
        return Err(MODEL);
    }
    for tool in ask.list("tools")? {
        self::tool(style, tool)?;
    }
    ask.only(fields(style))?;
    let mut units = 0;
    match style {
        Style::Messages => {
            content(style, ask.get("system"), &mut units)?;
            for m in ask.list("messages")? {
                m.only(&["role", "content"])?;
                content(style, m.get("content"), &mut units)?;
            }
        }
        Style::Chat => {
            for m in ask.list("messages")? {
                m.only(&[
                    "role",
                    "content",
                    "name",
                    "tool_calls",
                    "tool_call_id",
                    "refusal",
                ])?;
                content(style, m.get("content"), &mut units)?;
            }
        }
        Style::Responses => match ask.get("input") {
            None | Some(Node::Text(_)) => {}
            Some(Node::List(all)) => {
                for item in all {
                    self::item(item, &mut units)?;
                }
            }
            Some(_) => return Err(UNKNOWN),
        },
    }
    Ok(units)
}

/// Only tools that the agent runs itself.
fn tool(style: Style, tool: &Node) -> Result<(), &'static str> {
    let known: &[&str] = match (style, tool.text("type")) {
        (Style::Messages, Some("custom")) => &[],
        (Style::Messages, None) if tool.get("type").is_none() => &[],
        (Style::Responses, Some("function")) => &["parameters"],
        (Style::Responses, Some("custom")) => &["format"],
        (Style::Chat, Some("function")) => return tool.only(&["type", "function"]),
        (Style::Chat, Some("custom")) => return tool.only(&["type", "custom"]),
        _ => return Err(TOOL),
    };
    let own = ["type", "name", "description", "strict"];
    let messages = [
        "input_schema",
        "input_examples",
        "cache_control",
        "eager_input_streaming",
    ];
    let messages = if style == Style::Messages {
        &messages[..]
    } else {
        &[]
    };
    tool.only(&[&own[..], messages, known].concat())
}

/// An entry of `input`.
fn item(item: &Node, units: &mut u64) -> Result<(), &'static str> {
    let (fields, inner): (&[&str], _) = match item.text("type") {
        None if item.get("type").is_none() => (&["role", "content"], "content"),
        Some("message") => (&["role", "content", "phase"], "content"),
        Some("reasoning") => {
            return item.only(&[
                "type",
                "id",
                "status",
                "summary",
                "content",
                "encrypted_content",
            ]);
        }
        Some("function_call") => {
            return item.only(&["type", "id", "status", "call_id", "name", "arguments"]);
        }
        Some("custom_tool_call") => {
            return item.only(&["type", "id", "status", "call_id", "name", "input"]);
        }
        Some("function_call_output" | "custom_tool_call_output") => {
            (&["call_id", "output"], "output")
        }
        // By its number the provider would take in what is not in the request.
        Some("item_reference") => return Err(ADDRESS),
        _ => return Err(UNKNOWN),
    };
    item.only(&[&["type", "id", "status"], fields].concat())?;
    content(Style::Responses, item.get(inner), units)
}

/// A text, or a list of parts.
fn content(style: Style, content: Option<&Node>, units: &mut u64) -> Result<(), &'static str> {
    match content {
        None | Some(Node::Text(_)) => Ok(()),
        Some(Node::List(parts)) => parts.iter().try_for_each(|p| part(style, p, units)),
        Some(_) => Err(UNKNOWN),
    }
}

fn part(style: Style, part: &Node, units: &mut u64) -> Result<(), &'static str> {
    let inside = |url: Option<&str>| url.is_some_and(|u| u.starts_with("data:"));
    let kind = part.text("type").ok_or(UNKNOWN)?;
    match (style, kind) {
        (Style::Messages, "text") => part.only(&["type", "text", "cache_control", "citations"]),
        (Style::Messages, "thinking") => part.only(&["type", "thinking", "signature"]),
        (Style::Messages, "redacted_thinking") => part.only(&["type", "data"]),
        (Style::Messages, "tool_use") => {
            part.only(&["type", "id", "name", "input", "cache_control"])
        }
        (Style::Messages, "tool_result") => {
            part.only(&[
                "type",
                "tool_use_id",
                "content",
                "is_error",
                "cache_control",
            ])?;
            content(style, part.get("content"), units)
        }
        (Style::Messages, "image" | "document") => {
            let source = part.get("source").ok_or(UNKNOWN)?;
            match (kind, source.text("type")) {
                ("image", Some("base64")) => *units = units.saturating_add(picture(style)),
                ("document", Some("text")) => {}
                (_, Some("url" | "file")) => return Err(ADDRESS),
                ("document", _) => return Err(DOCUMENT),
                _ => return Err(UNKNOWN),
            }
            source.only(&["type", "media_type", "data"])?;
            part.only(&[
                "type",
                "source",
                "title",
                "context",
                "citations",
                "cache_control",
            ])
        }
        (Style::Responses, "input_text") => part.only(&["type", "text"]),
        (Style::Responses, "output_text") => {
            part.only(&["type", "text", "annotations", "logprobs"])
        }
        (Style::Responses | Style::Chat, "refusal") => part.only(&["type", "refusal"]),
        (Style::Responses, "input_image") if inside(part.text("image_url")) => {
            *units = units.saturating_add(picture(style));
            part.only(&["type", "image_url", "detail"])
        }
        (Style::Chat, "text") => part.only(&["type", "text"]),
        (Style::Chat, "image_url") => {
            let image = part.get("image_url").filter(|i| inside(i.text("url")));
            image.ok_or(ADDRESS)?.only(&["url", "detail"])?;
            *units = units.saturating_add(picture(style));
            part.only(&["type", "image_url"])
        }
        (Style::Responses, "input_image" | "input_file") | (Style::Chat, "file") => Err(ADDRESS),
        _ => Err(UNKNOWN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(style: Style, body: &str) -> Result<u64, &'static str> {
        check(style, &read(body.as_bytes()).ok_or("unread")?)
    }

    /// A request with `more` fields and one message that holds `part`.
    fn with(style: Style, more: &str, part: &str) -> String {
        let list = if style == Style::Responses {
            "input"
        } else {
            "messages"
        };
        format!(r#"{{"model":"m"{more},"{list}":[{{"role":"user","content":[{part}]}}]}}"#)
    }

    /// SPEC-0386 AK-30 (behaviour 68j): what agents send every day.
    #[test]
    fn what_the_size_bounds_is_let_through() {
        use Style::{Chat, Messages, Responses};
        let image =
            r#"{"type":"image","source":{"type":"base64","media_type":"image/png","data":"AA"}}"#;
        let result = format!(r#"{{"type":"tool_result","tool_use_id":"t","content":[{image}]}}"#);
        for (style, more, part, units) in [
            (
                Messages,
                r#","max_tokens":9,"stream":true,"tools":[{"name":"Read","input_schema":{"type":"url"}},{"type":"custom","name":"x"}]"#,
                r#"{"type":"text","text":"web_search"}"#,
                0,
            ),
            (
                Messages,
                "",
                r#"{"type":"tool_use","id":"t","name":"x","input":{"type":"url","url":"u"}}"#,
                0,
            ),
            (
                Messages,
                "",
                r#"{"type":"document","source":{"type":"text","media_type":"text/plain","data":"d"}}"#,
                0,
            ),
            (Messages, "", image, 5_000),
            (Messages, "", &result, 5_000),
            (
                Responses,
                r#","background":false,"tools":[{"type":"function","name":"f","parameters":{}}]"#,
                r#"{"type":"input_text","text":"t"}"#,
                0,
            ),
            (
                Responses,
                "",
                r#"{"type":"input_image","image_url":"data:image/png;base64,AA"}"#,
                50_000,
            ),
            (
                Chat,
                r#","n":1,"tools":[{"type":"function","function":{"name":"f"}}]"#,
                r#"{"type":"text","text":"t"}"#,
                0,
            ),
            (
                Chat,
                "",
                r#"{"type":"image_url","image_url":{"url":"data:image/png;base64,AA"}}"#,
                50_000,
            ),
        ] {
            let body = with(style, more, part);
            assert_eq!(asked(style, &body), Ok(units), "{body}");
        }
        let items = r#"{"model":"m","input":[{"type":"function_call","call_id":"c","name":"f","arguments":"{}"},{"type":"function_call_output","call_id":"c","output":"o"},{"type":"reasoning","summary":[],"encrypted_content":"e"}]}"#;
        assert_eq!(asked(Responses, items), Ok(0));
        assert_eq!(asked(Responses, r#"{"model":"m","input":"hello"}"#), Ok(0));
    }

    /// Behaviour 68j: what the provider would fetch or run, and whatever is not known, with a reason.
    #[test]
    fn what_nothing_bounds_is_refused() {
        use Style::{Chat, Messages, Responses};
        let text = r#"{"type":"text","text":"t"}"#;
        let deep = r#"{"type":"tool_result","tool_use_id":"t","content":[{"type":"image","source":{"type":"url","url":"u"}}]}"#;
        for (style, more, part, why) in [
            (
                Messages,
                "",
                r#"{"type":"image","source":{"type":"url","url":"https://x"}}"#,
                ADDRESS,
            ),
            (
                Messages,
                "",
                r#"{"type":"document","source":{"type":"url","url":"https://x"}}"#,
                ADDRESS,
            ),
            (
                Messages,
                "",
                r#"{"type":"document","source":{"type":"file","file_id":"f"}}"#,
                ADDRESS,
            ),
            (Messages, "", deep, ADDRESS),
            (
                Messages,
                "",
                r#"{"type":"document","source":{"type":"base64","media_type":"application/pdf","data":"AA"}}"#,
                DOCUMENT,
            ),
            (
                Messages,
                r#","tools":[{"type":"web_search_20250305","name":"web_search"}]"#,
                text,
                TOOL,
            ),
            (
                Messages,
                r#","tools":[{"type":"web_fetch_20250910","name":"f"}]"#,
                text,
                TOOL,
            ),
            (
                Messages,
                r#","tools":[{"type":"new_20300101","name":"f"}]"#,
                text,
                TOOL,
            ),
            (Messages, r#","tools":[{"type":7,"name":"f"}]"#, text, TOOL),
            (
                Messages,
                r#","tools":[{"name":"f","new":1}]"#,
                text,
                UNKNOWN,
            ),
            (Messages, r#","mcp_servers":[]"#, text, UNKNOWN),
            (Messages, r#","new":1"#, text, UNKNOWN),
            (Messages, "", r#"{"type":"new"}"#, UNKNOWN),
            (
                Messages,
                "",
                r#"{"type":"text","text":"t","new":1}"#,
                UNKNOWN,
            ),
            (
                Responses,
                r#","tools":[{"type":"web_search"}]"#,
                r#"{"type":"input_text","text":"t"}"#,
                TOOL,
            ),
            (Responses, r#","background":true"#, "", SEVERAL),
            (Responses, r#","previous_response_id":"r""#, "", UNKNOWN),
            (
                Responses,
                "",
                r#"{"type":"input_image","image_url":"https://x"}"#,
                ADDRESS,
            ),
            (
                Responses,
                "",
                r#"{"type":"input_file","file_url":"https://x"}"#,
                ADDRESS,
            ),
            (
                Chat,
                "",
                r#"{"type":"image_url","image_url":{"url":"https://x"}}"#,
                ADDRESS,
            ),
            (Chat, r#","web_search_options":{}"#, text, UNKNOWN),
            (Chat, r#","n":2"#, text, SEVERAL),
        ] {
            let body = with(style, more, part);
            assert_eq!(asked(style, &body), Err(why), "{body}");
        }
        let search = with(Chat, "", text).replace("\"m\"", "\"gpt-x-search-preview\"");
        assert_eq!(asked(Chat, &search), Err(MODEL));
        let item = r#"{"model":"m","input":[{"type":"item_reference","id":"i"}]}"#;
        assert_eq!(asked(Responses, item), Err(ADDRESS));
        // A name twice, however deep and however written, and more values than are read.
        for body in [
            with(
                Messages,
                "",
                r#"{"type":"image","source":{"type":"url","ty\u0070e":"base64"}}"#,
            ),
            with(Messages, "", &vec!["0"; VALUES].join(",")),
        ] {
            assert_eq!(asked(Messages, &body), Err("unread"));
        }
    }
}
