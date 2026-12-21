//! The prompt queue of a session (`SPEC-0363` behaviours 27, 49–54, 75, 76): prompts the person
//! (or an MCP client with the `agents` right) puts aside while the session's answerer is busy, in
//! an order the person can change at any time; the first item that is not being edited goes when
//! the session becomes Ready, nothing goes while the session needs the person, and after a Stop
//! the queue is paused until the person resumes it. It lives only in memory, for the session.
//!
//! Toolkit-free and without the host: [`Queue`] decides, the registry of [`super`] sends.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use super::{Inner, Registry, Status, host_status, lock};
use crate::agent_host::{AgentState, PROMPT_MAX_CHARS};

/// Most items of one queue (behaviour 54).
pub const QUEUE_MAX: usize = 20;
/// Longest text of an item: the composer's maximum, which is the host's prompt maximum.
pub const ITEM_MAX_CHARS: usize = PROMPT_MAX_CHARS;
/// Most chips of an item.
pub const CHIPS_MAX: usize = 20;
/// Longest chip label.
pub const CHIP_LABEL_MAX: usize = 300;

/// Who put an item into the queue (behaviours 54, 76).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum Origin {
    /// The person, in the window.
    Person,
    /// An MCP client, by its caller identity.
    Client(String),
}

impl Origin {
    /// "you", or "added by <client>" as the window shows it (behaviour 75).
    pub fn label(&self) -> String {
        match self {
            Origin::Person => "you".into(),
            Origin::Client(c) => format!("added by {c}"),
        }
    }
}

/// One queued prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// Unique within the session's queue; stays across moves and edits.
    pub id: u64,
    /// The prompt's text (raw: masking is the caller's when it shows it).
    pub text: String,
    /// The labels of its chips (files, selections); their content is read when the item is sent.
    pub chips: Vec<String>,
    /// Who added it.
    pub origin: Origin,
    /// The reason of a "Don't allow, tell why…" (behaviour 27).
    pub reason: bool,
    /// Being edited in the window: never sent while so (behaviour 51).
    pub editing: bool,
}

/// Where an item moves (behaviour 51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// One place up (⌥↑).
    Up,
    /// One place down (⌥↓).
    Down,
    /// To the top (⌥⇧↑).
    Top,
    /// To the bottom (⌥⇧↓).
    Bottom,
    /// To this 0-based position (a drag, or MCP `move`); beyond the end means the bottom.
    To(usize),
}

/// Why a queue is paused (behaviours 52, 53).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pause {
    /// The person (or a client) stopped the turn, or paused the queue.
    Stopped,
    /// The session ended.
    Ended,
    /// The first item could not be sent; the words say why.
    SendFailed(String),
}

/// What the queue does now, for its heading (behaviour 52).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wait {
    /// Items go one per Ready, in this order.
    InOrder,
    /// The session needs the person: nothing goes until they answer.
    NeedsYou,
    /// Paused: nothing goes until the person resumes.
    Paused(Pause),
}

/// The queue of one session.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    items: Vec<Item>,
    next_id: u64,
    paused: Option<Pause>,
    /// The last removed item and where it stood, for ⌘Z.
    removed: Option<(usize, Item)>,
    /// The session's turns at the last look, to see a turn that ended stopped.
    turns: Option<u64>,
    /// The session's status at the last look: Stop pauses once, when the session becomes
    /// Stopped, so Resume holds while it stays Stopped (hand test 221 finding b).
    last: Option<Status>,
}

/// Checks the text and chips of an item (behaviour 54): within the bounds, no control characters
/// but line breaks and tabs, not empty.
fn check(text: &str, chips: &[String]) -> Result<(), String> {
    if text.chars().count() > ITEM_MAX_CHARS {
        return Err(format!(
            "a queued message has at most {ITEM_MAX_CHARS} characters"
        ));
    }
    if text.trim().is_empty() && chips.is_empty() {
        return Err("a queued message needs text or a chip".into());
    }
    if text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(
            "a queued message holds no control characters other than line breaks and tabs".into(),
        );
    }
    if chips.len() > CHIPS_MAX {
        return Err(format!("a queued message has at most {CHIPS_MAX} chips"));
    }
    if chips.iter().any(|c| {
        c.trim().is_empty() || c.chars().count() > CHIP_LABEL_MAX || c.chars().any(char::is_control)
    }) {
        return Err(format!(
            "a chip label has 1 to {CHIP_LABEL_MAX} characters and no control characters"
        ));
    }
    Ok(())
}

impl Queue {
    /// The items in the order they go.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether it holds no item.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Why it is paused, if it is.
    pub fn paused(&self) -> Option<&Pause> {
        self.paused.as_ref()
    }

    /// The 0-based position of item `id`.
    pub fn position(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    fn at(&self, id: u64) -> Result<usize, String> {
        self.position(id)
            .ok_or_else(|| format!("no queued message {id}"))
    }

    fn insert(&mut self, at: usize, item: Item) -> Result<u64, String> {
        if self.items.len() >= QUEUE_MAX {
            return Err(format!("The queue is full ({QUEUE_MAX})"));
        }
        let id = item.id;
        self.items.insert(at.min(self.items.len()), item);
        Ok(id)
    }

    fn item(&mut self, text: &str, chips: &[String], origin: Origin, reason: bool) -> Item {
        self.next_id += 1;
        Item {
            id: self.next_id,
            text: text.to_owned(),
            chips: chips.to_vec(),
            origin,
            reason,
            editing: false,
        }
    }

    /// Puts a prompt at the end (behaviour 49); answers its id. The 21st is refused.
    pub fn add(&mut self, text: &str, chips: &[String], origin: Origin) -> Result<u64, String> {
        check(text, chips)?;
        if self.items.len() >= QUEUE_MAX {
            return Err(format!("The queue is full ({QUEUE_MAX})"));
        }
        let item = self.item(text, chips, origin, false);
        let at = self.items.len();
        self.insert(at, item)
    }

    /// Puts the person's reason of a "Don't allow, tell why…" at the head, marked as the reason
    /// (behaviour 27): it is the next prompt the agent gets.
    pub fn add_reason(&mut self, text: &str) -> Result<u64, String> {
        check(text, &[])?;
        if self.items.len() >= QUEUE_MAX {
            return Err(format!("The queue is full ({QUEUE_MAX})"));
        }
        let item = self.item(text, &[], Origin::Person, true);
        self.insert(0, item)
    }

    /// Moves item `id` (behaviour 51); answers its new 0-based position.
    pub fn move_item(&mut self, id: u64, to: Move) -> Result<usize, String> {
        let from = self.at(id)?;
        let last = self.items.len() - 1;
        let to = match to {
            Move::Up => from.saturating_sub(1),
            Move::Down => (from + 1).min(last),
            Move::Top => 0,
            Move::Bottom => last,
            Move::To(n) => n.min(last),
        };
        let item = self.items.remove(from);
        self.items.insert(to, item);
        Ok(to)
    }

    /// Whether `by` may edit item `id`: only its author (behaviours 54, 76).
    fn author(&self, id: u64, by: &Origin) -> Result<usize, String> {
        let at = self.at(id)?;
        if self.items[at].origin != *by {
            return Err(match by {
                Origin::Client(_) => format!(
                    "queued message {id} was not added by this client: an MCP client edits only the items it added itself"
                ),
                Origin::Person => format!(
                    "queued message {id} was {}: only its author edits it; you can remove it",
                    self.items[at].origin.label()
                ),
            });
        }
        Ok(at)
    }

    /// Opens item `id` for editing in the window: it is not sent until the edit ends.
    pub fn begin_edit(&mut self, id: u64, by: &Origin) -> Result<(), String> {
        let at = self.author(id, by)?;
        self.items[at].editing = true;
        Ok(())
    }

    /// Ends the edit of item `id` without a change (Escape).
    pub fn cancel_edit(&mut self, id: u64) -> Result<(), String> {
        let at = self.at(id)?;
        self.items[at].editing = false;
        Ok(())
    }

    /// Replaces the text and chips of item `id` by its author and ends its edit (Enter in the
    /// inline field, or MCP `edit`).
    pub fn edit(
        &mut self,
        id: u64,
        by: &Origin,
        text: &str,
        chips: &[String],
    ) -> Result<(), String> {
        let at = self.author(id, by)?;
        check(text, chips)?;
        let item = &mut self.items[at];
        item.text = text.to_owned();
        item.chips = chips.to_vec();
        item.editing = false;
        Ok(())
    }

    /// Removes item `id` at once (behaviour 51); ⌘Z ([`Queue::restore`]) puts it back.
    pub fn remove(&mut self, id: u64) -> Result<Item, String> {
        let at = self.at(id)?;
        let mut item = self.items.remove(at);
        item.editing = false;
        self.removed = Some((at, item.clone()));
        Ok(item)
    }

    /// Puts the last removed item back in its place; answers its 0-based position.
    pub fn restore(&mut self) -> Result<usize, String> {
        let Some((at, item)) = self.removed.take() else {
            return Err("no removed queued message to put back".into());
        };
        let at = at.min(self.items.len());
        if let Err(e) = self.insert(at, item.clone()) {
            self.removed = Some((at, item));
            return Err(e);
        }
        Ok(at)
    }

    /// Pauses the queue (behaviour 52): nothing goes until [`Queue::resume`].
    pub fn pause(&mut self, why: Pause) {
        self.paused = Some(why);
    }

    /// Resumes a paused queue; the first item goes at the next Ready.
    pub fn resume(&mut self) {
        self.paused = None;
    }

    /// One look at the session: a turn that ended stopped (`cancelled`) or a session that ended
    /// pauses the queue (behaviours 52, 53, 56).
    pub fn observe(&mut self, status: Status, turns: u64, stopped: bool, ended: bool) {
        let new_turn = self.turns.is_some_and(|t| turns > t);
        self.turns = Some(turns);
        let became_stopped = status == Status::Stopped && self.last != Some(Status::Stopped);
        self.last = Some(status);
        if ended {
            if self.paused.is_none() {
                self.paused = Some(Pause::Ended);
            }
        } else if became_stopped || (new_turn && stopped) {
            self.paused = Some(Pause::Stopped);
        }
    }

    /// What the queue does while the session is in `status`.
    pub fn wait(&self, status: Status) -> Wait {
        match (&self.paused, status.needs_you()) {
            (Some(p), _) => Wait::Paused(p.clone()),
            (None, true) => Wait::NeedsYou,
            (None, false) => Wait::InOrder,
        }
    }

    /// Takes the item that goes now: the first one not being edited, only while the session is
    /// Ready (or Stopped and resumed) and the queue not paused (behaviour 52).
    pub fn due(&mut self, status: Status) -> Option<Item> {
        if !matches!(status, Status::Ready | Status::Stopped) || self.paused.is_some() {
            return None;
        }
        let at = self.items.iter().position(|i| !i.editing)?;
        Some(self.items.remove(at))
    }

    /// Puts back an item that could not be sent, at the head; with `why`, pauses.
    pub fn put_back(&mut self, item: Item, why: Option<String>) {
        self.items.insert(0, item);
        if let Some(w) = why {
            self.paused = Some(Pause::SendFailed(w));
        }
    }

    /// The heading above the list (behaviours 50, 52), `subject` naming the session.
    pub fn heading(&self, subject: &str, status: Status) -> String {
        match self.wait(status) {
            Wait::Paused(Pause::Stopped) => "Paused after Stop".into(),
            Wait::Paused(Pause::Ended) => format!("Paused: {subject} has ended"),
            Wait::Paused(Pause::SendFailed(why)) => format!("Paused: not sent: {why}"),
            Wait::NeedsYou => format!("Waiting until you answer {subject}"),
            Wait::InOrder => format!("Queued ({}) · sends in this order", self.items.len()),
        }
    }

    /// Takes the items of `other` after its own, paused (a restart takes the queue over,
    /// behaviour 53: nothing goes without the person's word).
    pub fn take_over(&mut self, other: Queue) {
        for mut item in other.items {
            self.next_id += 1;
            item.id = self.next_id;
            item.editing = false;
            if self.items.len() < QUEUE_MAX {
                self.items.push(item);
            }
        }
        if !self.items.is_empty() {
            self.paused = Some(Pause::Stopped);
        }
    }
}

/// The prompt an item sends without a window composer: its text, then each chip as a reference
/// the agent can read itself (`@label`). The window installs a composer that reads the chips'
/// content, masked and within the budget (behaviour 52; `SPEC-0313` behaviours 6, 7).
pub fn plain_prompt(item: &Item) -> String {
    let mut text = if item.reason {
        format!(
            "I did not allow your last request. My reason: {}",
            item.text
        )
    } else {
        item.text.clone()
    };
    for c in &item.chips {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push('@');
        text.push_str(c);
    }
    text
}

/// Builds the prompt of an item of session `.0` as it goes: the window reads its chips' content,
/// masked and within the budget. Without one, [`plain_prompt`].
pub type Compose = Arc<dyn Fn(&str, &Item) -> Result<String, String> + Send + Sync>;

/// How often the registry's own pump looks at the queues.
const PUMP_EVERY: Duration = Duration::from_millis(250);

/// The refusal for a Claude Code session (behaviour 49).
pub const CLAUDE_CODE_HAS_NO_QUEUE: &str =
    "Claude Code sessions have no queue: type in Claude Code's terminal";
/// The refusal of a client's item for a chat (behaviour 75).
pub const CHAT_ONLY_FROM_THE_PERSON: &str = "a chat session queues only the person's messages: agents cannot send through the chat (SPEC-0138 behaviour 6)";

/// What a queue belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Chat,
    Agent,
}

impl Registry {
    fn queue_target(&self, id: &str) -> Result<Target, String> {
        if lock(&self.inner).chats.iter().any(|c| c.id == id) {
            return Ok(Target::Chat);
        }
        if self.host.snapshot(id).is_ok() {
            return Ok(Target::Agent);
        }
        if id.starts_with("earlier-") || self.terminals.list().iter().any(|s| s.id == id) {
            return Err(CLAUDE_CODE_HAS_NO_QUEUE.into());
        }
        Err(format!("no session {id}"))
    }

    /// Runs `f` on the queue of session `id` (made when it has none); refused for a session that
    /// has no queue.
    fn with_queue<R>(
        &self,
        id: &str,
        f: impl FnOnce(&mut Queue) -> Result<R, String>,
    ) -> Result<R, String> {
        self.queue_target(id)?;
        f(lock(&self.inner).queues.entry(id.to_owned()).or_default())
    }

    /// The queue of session `id` as it is now (the window draws it with [`Queue::heading`]).
    pub fn queue(&self, id: &str) -> Option<Queue> {
        lock(&self.inner).queues.get(id).cloned()
    }

    /// Puts a prompt at the end of session `id`'s queue (behaviours 49, 75); answers its id.
    /// Refused for Claude Code sessions, for a client's item in a chat, and when full.
    pub fn queue_add(
        &self,
        id: &str,
        text: &str,
        chips: &[String],
        origin: Origin,
    ) -> Result<u64, String> {
        if self.queue_target(id)? == Target::Chat && origin != Origin::Person {
            return Err(CHAT_ONLY_FROM_THE_PERSON.into());
        }
        self.with_queue(id, |q| q.add(text, chips, origin))
    }

    /// Puts the person's reason of "Don't allow, tell why…" at the head (behaviour 27).
    pub fn queue_reason(&self, id: &str, text: &str) -> Result<u64, String> {
        self.with_queue(id, |q| q.add_reason(text))
    }

    /// Moves an item (behaviour 51); answers its new 0-based position.
    pub fn queue_move(&self, id: &str, item: u64, to: Move) -> Result<usize, String> {
        self.with_queue(id, |q| q.move_item(item, to))
    }

    /// Opens an item for editing by `by` (its author only): it is not sent while so.
    pub fn queue_begin_edit(&self, id: &str, item: u64, by: &Origin) -> Result<(), String> {
        self.with_queue(id, |q| q.begin_edit(item, by))
    }

    /// Ends an edit without a change.
    pub fn queue_cancel_edit(&self, id: &str, item: u64) -> Result<(), String> {
        self.with_queue(id, |q| q.cancel_edit(item))
    }

    /// Replaces an item's text and chips by its author (behaviours 51, 76).
    pub fn queue_edit(
        &self,
        id: &str,
        item: u64,
        by: &Origin,
        text: &str,
        chips: &[String],
    ) -> Result<(), String> {
        self.with_queue(id, |q| q.edit(item, by, text, chips))
    }

    /// Removes an item at once; answers it.
    pub fn queue_remove(&self, id: &str, item: u64) -> Result<Item, String> {
        self.with_queue(id, |q| q.remove(item))
    }

    /// Puts the last removed item back (⌘Z); answers its 0-based position.
    pub fn queue_restore(&self, id: &str) -> Result<usize, String> {
        self.with_queue(id, Queue::restore)
    }

    /// Pauses the queue of session `id`.
    pub fn queue_pause(&self, id: &str) -> Result<(), String> {
        self.with_queue(id, |q| {
            q.pause(Pause::Stopped);
            Ok(())
        })
    }

    /// Resumes it: the first item goes now if the session is Ready, else at its next Ready;
    /// nothing goes while the session needs the person (behaviour 76).
    pub fn queue_resume(&self, id: &str) -> Result<(), String> {
        self.with_queue(id, |q| {
            q.resume();
            Ok(())
        })?;
        self.pump();
        Ok(())
    }

    /// A restarted session takes the queue of the one it replaces (behaviour 53), paused.
    pub fn queue_take_over(&self, from: &str, to: &str) -> Result<(), String> {
        self.queue_target(to)?;
        let mut inner = lock(&self.inner);
        let old = inner.queues.remove(from).unwrap_or_default();
        inner
            .queues
            .entry(to.to_owned())
            .or_default()
            .take_over(old);
        Ok(())
    }

    /// Sessions with queued messages and how many, for the close and quit questions
    /// (behaviour 53: "codex-1: 2 queued messages will not be sent").
    pub fn queued_messages(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = lock(&self.inner)
            .queues
            .iter()
            .filter(|(_, q)| !q.is_empty())
            .map(|(id, q)| (id.clone(), q.len()))
            .collect();
        out.sort();
        out
    }

    /// Stops the running turn of session `id` (Stop, ⌘F2, Escape; behaviour 56) and pauses its
    /// queue: a hosted agent gets `session/cancel`; a chat's stream is the window's to close.
    pub fn stop_turn(&self, id: &str) -> Result<(), String> {
        if self.queue_target(id)? == Target::Agent {
            self.host.cancel(id)?;
        }
        self.queue_pause(id)
    }

    /// Puts back an item the window could not send (a chat's), at the head; with `why`, pauses.
    pub fn queue_put_back(&self, id: &str, item: Item, why: Option<String>) -> Result<(), String> {
        self.with_queue(id, |q| {
            q.put_back(item, why);
            Ok(())
        })
    }

    /// Installs the window's composer of queued prompts.
    pub fn set_composer(&self, compose: Compose) {
        *lock(&self.composer) = Some(compose);
    }

    /// The chat items that go now, for the window to send as it sends its composer's text
    /// (the chat's answer is the window's); the chat is marked busy already.
    pub fn take_chat_sends(&self) -> Vec<(String, Item)> {
        std::mem::take(&mut lock(&self.inner).chat_due)
    }

    /// Sends what is due (behaviour 52): per session with a queue, a turn that ended stopped or
    /// an end pauses it; at Ready and not paused, its first item not being edited goes — to a
    /// hosted agent as its next prompt, for a chat to [`Registry::take_chat_sends`]. Runs on the
    /// window's poll and on the registry's own clock, so sessions started over MCP are served
    /// too. Answers the session and item ids sent.
    pub fn pump(&self) -> Vec<(String, u64)> {
        let _one = lock(&self.pumping);
        // A reason for Don't allow, from the window or `agent_host_respond`, goes to the head of
        // its session's queue (behaviour 27).
        self.host
            .take_reasons(|id, reason| self.queue_reason(id, reason).is_ok());
        let ids: Vec<String> = lock(&self.inner).queues.keys().cloned().collect();
        let mut sent = Vec::new();
        for id in ids {
            {
                let mut inner = lock(&self.inner);
                let Inner {
                    queues,
                    chats,
                    chat_due,
                    ..
                } = &mut *inner;
                if let Some(chat) = chats.iter_mut().find(|c| c.id == id) {
                    let status = if chat.busy {
                        Status::Working
                    } else {
                        Status::Ready
                    };
                    if let Some(item) = queues.get_mut(&id).and_then(|q| q.due(status)) {
                        chat.busy = true;
                        sent.push((id.clone(), item.id));
                        chat_due.push((id.clone(), item));
                    }
                    continue;
                }
            }
            let Ok(snap) = self.host.snapshot(&id) else {
                continue;
            };
            let (status, _) = host_status(&snap);
            let item = {
                let mut inner = lock(&self.inner);
                let Some(q) = inner.queues.get_mut(&id) else {
                    continue;
                };
                q.observe(
                    status,
                    snap.turns,
                    snap.last_stop_reason.as_deref() == Some("cancelled"),
                    snap.state.ended(),
                );
                // Stopped while the agent has not confirmed yet: nothing goes.
                let waits = matches!(snap.state, AgentState::Idle | AgentState::WaitingForInput);
                q.due(if waits { status } else { Status::Working })
            };
            let Some(item) = item else {
                continue;
            };
            let compose = lock(&self.composer).clone();
            let text = match compose {
                Some(c) => c(&id, &item),
                None => Ok(plain_prompt(&item)),
            };
            match text.and_then(|t| self.host.prompt(&id, &t)) {
                Ok(()) => sent.push((id.clone(), item.id)),
                Err(e) => {
                    if let Some(q) = lock(&self.inner).queues.get_mut(&id) {
                        q.put_back(item, Some(e));
                    }
                }
            }
        }
        sent
    }
}

/// The registry's own clock for [`Registry::pump`]: it ends with the registry.
pub(super) fn start_pump(r: &Arc<Registry>) {
    let weak = Arc::downgrade(r);
    let _ = std::thread::Builder::new()
        .name("ai-queue-pump".into())
        .spawn(move || {
            loop {
                std::thread::sleep(PUMP_EVERY);
                let Some(r) = weak.upgrade() else {
                    return;
                };
                r.pump();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(q: &Queue) -> Vec<&str> {
        q.items().iter().map(|i| i.text.as_str()).collect()
    }

    fn three() -> (Queue, [u64; 3]) {
        let mut q = Queue::default();
        let a = q.add("one", &[], Origin::Person).unwrap();
        let b = q.add("two", &["src/a.rs".into()], Origin::Person).unwrap();
        let c = q.add("three", &[], Origin::Person).unwrap();
        (q, [a, b, c])
    }

    #[test]
    fn order_and_moves() {
        let (mut q, [a, _b, c]) = three();
        assert_eq!(texts(&q), ["one", "two", "three"]);
        assert_eq!(q.move_item(c, Move::Up).unwrap(), 1);
        assert_eq!(texts(&q), ["one", "three", "two"]);
        assert_eq!(q.move_item(a, Move::Bottom).unwrap(), 2);
        assert_eq!(texts(&q), ["three", "two", "one"]);
        assert_eq!(q.move_item(a, Move::Top).unwrap(), 0);
        assert_eq!(
            q.move_item(a, Move::Up).unwrap(),
            0,
            "the top stays the top"
        );
        assert_eq!(q.move_item(a, Move::Down).unwrap(), 1);
        assert_eq!(
            q.move_item(a, Move::To(9)).unwrap(),
            2,
            "beyond the end: bottom"
        );
        assert_eq!(texts(&q), ["three", "two", "one"]);
        assert!(q.move_item(99, Move::Up).is_err());
        assert_eq!(
            q.heading("Codex", Status::Working),
            "Queued (3) · sends in this order"
        );
    }

    #[test]
    fn edit_only_by_its_author_and_never_sent_while_edited() {
        let mut q = Queue::default();
        let mine = q.add("mine", &[], Origin::Person).unwrap();
        let theirs = q.add("theirs", &[], Origin::Client("bot".into())).unwrap();
        let other = Origin::Client("other".into());
        let e = q.edit(theirs, &other, "x", &[]).unwrap_err();
        assert!(e.contains("not added by this client"), "{e}");
        assert!(
            q.edit(mine, &Origin::Client("bot".into()), "x", &[])
                .is_err()
        );
        assert!(q.begin_edit(theirs, &Origin::Person).is_err());
        q.edit(
            theirs,
            &Origin::Client("bot".into()),
            "theirs, changed",
            &[],
        )
        .unwrap();
        // An item being edited is skipped; the next one goes.
        q.begin_edit(mine, &Origin::Person).unwrap();
        let sent = q.due(Status::Ready).unwrap();
        assert_eq!(sent.text, "theirs, changed");
        assert_eq!(q.due(Status::Ready), None, "the edited item waits");
        q.edit(mine, &Origin::Person, "mine, changed", &["notes.md".into()])
            .unwrap();
        let sent = q.due(Status::Ready).unwrap();
        assert_eq!(sent.chips, ["notes.md"]);
        assert_eq!(plain_prompt(&sent), "mine, changed\n@notes.md");
    }

    #[test]
    fn waits_while_the_session_needs_you() {
        let (mut q, _) = three();
        for s in [
            Status::NeedsApproval,
            Status::NeedsInput,
            Status::SignInNeeded,
            Status::Error,
            Status::Working,
            Status::NoSignOfLife,
        ] {
            assert_eq!(q.due(s), None, "{s:?}");
        }
        assert_eq!(q.len(), 3);
        assert_eq!(q.wait(Status::NeedsApproval), Wait::NeedsYou);
        assert_eq!(
            q.heading("Codex", Status::NeedsInput),
            "Waiting until you answer Codex"
        );
        // At Ready the first goes, the rest wait for the next Ready.
        assert_eq!(q.due(Status::Ready).unwrap().text, "one");
        assert_eq!(q.len(), 2);
    }

    /// Hand test 221 finding b: a stopped turn stays Stopped; Resume holds while it does and
    /// the queue sends.
    #[test]
    fn resumed_while_stopped_sends() {
        let (mut q, _) = three();
        q.observe(Status::Working, 1, false, false);
        q.observe(Status::Stopped, 2, true, false);
        assert_eq!(q.paused(), Some(&Pause::Stopped));
        q.resume();
        q.observe(Status::Stopped, 2, true, false);
        assert_eq!(q.paused(), None, "the same Stop pauses once");
        assert_eq!(q.due(Status::Stopped).unwrap().text, "one");
        assert_eq!(q.due(Status::Working), None);
    }

    #[test]
    fn paused_after_stop_until_resumed() {
        let (mut q, _) = three();
        q.observe(Status::Working, 1, false, false);
        // The turn ended stopped: the next Ready sends nothing.
        q.observe(Status::Ready, 2, true, false);
        assert_eq!(q.paused(), Some(&Pause::Stopped));
        assert_eq!(q.due(Status::Ready), None);
        assert_eq!(q.heading("Codex", Status::Ready), "Paused after Stop");
        q.resume();
        assert_eq!(q.due(Status::Ready).unwrap().text, "one");
        // A turn that ended normally pauses nothing; the Stopped status does.
        q.observe(Status::Ready, 3, false, false);
        assert_eq!(q.paused(), None);
        q.observe(Status::Stopped, 3, false, false);
        assert_eq!(q.paused(), Some(&Pause::Stopped));
        q.resume();
        // The first look at a session whose last turn was stopped long ago pauses nothing.
        let mut fresh = Queue::default();
        fresh.observe(Status::Ready, 7, true, false);
        assert_eq!(fresh.paused(), None);
        // An ended session keeps its queue, paused.
        q.observe(Status::Done, 3, false, true);
        assert_eq!(q.heading("Codex", Status::Done), "Paused: Codex has ended");
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn a_reason_goes_first() {
        let (mut q, _) = three();
        let r = q.add_reason("the tests must stay green").unwrap();
        assert_eq!(q.position(r), Some(0));
        assert!(q.items()[0].reason);
        let sent = q.due(Status::Ready).unwrap();
        assert!(sent.reason);
        assert_eq!(sent.text, "the tests must stay green");
        assert_eq!(
            plain_prompt(&sent),
            "I did not allow your last request. My reason: the tests must stay green"
        );
    }

    #[test]
    fn remove_and_restore() {
        let (mut q, [_a, b, _c]) = three();
        let gone = q.remove(b).unwrap();
        assert_eq!(gone.text, "two");
        assert_eq!(texts(&q), ["one", "three"]);
        assert_eq!(q.restore().unwrap(), 1);
        assert_eq!(texts(&q), ["one", "two", "three"]);
        assert!(
            q.restore().is_err(),
            "only the last removed comes back, once"
        );
    }

    #[test]
    fn bounds_and_session_life() {
        let mut q = Queue::default();
        for n in 0..QUEUE_MAX {
            q.add(&format!("item {n}"), &[], Origin::Person).unwrap();
        }
        assert_eq!(
            q.add("21st", &[], Origin::Person).unwrap_err(),
            "The queue is full (20)"
        );
        assert!(
            q.add_reason("why").is_err(),
            "the bound holds for a reason too"
        );
        let mut small = Queue::default();
        assert!(small.add("", &[], Origin::Person).is_err());
        assert!(small.add("a\u{7}b", &[], Origin::Person).is_err());
        assert!(
            small
                .add(&"x".repeat(ITEM_MAX_CHARS + 1), &[], Origin::Person)
                .is_err()
        );
        assert!(small.add("", &["a.rs".into()], Origin::Person).is_ok());
        assert!(small.add("x", &["a\nb".into()], Origin::Person).is_err());
        // A restart takes the queue over, paused.
        let mut ended = Queue::default();
        ended.add("left", &[], Origin::Person).unwrap();
        ended.observe(Status::Done, 1, false, true);
        let mut next = Queue::default();
        next.take_over(ended);
        assert_eq!(texts(&next), ["left"]);
        assert_eq!(next.paused(), Some(&Pause::Stopped));
        // A failed send keeps the item at the head and pauses with why.
        let mut f = Queue::default();
        f.add("a", &[], Origin::Person).unwrap();
        let item = f.due(Status::Ready).unwrap();
        f.put_back(item, Some("the file is gone".into()));
        assert_eq!(texts(&f), ["a"]);
        assert_eq!(
            f.heading("Codex", Status::Ready),
            "Paused: not sent: the file is gone"
        );
    }

    fn registry() -> (Registry, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-ai-queue-{}-{}",
            std::process::id(),
            super::super::unix_now() as u128 * 1000 + u128::from(rand_bits())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let root = std::fs::canonicalize(&dir).unwrap();
        (Registry::new(&root), root)
    }

    fn rand_bits() -> u16 {
        use std::hash::{BuildHasher, RandomState};
        RandomState::new().hash_one(0u8) as u16
    }

    fn fake(r: &Registry, root: &std::path::Path) -> String {
        use crate::agent_host::{AgentDef, plan};
        let def = AgentDef {
            id: "fake".into(),
            name: None,
            command: "/bin/sh".into(),
            args: vec![format!(
                "{}/tests/fixtures/fake-acp-agent.sh",
                env!("CARGO_MANIFEST_DIR")
            )],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: true,
            adapter: Default::default(),
        };
        let p = plan(&def, root, |n| std::env::var_os(n)).unwrap();
        // The queue's rules are tested on every machine: where the sandbox cannot be applied,
        // the host's test seam starts the fake agent unconfined (SPEC-0347 v3.2 behaviour 14a).
        r.host().unconfined_where_no_sandbox();
        let id = r.host().start(&def, p, 4).unwrap();
        r.host()
            .wait(&id, Duration::from_secs(10), |s| {
                s.state != AgentState::Working
            })
            .unwrap();
        id
    }

    fn prompts(r: &Registry, id: &str) -> Vec<String> {
        let (_, entries, _) = r.host().read(id, 0, 500).unwrap();
        entries
            .into_iter()
            .filter(|e| e.kind == "prompt")
            .map(|e| e.text)
            .collect()
    }

    fn settle(r: &Registry, id: &str) -> crate::agent_host::AgentSnapshot {
        r.host()
            .wait(id, Duration::from_secs(10), |s| {
                s.state != crate::agent_host::AgentState::Working
            })
            .unwrap()
    }

    #[test]
    fn the_registry_sends_at_ready_and_never_while_needs_you() {
        let (r, root) = registry();
        let id = fake(&r, &root);
        // The turn waits for an approval: queued items wait too.
        r.host().prompt(&id, "needs-approval").unwrap();
        r.host()
            .wait(&id, Duration::from_secs(10), |s| {
                !s.pending_approvals.is_empty()
            })
            .unwrap();
        r.queue_add(&id, "first", &[], Origin::Person).unwrap();
        r.queue_add(&id, "second", &[], Origin::Client("bot".into()))
            .unwrap();
        assert!(r.pump().is_empty(), "nothing goes while it needs you");
        // Don't allow, tell why: the reason goes first.
        let request = r.host().snapshot(&id).unwrap().pending_approvals[0].request;
        r.host()
            .respond(
                &id,
                request,
                crate::agent_host::Choice::Option("reject".into()),
            )
            .unwrap();
        r.queue_reason(&id, "keep notes.txt as it is").unwrap();
        settle(&r, &id);
        assert_eq!(r.pump().len(), 1, "one item per Ready");
        settle(&r, &id);
        assert_eq!(r.pump().len(), 1);
        settle(&r, &id);
        assert_eq!(
            prompts(&r, &id),
            [
                "needs-approval",
                "I did not allow your last request. My reason: keep notes.txt as it is",
                "first"
            ]
        );
        assert_eq!(r.queued_messages(), [(id.clone(), 1)]);
        let s = r.sessions().into_iter().find(|s| s.id == id).unwrap();
        assert_eq!((s.queue_length, s.queue_paused), (1, false));
        // Stop pauses the queue; nothing goes until resumed.
        r.host().prompt(&id, "needs-approval").unwrap();
        r.host()
            .wait(&id, Duration::from_secs(10), |s| {
                !s.pending_approvals.is_empty()
            })
            .unwrap();
        r.stop_turn(&id).unwrap();
        settle(&r, &id);
        assert!(r.pump().is_empty(), "paused after Stop");
        assert_eq!(r.queue(&id).unwrap().paused(), Some(&Pause::Stopped));
        r.queue_resume(&id).unwrap();
        settle(&r, &id);
        assert_eq!(prompts(&r, &id).last().map(String::as_str), Some("second"));
        let _ = r.host().stop(&id);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn chats_and_claude_code_sessions() {
        let (r, root) = registry();
        let chat = r.new_chat("model-a");
        r.update_chat(&chat, "model-a", Some("hi"), true);
        assert_eq!(
            r.queue_add(&chat, "x", &[], Origin::Client("bot".into()))
                .unwrap_err(),
            CHAT_ONLY_FROM_THE_PERSON
        );
        let item = r
            .queue_add(&chat, "next question", &[], Origin::Person)
            .unwrap();
        assert!(r.pump().is_empty(), "the answer still streams");
        r.update_chat(&chat, "model-a", Some("hi"), false);
        assert_eq!(r.pump(), [(chat.clone(), item)]);
        let due = r.take_chat_sends();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].1.text, "next question");
        assert!(r.take_chat_sends().is_empty());
        assert_eq!(
            r.queue_add("earlier-abc", "x", &[], Origin::Person)
                .unwrap_err(),
            CLAUDE_CODE_HAS_NO_QUEUE
        );
        assert!(
            r.queue_add("nobody-1", "x", &[], Origin::Person)
                .unwrap_err()
                .contains("no session")
        );
        // Closing the chat discards its queue (behaviour 53).
        r.queue_add(&chat, "left over", &[], Origin::Person)
            .unwrap();
        r.close_chat(&chat);
        assert!(r.queued_messages().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
