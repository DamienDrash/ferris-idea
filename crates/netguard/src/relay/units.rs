//! What a request may cost and what it did (`SPEC-0386` behaviour 68e), one unit for each token. Only
//! numbers and the kind of an event are read; text is skipped.

use serde::Deserialize;

use super::Refusal;
use super::bounded::{self, Node};
use super::provider::Style;

/// Charged beside a request's size and longest answer: what a provider adds by itself.
pub const ADDED: u64 = 2_000;
/// The longest answer of a request that names none.
pub const ANSWER: u64 = 32_000;
/// Longest line or whole answer read for its use; a longer one keeps the estimate.
const LONGEST: usize = 16 << 20;

/// The estimate of a request in units. A `body` that names no longest answer gets one.
pub fn estimate(style: Style, body: &mut Vec<u8>) -> Result<u64, Refusal> {
    let refused = |why: String| {
        let text = format!("ai_cap: under the organisation's cap a request {why}");
        Refusal::new(400, text)
    };
    let unread = || refused("must be JSON in which no name stands twice".into());
    let ask = bounded::read(body).ok_or_else(unread)?;
    let more = bounded::check(style, &ask).map_err(|what| {
        refused(format!(
            "cannot use {what}: its cost is not known before it is sent"
        ))
    })?;
    let own: &[&str] = match style {
        Style::Messages => &["max_tokens"],
        Style::Responses => &["max_output_tokens"],
        Style::Chat => &["max_completion_tokens", "max_tokens"],
    };
    let mut limits = own.iter().filter_map(|name| ask.get(name));
    let limit = match (limits.next(), limits.next()) {
        (Some(Node::Number(Some(n))), None) => *n,
        (None, _) => {
            // It names its model, so it is no empty object.
            let at = body.iter().position(|b| *b == b'{').ok_or_else(unread)? + 1;
            // A name with nothing in it would stand there twice.
            if own.iter().any(|name| ask.names(name)) {
                return Err(refused("names its longest answer as a number".into()));
            }
            let limit = format!("\"{}\":{ANSWER},", own[0]);
            body.splice(at..at, limit.into_bytes());
            ANSWER
        }
        _ => return Err(refused("names its longest answer once, as a number".into())),
    };
    let size = (body.len() as u64).saturating_add(more);
    Ok(size.saturating_add(limit).saturating_add(ADDED))
}

/// Use as the providers name it.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
struct Use {
    input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct Within {
    usage: Option<Use>,
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: Option<String>,
    message: Option<Within>,
    response: Option<Within>,
    usage: Option<Use>,
}

/// Reads the use out of an answer as it passes.
pub struct Reader {
    style: Style,
    stream: bool,
    line: Vec<u8>,
    lost: bool,
    seen: Use,
    ended: bool,
}

impl Reader {
    /// For an answer in `style`, as a stream of events or in one piece.
    pub fn new(style: Style, stream: bool) -> Self {
        Self {
            style,
            stream,
            line: Vec::new(),
            lost: false,
            seen: Use::default(),
            ended: false,
        }
    }

    /// Takes the next piece.
    pub fn take(&mut self, piece: &[u8]) {
        if !self.stream {
            return self.keep(piece);
        }
        for part in piece.split_inclusive(|b| *b == b'\n') {
            self.keep(part);
            if part.ends_with(b"\n") {
                let line = std::mem::take(&mut self.line);
                self.event(line.trim_ascii());
            }
        }
    }

    fn keep(&mut self, piece: &[u8]) {
        if self.line.len() + piece.len() > LONGEST {
            self.lost = true;
            self.line.clear();
        } else {
            self.line.extend_from_slice(piece);
        }
    }

    fn event(&mut self, line: &[u8]) {
        let Some(data) = line.strip_prefix(b"data:") else {
            return;
        };
        if data.trim_ascii() == b"[DONE]" {
            self.ended |= self.style == Style::Chat;
            return;
        }
        let Ok(event) = serde_json::from_slice::<Event>(data) else {
            return;
        };
        let within = [event.message, event.response].into_iter().flatten();
        let named = within.filter_map(|w| w.usage).chain(event.usage);
        named.for_each(|u| self.add(u));
        let last: &[&str] = match self.style {
            Style::Messages => &["message_stop"],
            Style::Responses => &[
                "response.completed",
                "response.incomplete",
                "response.failed",
            ],
            Style::Chat => &[],
        };
        self.ended |= event.kind.is_some_and(|k| last.contains(&k.as_str()));
    }

    /// A later event repeats and raises the numbers of an earlier one.
    fn add(&mut self, now: Use) {
        let s = &mut self.seen;
        s.input_tokens = s.input_tokens.max(now.input_tokens);
        s.cache_creation_input_tokens = s
            .cache_creation_input_tokens
            .max(now.cache_creation_input_tokens);
        s.cache_read_input_tokens = s.cache_read_input_tokens.max(now.cache_read_input_tokens);
        s.output_tokens = s.output_tokens.max(now.output_tokens);
        s.prompt_tokens = s.prompt_tokens.max(now.prompt_tokens);
        s.completion_tokens = s.completion_tokens.max(now.completion_tokens);
    }

    /// The units to charge for an answer that ended `whole` or not, whose estimate was `estimate`: the
    /// use it named, or at least the estimate when it broke off or named none.
    pub fn units(mut self, whole: bool, estimate: u64) -> u64 {
        if !self.stream {
            let line = std::mem::take(&mut self.line);
            if let Ok(Event { usage: Some(u), .. }) = serde_json::from_slice(&line) {
                self.add(u);
                self.ended = true;
            }
        }
        let s = self.seen;
        let (read, written) = (
            s.input_tokens.or(s.prompt_tokens),
            s.output_tokens.or(s.completion_tokens),
        );
        let all = [
            read,
            s.cache_creation_input_tokens,
            s.cache_read_input_tokens,
            written,
        ];
        let seen = all.iter().flatten().fold(0u64, |a, b| a.saturating_add(*b));
        if whole && self.ended && !self.lost && read.is_some() && written.is_some() {
            seen
        } else {
            seen.max(estimate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0386 AK-30 (behaviour 68e): what the estimate cannot hold is refused.
    #[test]
    fn an_estimate_covers_the_request_and_its_longest_answer() {
        let ask = |style, body: &str| {
            let mut sent = body.as_bytes().to_vec();
            let units = estimate(style, &mut sent).map_err(|e| e.text)?;
            Ok::<_, String>((units, String::from_utf8(sent).unwrap()))
        };
        let body = r#"{"model":"m","max_tokens":500,"messages":[]}"#;
        let same = (body.len() as u64 + 500 + ADDED, body.to_owned());
        assert_eq!(ask(Style::Messages, body), Ok(same));
        let (units, sent) = ask(Style::Responses, r#" {"model":"m"}"#).unwrap();
        assert_eq!(sent, r#" {"max_output_tokens":32000,"model":"m"}"#);
        assert_eq!(units, sent.len() as u64 + ANSWER + ADDED);
        assert_eq!(
            ask(
                Style::Chat,
                r#"{"model":"m","max_tokens":18446744073709551615}"#
            )
            .unwrap()
            .0,
            u64::MAX
        );
        for bad in [
            r#"{"model":"m","max_tokens":1,"max_tokens":90000}"#,
            r#"{"model":"m","max_tokens":1,"max\u005ftokens":90000}"#,
            r#"{"model":"m","max_tokens":1,"max_completion_tokens":90000}"#,
            r#"{"model":"m","max_output_tokens":1}"#,
            r#"{"model":"m","max_tokens":-1}"#,
            r#"{"model":"m","max_tokens":1.5}"#,
            r#"{"model":"m","max_tokens":1,"n":100}"#,
            r#"{"model":"m","max_tokens":1,"background":true}"#,
            r#"{"model":"m","max_tokens":1,"previous_response_id":"r"}"#,
            r#"{"model":"m","max_tokens":1,"mcp_servers":[]}"#,
            r#"{"model":"m","max_tokens":null}"#,
            "{}",
            "[]",
            "",
            "not json",
        ] {
            assert!(ask(Style::Chat, bad).is_err(), "{bad}");
        }
    }

    fn units(style: Style, stream: bool, text: &str, whole: bool) -> u64 {
        // Every size of piece gives the same.
        let all = [1, 7, text.len().max(1)].map(|size| {
            let mut reader = Reader::new(style, stream);
            text.as_bytes().chunks(size).for_each(|p| reader.take(p));
            reader.units(whole, 1000)
        });
        assert!(all.iter().all(|u| *u == all[0]), "{all:?}");
        all[0]
    }

    /// Behaviour 68e: the use a whole answer names, else no less than the estimate.
    #[test]
    fn a_broken_answer_keeps_the_estimate() {
        let begin = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":10,\"cache_read_input_tokens\":30,\"output_tokens\":1}}}\n\n";
        let text = "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"\\\"type\\\":\\\"message_stop\\\"\"}}\n\n";
        let end = "data: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":7}}\r\n\r\ndata: {\"type\":\"message_stop\"}\n\n";
        let all = format!("{begin}{text}{end}");
        assert_eq!(units(Style::Messages, true, &all, true), 47);
        assert_eq!(units(Style::Messages, true, &all, false), 1000);
        assert_eq!(
            units(Style::Messages, true, &format!("{begin}{text}"), true),
            1000
        );
        let large = begin.replace("30", "3000");
        assert_eq!(units(Style::Messages, true, &large, false), 3011);

        let whole = r#"{"type":"message","usage":{"input_tokens":2000,"output_tokens":5}}"#;
        assert_eq!(units(Style::Messages, false, whole, true), 2005);
        assert_eq!(units(Style::Messages, false, &whole[..40], true), 1000);
        assert_eq!(units(Style::Messages, false, "{}", true), 1000);

        let done = "data: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"input_tokens\":3,\"output_tokens\":4,\"total_tokens\":7}}}\n\n";
        assert_eq!(units(Style::Responses, true, done, true), 7);
        let chat = "data: {\"choices\":[],\"usage\":null}\n\ndata: {\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4}}\n\ndata: [DONE]\n\n";
        assert_eq!(units(Style::Chat, true, chat, true), 7);
        assert_eq!(units(Style::Chat, true, "data: [DONE]\n\n", true), 1000);
    }
}
