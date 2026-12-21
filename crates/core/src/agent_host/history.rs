//! A hosted agent's session in the session history (`SPEC-0344` v4 behaviours 24–27): each agent
//! the host starts while the servers record sessions gets a record of its own, with a `tool_call`
//! line per tool call the agent reports finished and a `turn` line per answered prompt. Agent
//! words go through the redaction of behaviour 9; the prompt's text never goes in, only its size.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Map, json};

use crate::session_history::{
    Event, Outcome, Retention, SessionWriter, ToolCall as Call, no_mask, now_ms, recording_on,
};

/// Most cost lines from one turn's report.
pub(super) const MAX_USAGE: usize = 8;

/// The record of one hosted agent's session, from its first prompt.
#[derive(Debug)]
pub(super) struct HostedHistory {
    dir: PathBuf,
    root: PathBuf,
    client: String,
    writer: Option<SessionWriter>,
    /// The record could not be written: nothing more is recorded (behaviour 4).
    off: bool,
    /// The running turn: when its prompt left and its size in characters.
    turn: Option<(u64, u64)>,
    /// When each running tool call was first reported.
    calls: HashMap<String, u64>,
}

impl HostedHistory {
    /// The record of the hosted agent `id` of the workspace `root` in the history folder `dir`.
    pub(super) fn new(dir: PathBuf, root: PathBuf, id: &str) -> Self {
        Self {
            dir,
            root,
            client: format!("hosted agent {id}"),
            writer: None,
            off: false,
            turn: None,
            calls: HashMap::new(),
        }
    }

    /// Names what started the agent beside its id, before its record starts (behaviour 27).
    pub(super) fn label(&mut self, words: &str) {
        if self.writer.is_none() {
            self.client = format!("{}, {words}", self.client);
        }
    }

    fn record(&mut self, event: Event) {
        // Switched off, nothing is written; switched on again, the record goes on (v6 behaviour 32).
        if self.off || !recording_on(&self.dir, &self.root) {
            return;
        }
        let now = now_ms();
        if self.writer.is_none() {
            match SessionWriter::start(
                &self.dir,
                &self.root,
                &self.client,
                now,
                Retention::default(),
            ) {
                Ok(w) => self.writer = Some(w),
                Err(_) => {
                    self.off = true;
                    return;
                }
            }
        }
        if let Some(w) = self.writer.as_mut()
            && w.record(event, now).is_err()
        {
            self.off = true;
        }
    }

    /// A prompt of `chars` characters left for the agent.
    pub(super) fn prompt(&mut self, chars: usize) {
        self.turn = Some((now_ms(), chars as u64));
    }

    /// A report of a tool call: one that finished is written (behaviour 25).
    pub(super) fn tool(&mut self, call: &super::ToolCall) {
        let now = now_ms();
        let started = *self.calls.entry(call.id.clone()).or_insert(now);
        let outcome = match call.status.as_str() {
            "completed" => Outcome::Ok,
            "failed" => Outcome::Error,
            _ => return,
        };
        self.calls.remove(&call.id);
        let mut arguments = Map::new();
        arguments.insert("target".into(), json!(call.target));
        let kind = if call.kind.is_empty() {
            "other"
        } else {
            call.kind.as_str()
        };
        let line = Call::new(kind, Some(&arguments), &no_mask).finished(
            0,
            now.saturating_sub(started),
            outcome,
            None,
            &no_mask,
        );
        self.record(Event::ToolCall(line));
    }

    /// The agent's own report of the turn's use, the `ferris-idea/usage` list in the `_meta` of
    /// its answer (`SPEC-0344` v5 behaviour 29): one `cost` line per entry, at most [`MAX_USAGE`],
    /// always marked an estimate (Ferris IDEA knows no price of a hosted agent); its model cut to
    /// plain characters, a currency other than three capital letters dropped, entries that are no
    /// object skipped.
    fn costs(usage: Option<&serde_json::Value>) -> Vec<Event> {
        let Some(list) = usage.and_then(|u| u.as_array()) else {
            return Vec::new();
        };
        list.iter()
            .filter(|e| e.is_object())
            .take(MAX_USAGE)
            .map(|e| {
                let model: String = e["model"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .filter(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/')
                    })
                    .take(80)
                    .collect();
                let currency = e["currency"]
                    .as_str()
                    .filter(|c| c.len() == 3 && c.chars().all(|c| c.is_ascii_uppercase()))
                    .map(str::to_owned);
                Event::Cost {
                    model: if model.is_empty() {
                        "unknown".into()
                    } else {
                        model
                    },
                    input_tokens: e["input_tokens"].as_u64().unwrap_or(0),
                    output_tokens: e["output_tokens"].as_u64().unwrap_or(0),
                    cost_micros: e["cost_micros"].as_u64(),
                    currency,
                    estimate: true,
                    billed: e["billed"].as_bool(),
                }
            })
            .collect()
    }

    /// The turn `turn` ended with the agent's stop reason, or `error` when it answered the prompt
    /// with an error (behaviour 26), followed by the `cost` lines of the use it reported in
    /// `usage` (behaviour 29); without any, the turn's cost is unknown (v6 behaviour 30).
    pub(super) fn turn_ended(
        &mut self,
        turn: u64,
        stop_reason: &str,
        usage: Option<&serde_json::Value>,
    ) {
        let now = now_ms();
        let (started, prompt_chars) = self.turn.take().unwrap_or((now, 0));
        // A protocol word: anything else the agent sends is cut to its plain letters.
        let stop_reason: String = stop_reason
            .chars()
            .filter(|c| c.is_ascii_lowercase() || *c == '_')
            .take(40)
            .collect();
        let costs = Self::costs(usage);
        self.record(Event::Turn {
            turn,
            prompt_chars,
            duration_ms: now.saturating_sub(started),
            stop_reason,
            cost_unknown: costs.is_empty(),
        });
        for cost in costs {
            self.record(cost);
        }
    }
}
