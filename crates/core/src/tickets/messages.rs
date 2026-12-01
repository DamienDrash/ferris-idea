//! Structured messages between people and agents and the decision log (`SPEC-0360` behaviours
//! 12–18, ROADMAP M12.3): typed messages — question, answer, handoff, decision, escalation —
//! attached to a work item or to the whole project, kept as append-only JSON lines that merge with
//! `merge=union` like the event log, and the decisions among them, where a later decision
//! supersedes an earlier one instead of rewriting it.
//!
//! Message text is untrusted data for every reader: nothing here starts, assigns, moves or reviews
//! work because of what a message says.

use std::collections::BTreeSet;
use std::fmt;
use std::io::Write as _;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::team::{Action, Origin};
use super::{APPROVER, Actor, Loaded, Store, new_id, now_ms, parse_rfc3339, rfc3339};

/// The file of messages, in an item's folder or in the store's folder for the project.
pub const MESSAGES_FILE: &str = "messages.jsonl";
/// Bytes of a message's text (behaviour 15).
pub const MESSAGE_MAX: usize = 16 * 1024;
/// Bytes of a decision's reasons.
pub const WHY_MAX: usize = 4 * 1024;
/// Decisions one decision supersedes at most.
pub const SUPERSEDES_MAX: usize = 20;
/// Messages an agent posts per hour in a store at most.
pub const AGENT_MESSAGES_PER_HOUR: usize = 100;

named_enum! {
    /// What a message is (behaviour 12).
    MessageKind {
        /// Asks something.
        Question = "question",
        /// Answers a question.
        Answer = "answer",
        /// Passes work on, with a summary.
        Handoff = "handoff",
        /// Records a decision with its reasons.
        Decision = "decision",
        /// Says that work cannot go on without a person.
        Escalation = "escalation",
    }
}

/// Whom a message is for (behaviour 12).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Recipient {
    /// One person or agent.
    Actor(Actor),
    /// Everyone working on the item or the project.
    Team,
    /// The project's owners.
    Owners,
}

impl Recipient {
    /// Reads `team`, `owners`, `person:<name>` or `agent:<name>`.
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "team" => Ok(Recipient::Team),
            "owners" => Ok(Recipient::Owners),
            other => Actor::parse(other).map(Recipient::Actor).map_err(|_| {
                format!("`{other}` is neither `team`, `owners`, `person:<name>` nor `agent:<name>`")
            }),
        }
    }
}

impl fmt::Display for Recipient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Recipient::Actor(a) => a.fmt(f),
            Recipient::Team => f.write_str("team"),
            Recipient::Owners => f.write_str("owners"),
        }
    }
}

impl Serialize for Recipient {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// One message, as in a line of `messages.jsonl` (behaviour 12).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Message {
    /// UUID version 7.
    pub id: String,
    /// Seconds since the Unix epoch.
    pub time: u64,
    /// The id of its item; `None` for a message to the project. Taken from where the line lies.
    pub item: Option<String>,
    /// Who wrote it.
    pub from: Actor,
    /// The program, model and host behind the sender.
    pub origin: Option<Origin>,
    /// The kind.
    pub kind: MessageKind,
    /// Whom it is for.
    pub to: Recipient,
    /// The question an answer answers.
    pub reply_to: Option<String>,
    /// The text.
    pub text: String,
    /// A decision's reasons.
    pub why: Option<String>,
    /// The decisions a decision supersedes, sorted.
    pub supersedes: Vec<String>,
    /// `person:window` when a person confirmed it.
    pub approved_by: Option<String>,
}

impl Message {
    fn line(&self) -> String {
        let mut v = json!({
            "id": self.id,
            "time": rfc3339(self.time),
            "from": self.from.to_string(),
            "kind": self.kind,
            "to": self.to.to_string(),
            "text": self.text,
        });
        if let Some(r) = &self.reply_to {
            v["reply_to"] = json!(r);
        }
        if let Some(w) = &self.why {
            v["why"] = json!(w);
        }
        if !self.supersedes.is_empty() {
            v["supersedes"] = json!(self.supersedes);
        }
        if let Some(o) = self.origin.as_ref().and_then(Origin::to_json) {
            v["origin"] = o;
        }
        if let Some(a) = &self.approved_by {
            v["approved_by"] = json!(a);
        }
        v.to_string()
    }

    fn parse(line: &str, item: Option<&str>) -> Result<Self, String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
        let id = s("id").filter(|i| super::is_id(i)).ok_or("no valid `id`")?;
        let time = s("time")
            .and_then(|t| parse_rfc3339(&t))
            .ok_or("no valid `time`")?;
        let from = Actor::parse(&s("from").ok_or("no `from`")?)?;
        let kind = s("kind")
            .and_then(|k| MessageKind::from_name(&k))
            .ok_or("no valid `kind`")?;
        let to = Recipient::parse(&s("to").ok_or("no `to`")?)?;
        let supersedes = v
            .get("supersedes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Message {
            id,
            time,
            item: item.map(str::to_owned),
            from,
            origin: Origin::from_json(v.get("origin")),
            kind,
            to,
            reply_to: s("reply_to"),
            text: s("text").ok_or("no `text`")?,
            why: s("why"),
            supersedes,
            approved_by: s("approved_by"),
        })
    }
}

/// What a new message gets (behaviour 14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    /// The kind.
    pub kind: MessageKind,
    /// Whom it is for; the kind's default when `None`.
    pub to: Option<Recipient>,
    /// For an answer: the question's id.
    pub reply_to: Option<String>,
    /// The text.
    pub text: String,
    /// For a decision: its reasons.
    pub why: Option<String>,
    /// For a decision: the ids of the decisions it supersedes.
    pub supersedes: Vec<String>,
}

impl NewMessage {
    /// A message of `kind` with `text` and everything else default.
    pub fn new(kind: MessageKind, text: impl Into<String>) -> Self {
        NewMessage {
            kind,
            to: None,
            reply_to: None,
            text: text.into(),
            why: None,
            supersedes: Vec::new(),
        }
    }
}

/// A decision of the log with the decisions that supersede it (behaviour 17).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Decision<'a> {
    /// The decision.
    pub message: &'a Message,
    /// Ids of the decisions that supersede it, in time order.
    pub superseded_by: Vec<&'a str>,
}

impl Decision<'_> {
    /// Whether nothing supersedes it.
    pub fn current(&self) -> bool {
        self.superseded_by.is_empty()
    }
}

/// Every message of a store as read, with the problems met (behaviour 13).
#[derive(Debug, Clone, Default)]
pub struct Messages {
    /// Messages in time order (time, then id); a line twice counts once.
    pub all: Vec<Message>,
    /// Lines that could not be read.
    pub problems: Vec<String>,
}

impl Messages {
    /// The message with `id`.
    pub fn by_id(&self, id: &str) -> Option<&Message> {
        self.all.iter().find(|m| m.id == id)
    }

    /// The messages of the item `item` (an id), or of the project for `None`.
    pub fn of(&self, item: Option<&str>) -> Vec<&Message> {
        self.all
            .iter()
            .filter(|m| m.item.as_deref() == item)
            .collect()
    }

    /// The answers to `id`, in time order.
    pub fn replies(&self, id: &str) -> Vec<&Message> {
        self.all
            .iter()
            .filter(|m| m.reply_to.as_deref() == Some(id))
            .collect()
    }

    /// The questions of `item` (or the project) that nobody answered yet.
    pub fn open_questions(&self, item: Option<&str>) -> Vec<&Message> {
        self.of(item)
            .into_iter()
            .filter(|m| m.kind == MessageKind::Question && self.replies(&m.id).is_empty())
            .collect()
    }

    /// Every decision of the store in time order, each with what supersedes it (behaviour 17).
    pub fn decision_log(&self) -> Vec<Decision<'_>> {
        let decisions: Vec<&Message> = self
            .all
            .iter()
            .filter(|m| m.kind == MessageKind::Decision)
            .collect();
        decisions
            .iter()
            .map(|d| Decision {
                message: d,
                superseded_by: decisions
                    .iter()
                    .filter(|later| later.supersedes.contains(&d.id))
                    .map(|later| later.id.as_str())
                    .collect(),
            })
            .collect()
    }
}

/// A planned message and why a person must confirm it (behaviour 16).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MessagePlan {
    /// The message to append.
    pub message: Message,
    /// Why a person must confirm it; empty when nobody needs to.
    pub approval_needed: Vec<String>,
}

impl MessagePlan {
    /// Records `origin` on the message (behaviour 2).
    pub fn stamp(&mut self, origin: &Origin) {
        let o = origin.cleaned();
        self.message.origin = (!o.is_empty()).then_some(o);
    }
}

fn check_bytes(field: &str, s: &str, max: usize) -> Result<(), String> {
    if s.trim().is_empty() || s.len() > max {
        return Err(format!(
            "`{field}` has 1 byte to {} KiB of text",
            max / 1024
        ));
    }
    if s.contains('\0') {
        return Err(format!("`{field}` holds a NUL character"));
    }
    Ok(())
}

impl Store {
    fn messages_path(&self, item: Option<&str>) -> PathBuf {
        match item {
            Some(id) => self.root.join("items").join(id).join(MESSAGES_FILE),
            None => self.root.join(MESSAGES_FILE),
        }
    }

    /// Every message of the store: the project's and those of each item of `loaded`
    /// (behaviour 13).
    pub fn load_messages(&self, loaded: &Loaded) -> Messages {
        let mut out = Messages::default();
        let mut files: Vec<Option<&str>> = vec![None];
        files.extend(loaded.tickets.iter().map(|t| Some(t.item.id.as_str())));
        for item in files {
            let path = self.messages_path(item);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = match item {
                Some(id) => format!("items/{id}/{MESSAGES_FILE}"),
                None => MESSAGES_FILE.to_owned(),
            };
            for (n, line) in text
                .lines()
                .enumerate()
                .filter(|(_, l)| !l.trim().is_empty())
            {
                match Message::parse(line, item) {
                    Ok(m) => out.all.push(m),
                    Err(e) => out
                        .problems
                        .push(format!("{name} line {}: {e}; skipped", n + 1)),
                }
            }
        }
        out.all
            .sort_by(|a, b| (a.time, &a.id).cmp(&(b.time, &b.id)));
        let mut seen = BTreeSet::new();
        out.all.retain(|m| seen.insert(m.id.clone()));
        out
    }

    /// Plans a message by `actor` at `now` on the item `key`, or to the project for `None`
    /// (behaviours 12–16).
    pub fn plan_message(
        &self,
        loaded: &Loaded,
        messages: &Messages,
        key: Option<&str>,
        new: NewMessage,
        actor: &Actor,
        now: u64,
    ) -> Result<MessagePlan, String> {
        actor.check()?;
        self.require_role(actor, Action::Post)?;
        let item = match key {
            Some(k) => Some(loaded.resolve(k)?.item.id.clone()),
            None => None,
        };
        check_bytes("text", &new.text, MESSAGE_MAX)?;
        if actor.agent {
            let recent: Vec<u64> = messages
                .all
                .iter()
                .filter(|m| &m.from == actor && m.time + 3600 > now)
                .map(|m| m.time)
                .collect();
            if recent.len() >= AGENT_MESSAGES_PER_HOUR {
                let free = recent.iter().min().copied().unwrap_or(now) + 3600;
                return Err(format!(
                    "{actor} posted {} messages within the last hour, the limit is {AGENT_MESSAGES_PER_HOUR}; the next can be posted at {}",
                    recent.len(),
                    rfc3339(free)
                ));
            }
        }
        let kind = new.kind;
        if kind != MessageKind::Decision && (new.why.is_some() || !new.supersedes.is_empty()) {
            return Err("only a decision has `why` and `supersedes`".into());
        }
        if kind != MessageKind::Answer && new.reply_to.is_some() {
            return Err("only an answer has `reply_to`".into());
        }
        let mut approval_needed = Vec::new();
        let mut supersedes = BTreeSet::new();
        let to = match kind {
            MessageKind::Question => new.to.unwrap_or(Recipient::Team),
            MessageKind::Escalation => new.to.unwrap_or(Recipient::Owners),
            MessageKind::Handoff => match new.to {
                Some(Recipient::Actor(a)) => Recipient::Actor(a),
                _ => {
                    return Err("a handoff names the person or agent who takes over in `to`".into());
                }
            },
            MessageKind::Answer => {
                let q = new
                    .reply_to
                    .as_deref()
                    .ok_or("an answer names its question in `reply_to`")?;
                let q = messages
                    .by_id(q)
                    .filter(|m| m.kind == MessageKind::Question && m.item == item)
                    .ok_or_else(|| {
                        format!(
                            "`reply_to` names no question of {}: `{q}`",
                            key.map_or("the project".to_owned(), |k| format!("the item {k}"))
                        )
                    })?;
                new.to.unwrap_or_else(|| Recipient::Actor(q.from.clone()))
            }
            MessageKind::Decision => {
                let why = new.why.as_deref().ok_or("a decision needs `why`")?;
                check_bytes("why", why, WHY_MAX)?;
                if new.supersedes.len() > SUPERSEDES_MAX {
                    return Err(format!(
                        "a decision supersedes at most {SUPERSEDES_MAX} decisions"
                    ));
                }
                for id in &new.supersedes {
                    let d = messages
                        .by_id(id)
                        .filter(|m| m.kind == MessageKind::Decision)
                        .ok_or_else(|| {
                            format!("`supersedes` names no decision of the store: `{id}`")
                        })?;
                    if d.time > now {
                        return Err(format!(
                            "a decision supersedes only earlier decisions; `{id}` was written later"
                        ));
                    }
                    if actor.agent && !d.from.agent {
                        approval_needed.push(format!(
                            "superseding the decision of {} from {}",
                            d.from,
                            rfc3339(d.time)
                        ));
                    }
                    supersedes.insert(id.clone());
                }
                new.to.unwrap_or(Recipient::Team)
            }
        };
        Ok(MessagePlan {
            message: Message {
                id: new_id(now_ms()),
                time: now,
                item,
                from: actor.clone(),
                origin: None,
                kind,
                to,
                reply_to: new.reply_to,
                text: new.text,
                why: new.why,
                supersedes: supersedes.into_iter().collect(),
                approved_by: None,
            },
            approval_needed,
        })
    }

    /// Appends the message of `plan`. A plan that needs a person's confirmation is refused unless
    /// `approved`; with it, the line carries [`APPROVER`] (behaviour 16).
    pub fn apply_message(&self, plan: &MessagePlan, approved: bool) -> Result<(), String> {
        if !plan.approval_needed.is_empty() && !approved {
            return Err(format!(
                "needs a person's confirmation: {}; nothing was written",
                plan.approval_needed.join("; ")
            ));
        }
        let io = |e: std::io::Error| format!("{MESSAGES_FILE}: {e}");
        self.prepare().map_err(io)?;
        let item = plan.message.item.as_deref();
        if let Some(id) = item
            && !self.item_dir(id).join("item.toml").is_file()
        {
            return Err(format!("the item `{id}` is gone"));
        }
        let mut m = plan.message.clone();
        if approved && !plan.approval_needed.is_empty() {
            m.approved_by = Some(APPROVER.into());
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.messages_path(item))
            .map_err(io)?;
        f.write_all(format!("{}\n", m.line()).as_bytes())
            .map_err(io)
    }
}

impl<'de> Deserialize<'de> for Recipient {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Recipient::parse(&s).map_err(serde::de::Error::custom)
    }
}
