//! The agent inbox (`SPEC-0363` behaviours 59–66): across sessions and tickets, everything agents
//! need from the person or hand to the person, in five groups — Decide now, Messages to you, To
//! review, Assigned to you by an agent, Decisions by agents — with the person's seen and dismissed
//! marks kept in the project's `.ferris-idea/` folder.
//!
//! Sources: the sessions of [`crate::ai_sessions`], open confirmations the window waits for, and
//! the ticket store of [`crate::tickets`] with its messages and decisions (`SPEC-0360`). The inbox
//! never writes to the ticket store and never decides anything: a Decide now item leaves only when
//! it is decided in its session's dock, and cannot be dismissed here. Agent and ticket text is
//! untrusted: it is put into one line, control codes out, secrets masked by the caller's
//! [`Say::mask`], and never followed.
//!
//! Toolkit-free and blocking: [`collect`] reads files, so the window calls it off the UI thread.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai_sessions::{Kind, Say, Session};
use crate::tickets::messages::{MessageKind, Messages, Recipient};
use crate::tickets::team::{Role, Team};
use crate::tickets::{Actor, Event, Loaded, State, Store, Ticket};

/// The marks file in the project's `.ferris-idea/` folder (listed in the generated ignore file).
pub const MARKS_FILE: &str = "inbox-marks.json";
/// Days a dismissed item stays restorable in the Dismissed section (behaviour 65).
pub const DISMISSED_DAYS: u64 = 7;
/// Seconds between two reads while the inbox is shown (behaviour 60).
pub const READ_EVERY: u64 = 5;
const DAY: u64 = 86_400;
/// The format of the marks file.
const MARKS_FORMAT: i64 = 1;

/// The groups of the inbox, in their order (behaviour 60).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Sessions that need the person and confirmations waiting: oldest first, never dismissed.
    DecideNow,
    /// Open questions, escalations and handoffs to the person.
    MessagesToYou,
    /// Finished turns not seen; items waiting for the person's review.
    ToReview,
    /// Items an agent assigned to the person, until opened.
    AssignedToYou,
    /// Current decisions written by agents, until opened.
    DecisionsByAgents,
}

impl Group {
    /// Every group in its order.
    pub const ALL: [Group; 5] = [
        Group::DecideNow,
        Group::MessagesToYou,
        Group::ToReview,
        Group::AssignedToYou,
        Group::DecisionsByAgents,
    ];

    /// The group's title.
    pub fn title(self) -> &'static str {
        match self {
            Group::DecideNow => "Decide now",
            Group::MessagesToYou => "Messages to you",
            Group::ToReview => "To review",
            Group::AssignedToYou => "Assigned to you by an agent",
            Group::DecisionsByAgents => "Decisions by agents",
        }
    }

    /// The name over MCP.
    pub fn name(self) -> &'static str {
        match self {
            Group::DecideNow => "decide_now",
            Group::MessagesToYou => "messages_to_you",
            Group::ToReview => "to_review",
            Group::AssignedToYou => "assigned_to_you",
            Group::DecisionsByAgents => "decisions_by_agents",
        }
    }

    /// Whether the person may dismiss an item of the group (behaviour 65).
    pub fn dismissable(self) -> bool {
        self != Group::DecideNow
    }
}

/// What opening an item shows (behaviour 61).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// A session in the AI Chat window, focus on its dock.
    Session {
        /// The session's id.
        id: String,
    },
    /// A finished turn of a session in the diff viewer.
    Turn {
        /// The session's id.
        session: String,
        /// The turn's number.
        turn: u64,
    },
    /// A message in the Tickets window: on its item, or the project's messages.
    Message {
        /// The message's id.
        id: String,
        /// The key of its item; `None` for a message to the project.
        item: Option<String>,
    },
    /// A work item selected in the Tickets window.
    Item {
        /// Its key.
        key: String,
    },
}

impl Target {
    /// What a row names as its target: a session's id or a ticket key ("project" for a message
    /// to the whole project).
    pub fn label(&self) -> String {
        match self {
            Target::Session { id } | Target::Turn { session: id, .. } => id.clone(),
            Target::Message { item, .. } => item.clone().unwrap_or_else(|| "project".into()),
            Target::Item { key } => key.clone(),
        }
    }
}

/// A confirmation an agent's MCP call waits for in this window (behaviour 60; SPEC-0352
/// behaviour 19, SPEC-0360 behaviour 16), as the window knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// Stable while it waits.
    pub id: String,
    /// The agent's name (raw words).
    pub who: String,
    /// What it asks for (raw words).
    pub what: String,
    /// Since when (Unix seconds).
    pub since: u64,
    /// The session or ticket it is about.
    pub target: Target,
}

/// One row of the inbox (behaviour 61).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// Stable id: `session:<id>`, `confirm:<id>`, `message:<id>`, `turn:<session>:<n>`,
    /// `review:<item id>:<event id>`, `assigned:<item id>:<event id>`, `decision:<id>`.
    pub id: String,
    /// Its group.
    pub group: Group,
    /// `session`, `confirmation`, `question`, `escalation`, `handoff`, `turn`, `review`,
    /// `assigned` or `decision`.
    pub source: &'static str,
    /// The icon of the source: a session's status icon, else the source's own.
    pub icon: &'static str,
    /// Who: the agent's or the sender's name, masked.
    pub who: String,
    /// The role the team names for that identity, when it names one.
    pub role: Option<String>,
    /// What, in one sentence, masked.
    pub sentence: String,
    /// Since when (Unix seconds).
    pub since: u64,
    /// What opening it shows.
    pub target: Target,
    /// The person opened it.
    pub seen: bool,
}

/// The inbox as built (behaviour 60).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Inbox {
    /// The groups in their order, with their items; empty groups are left out.
    pub groups: Vec<(Group, Vec<Item>)>,
    /// Items the person dismissed in the last [`DISMISSED_DAYS`] days, newest dismissal first.
    pub dismissed: Vec<Item>,
    /// What could not be read.
    pub problems: Vec<String>,
}

impl Inbox {
    /// The number of open items (`N` of "Open inbox (N)", the cockpit's `inbox_open`).
    pub fn open_count(&self) -> usize {
        self.groups.iter().map(|(_, items)| items.len()).sum()
    }

    /// The item with `id`, open or dismissed.
    pub fn find(&self, id: &str) -> Option<&Item> {
        self.groups
            .iter()
            .flat_map(|(_, items)| items)
            .chain(&self.dismissed)
            .find(|i| i.id == id)
    }

    /// The items of `group`.
    pub fn group(&self, group: Group) -> &[Item] {
        self.groups
            .iter()
            .find(|(g, _)| *g == group)
            .map_or(&[], |(_, items)| items.as_slice())
    }
}

/// The ticket store as the inbox reads it.
pub struct StoreView<'a> {
    /// The store, for roles and the review gate.
    pub store: &'a Store,
    /// Its items.
    pub loaded: &'a Loaded,
    /// Its messages.
    pub messages: &'a Messages,
    /// Its team.
    pub team: &'a Team,
}

/// What the inbox is built from.
pub struct Sources<'a> {
    /// The sessions of the workspace.
    pub sessions: &'a [Session],
    /// The ticket key each session works on, by session id (behaviour 63).
    pub tickets: &'a HashMap<String, String>,
    /// Confirmations the window waits for.
    pub waiting: &'a [Waiting],
    /// The ticket store, when there is one.
    pub store: Option<StoreView<'a>>,
    /// The person (`SPEC-0352` behaviour 38).
    pub person: &'a Actor,
}

/// The person's seen and dismissed marks (behaviour 65), local state of this user on this
/// machine; they never change the ticket store.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    /// The file's format.
    #[serde(default)]
    pub format: i64,
    /// Items opened, by id, with the time.
    #[serde(default)]
    pub seen: BTreeMap<String, u64>,
    /// Items dismissed, by id, with the time.
    #[serde(default)]
    pub dismissed: BTreeMap<String, u64>,
}

/// The person working in the window: `person:<login name>`, else `person:me` (`SPEC-0352`
/// behaviour 38).
pub fn person() -> Actor {
    ["USER", "USERNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok())
        .and_then(|n| Actor::parse(&format!("person:{n}")).ok())
        .unwrap_or_else(|| Actor::person("me"))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A work item's words in a row: its key, title (masked) and state.
fn item_words(t: &Ticket, say: &Say) -> String {
    format!("{} {} · {}", t.key, say.words(&t.item.title), t.item.state)
}

/// What a row says, before its marks and role.
struct Row {
    id: String,
    group: Group,
    source: &'static str,
    icon: &'static str,
    who: String,
    sentence: String,
    since: u64,
    target: Target,
}

impl Row {
    fn item(self, role: Option<String>) -> Item {
        Item {
            id: self.id,
            group: self.group,
            source: self.source,
            icon: self.icon,
            who: self.who,
            role,
            sentence: self.sentence,
            since: self.since,
            target: self.target,
            seen: false,
        }
    }
}

/// The inbox from `src` with the person's `marks` at `say.now` (behaviours 60–62, 65).
pub fn build(src: &Sources, marks: &Marks, say: &Say) -> Inbox {
    let mut items: Vec<Item> = Vec::new();
    // Decide now: sessions that need the person, and confirmations that wait.
    for s in src.sessions {
        if s.needs_you && s.kind != Kind::ClaudeCodeEarlier {
            let mut sentence = s.sentence(say);
            if let Some(key) = src.tickets.get(&s.id) {
                sentence = format!("{sentence} · {key}");
            }
            items.push(
                Row {
                    id: format!("session:{}", s.id),
                    group: Group::DecideNow,
                    source: "session",
                    icon: s.status.icon(),
                    who: say.words(&s.name),
                    sentence,
                    since: s.since,
                    target: Target::Session { id: s.id.clone() },
                }
                .item(None),
            );
        }
    }
    for w in src.waiting {
        items.push(
            Row {
                id: format!("confirm:{}", w.id),
                group: Group::DecideNow,
                source: "confirmation",
                icon: "ai-needs-approval",
                who: say.words(&w.who),
                sentence: format!(
                    "{} waits for your confirmation: {}",
                    say.words(&w.who),
                    say.words(&w.what)
                ),
                since: w.since,
                target: w.target.clone(),
            }
            .item(None),
        );
    }
    // To review: finished turns of agent sessions the person has not seen.
    for s in src.sessions {
        if s.unseen
            && !s.needs_you
            && matches!(s.kind, Kind::Agent | Kind::ClaudePlan | Kind::ClaudeCode)
        {
            let mut sentence = s.sentence(say);
            if let Some(key) = src.tickets.get(&s.id) {
                sentence = format!("{sentence} · {key}");
            }
            items.push(
                Row {
                    id: format!("turn:{}:{}", s.id, s.turns),
                    group: Group::ToReview,
                    source: "turn",
                    icon: s.status.icon(),
                    who: say.words(&s.name),
                    sentence,
                    since: s.since,
                    target: Target::Turn {
                        session: s.id.clone(),
                        turn: s.turns,
                    },
                }
                .item(None),
            );
        }
    }
    let mut problems = Vec::new();
    if let Some(store) = &src.store {
        store_items(store, src.person, say, &mut items);
        problems.extend(store.loaded.problems.iter().cloned());
        problems.extend(store.messages.problems.iter().cloned());
    }
    for i in &mut items {
        i.seen = marks.seen.contains_key(&i.id);
    }
    // A handoff, an assignment, a turn and a decision leave once opened (behaviours 60, 62).
    items.retain(|i| !(i.seen && matches!(i.source, "handoff" | "assigned" | "decision" | "turn")));
    let mut dismissed = Vec::new();
    let mut open = Vec::new();
    for i in items {
        match marks.dismissed.get(&i.id) {
            Some(&at) if i.group.dismissable() => {
                if say.now.saturating_sub(at) < DISMISSED_DAYS * DAY {
                    dismissed.push((at, i));
                }
            }
            _ => open.push(i),
        }
    }
    dismissed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    let groups = Group::ALL
        .iter()
        .filter_map(|&g| {
            let mut of: Vec<Item> = open.iter().filter(|i| i.group == g).cloned().collect();
            if g == Group::DecideNow {
                of.sort_by(|a, b| a.since.cmp(&b.since).then(a.id.cmp(&b.id)));
            } else {
                of.sort_by(|a, b| b.since.cmp(&a.since).then(a.id.cmp(&b.id)));
            }
            (!of.is_empty()).then_some((g, of))
        })
        .collect();
    Inbox {
        groups,
        dismissed: dismissed.into_iter().map(|(_, i)| i).collect(),
        problems,
    }
}

/// The items of the ticket store: messages to the person, items to review, items assigned by an
/// agent, decisions by agents.
fn store_items(v: &StoreView, person: &Actor, say: &Say, out: &mut Vec<Item>) {
    let role_of = |a: &Actor| v.team.roles.get(a).map(|r| r.name().to_owned());
    let owner = v.store.role_of(v.team, person).role == Role::Owner;
    let by_id = |id: &str| v.loaded.tickets.iter().find(|t| t.item.id == id);
    let key_of = |id: &str| by_id(id).map(|t| t.key.clone());
    let me = person.to_string();
    for m in &v.messages.all {
        let to_person = match &m.to {
            Recipient::Actor(a) => a == person,
            Recipient::Owners => owner,
            Recipient::Team => false,
        };
        if !to_person || m.from == *person {
            continue;
        }
        let open = match m.kind {
            MessageKind::Question => v.messages.replies(&m.id).is_empty(),
            MessageKind::Escalation => {
                let answered = v.messages.replies(&m.id).iter().any(|r| r.from == *person);
                let moved = m.item.as_deref().and_then(by_id).is_some_and(|t| {
                    t.events
                        .iter()
                        .any(|e| e.field == "state" && e.time >= m.time && e.actor == me)
                });
                !answered && !moved
            }
            MessageKind::Handoff => true,
            MessageKind::Answer | MessageKind::Decision => false,
        };
        if !open {
            continue;
        }
        out.push(
            Row {
                id: format!("message:{}", m.id),
                group: Group::MessagesToYou,
                source: m.kind.name(),
                icon: match m.kind {
                    MessageKind::Escalation => "ai-error",
                    MessageKind::Handoff => "ai-done",
                    _ => "ai-needs-input",
                },
                who: say.words(&m.from.name),
                sentence: format!("{}: {}", kind_word(m.kind), say.words(&m.text)),
                since: m.time,
                target: Target::Message {
                    id: m.id.clone(),
                    item: m.item.as_deref().and_then(key_of),
                },
            }
            .item(role_of(&m.from)),
        );
    }
    for t in &v.loaded.tickets {
        // Waiting for the person's review under the gate (SPEC-0360 behaviour 11).
        if t.item.state == State::InReview
            && v.team.policy.review_before_done
            && v.store.review_gate(v.team, t).is_err()
            && v.store.review_disqualified(v.team, t, person).is_none()
            && let Some(moved) = t
                .events
                .iter()
                .rev()
                .find(|e| e.field == "state" && e.new.as_str() == Some(State::InReview.name()))
        {
            let who = Actor::parse(&moved.actor).ok();
            out.push(
                Row {
                    id: format!("review:{}:{}", t.item.id, event_key(moved)),
                    group: Group::ToReview,
                    source: "review",
                    icon: "ai-needs-approval",
                    who: who
                        .as_ref()
                        .map_or_else(|| say.words(&moved.actor), |a| say.words(&a.name)),
                    sentence: format!("{} waits for your review", item_words(t, say)),
                    since: moved.time,
                    target: Target::Item { key: t.key.clone() },
                }
                .item(who.as_ref().and_then(role_of)),
            );
        }
        // Assigned to the person by an agent, until opened.
        if t.item.assignee.as_ref() == Some(person)
            && t.item.state.is_open()
            && let Some(e) = t.events.iter().rev().find(|e| e.field == "assignee")
            && let Ok(by) = Actor::parse(&e.actor)
            && by.agent
        {
            out.push(
                Row {
                    id: format!("assigned:{}:{}", t.item.id, event_key(e)),
                    group: Group::AssignedToYou,
                    source: "assigned",
                    icon: "ai-ready",
                    who: say.words(&by.name),
                    sentence: format!(
                        "{} assigned you {}",
                        say.words(&by.name),
                        item_words(t, say)
                    ),
                    since: e.time,
                    target: Target::Item { key: t.key.clone() },
                }
                .item(role_of(&by)),
            );
        }
    }
    // Current decisions by agents; one that supersedes a person's only once confirmed.
    for d in v.messages.decision_log() {
        let m = d.message;
        if !d.current() || !m.from.agent {
            continue;
        }
        let over_person = m
            .supersedes
            .iter()
            .any(|id| v.messages.by_id(id).is_some_and(|e| !e.from.agent));
        if over_person && m.approved_by.is_none() {
            continue;
        }
        out.push(
            Row {
                id: format!("decision:{}", m.id),
                group: Group::DecisionsByAgents,
                source: "decision",
                icon: "ai-done",
                who: say.words(&m.from.name),
                sentence: format!("Decision: {}", say.words(&m.text)),
                since: m.time,
                target: Target::Message {
                    id: m.id.clone(),
                    item: m.item.as_deref().and_then(key_of),
                },
            }
            .item(role_of(&m.from)),
        );
    }
}

fn event_key(e: &Event) -> String {
    if e.id.is_empty() {
        e.time.to_string()
    } else {
        e.id.clone()
    }
}

fn kind_word(k: MessageKind) -> &'static str {
    match k {
        MessageKind::Question => "Question",
        MessageKind::Answer => "Answer",
        MessageKind::Handoff => "Handoff",
        MessageKind::Decision => "Decision",
        MessageKind::Escalation => "Escalation",
    }
}

// ---------------------------------------------------------------------------------------------
// Marks (behaviour 65)
// ---------------------------------------------------------------------------------------------

/// The marks file of the workspace at `root`.
pub fn marks_file(root: &Path) -> PathBuf {
    root.join(".ferris-idea").join(MARKS_FILE)
}

/// The person's marks; empty when there are none or they cannot be read.
pub fn load_marks(root: &Path) -> Marks {
    std::fs::read_to_string(marks_file(root))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Reads, changes and writes the marks of `root`, one writer at a time in this process (the
/// window and its MCP server); the generated ignore file is made sure of first (`SPEC-0069`
/// behaviour 3a).
fn change_marks<T>(
    root: &Path,
    f: impl FnOnce(&mut Marks) -> Result<T, String>,
) -> Result<T, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let mut marks = load_marks(root);
    let out = f(&mut marks)?;
    marks.format = MARKS_FORMAT;
    if !crate::local_state::refresh_local_state_ignore(root) {
        return Err(format!(
            "{} cannot be created; the mark is not kept",
            root.join(".ferris-idea").display()
        ));
    }
    let text = serde_json::to_string_pretty(&marks).map_err(|e| e.to_string())?;
    let file = marks_file(root);
    crate::lifecycle::write_atomic(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(out)
}

/// The person opens `id` of `inbox` at `now`: it is marked seen (a Decide now item is not; it
/// leaves only when decided) and its target answered (behaviours 61, 62).
pub fn open(root: &Path, inbox: &Inbox, id: &str, now: u64) -> Result<Target, String> {
    let item = inbox
        .find(id)
        .ok_or_else(|| format!("no inbox item `{id}`"))?;
    if item.group.dismissable() {
        change_marks(root, |m| {
            m.seen.insert(id.to_owned(), now);
            Ok(())
        })?;
    }
    Ok(item.target.clone())
}

/// Dismisses `id` of `inbox` at `now` (behaviour 65): only items outside Decide now. A session
/// in Error is dismissed only by the person in the AI Chat window (behaviour 12).
pub fn dismiss(root: &Path, inbox: &Inbox, id: &str, now: u64) -> Result<(), String> {
    let item = inbox
        .find(id)
        .ok_or_else(|| format!("no inbox item `{id}`"))?;
    if !item.group.dismissable() {
        return Err(format!(
            "`{id}` is in Decide now: it leaves only when it is decided, answered or resolved in its session (an Error only by the person in the AI Chat window); it cannot be dismissed"
        ));
    }
    change_marks(root, |m| {
        m.dismissed.insert(id.to_owned(), now);
        Ok(())
    })
}

/// Brings a dismissed item back (behaviour 65).
pub fn restore(root: &Path, id: &str) -> Result<(), String> {
    change_marks(root, |m| {
        m.dismissed
            .remove(id)
            .map(|_| ())
            .ok_or_else(|| format!("`{id}` is not dismissed"))
    })
}

/// Drops the marks of items no longer in `inbox` (dismissed ones once past their days); writes
/// only when something is dropped. `inbox` must come from a complete read of the sources.
pub fn prune_marks(root: &Path, inbox: &Inbox, now: u64) {
    let live = |id: &str| inbox.find(id).is_some();
    let fresh = |at: u64| now.saturating_sub(at) < DISMISSED_DAYS * DAY;
    let marks = load_marks(root);
    if marks.seen.keys().all(|id| live(id))
        && marks
            .dismissed
            .iter()
            .all(|(id, &at)| live(id) || fresh(at))
    {
        return;
    }
    let _ = change_marks(root, |m| {
        m.seen.retain(|id, _| live(id));
        m.dismissed.retain(|id, at| live(id) || fresh(*at));
        Ok(())
    });
}

// ---------------------------------------------------------------------------------------------
// Sessions on tickets (behaviour 63) and the window's open requests
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Shared {
    tickets: HashMap<String, String>,
    opens: VecDeque<Target>,
}

fn shared_state<T>(root: &Path, f: impl FnOnce(&mut Shared) -> T) -> T {
    static ALL: std::sync::LazyLock<Mutex<HashMap<PathBuf, Shared>>> =
        std::sync::LazyLock::new(Mutex::default);
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    f(lock(&ALL).entry(root).or_default())
}

/// Session `id` of the workspace at `root` works on the item `key` (behaviour 63). Kept for the
/// process, like the sessions.
pub fn link_ticket(root: &Path, id: &str, key: &str) {
    shared_state(root, |s| s.tickets.insert(id.to_owned(), key.to_owned()));
}

/// The ticket key of each session of the workspace that works on one.
pub fn ticket_links(root: &Path) -> HashMap<String, String> {
    shared_state(root, |s| s.tickets.clone())
}

/// Asks the window to show `target` (MCP `ai_inbox` `open`); a session is shown through
/// [`crate::ai_sessions::Registry::request`] instead.
pub fn request_open(root: &Path, target: Target) {
    shared_state(root, |s| s.opens.push_back(target));
}

/// The targets asked for since the last call, oldest first.
pub fn take_opens(root: &Path) -> Vec<Target> {
    shared_state(root, |s| s.opens.drain(..).collect())
}

/// The inbox of the workspace at `root`: its sessions, `waiting` confirmations and the ticket
/// store chosen beside `grant_file` (behaviour 60). Blocking: it reads the store.
pub fn collect(
    root: &Path,
    grant_file: Option<&Path>,
    sessions: &[Session],
    waiting: &[Waiting],
    person: &Actor,
    say: &Say,
) -> Inbox {
    let tickets = ticket_links(root);
    let mut problems = Vec::new();
    let store = grant_file.map(|g| {
        let (store, problem) = crate::tickets::workspace_store(g, root);
        problems.extend(problem);
        store
    });
    let loaded = store.as_ref().map(Store::load);
    let messages = store
        .as_ref()
        .zip(loaded.as_ref())
        .map(|(s, l)| s.load_messages(l));
    let team = match store.as_ref().map(Store::team) {
        Some(Ok(team)) => Some(team),
        Some(Err(e)) => {
            problems.push(e);
            None
        }
        None => None,
    };
    let view = match (&store, &loaded, &messages, &team) {
        (Some(store), Some(loaded), Some(messages), Some(team)) => Some(StoreView {
            store,
            loaded,
            messages,
            team,
        }),
        _ => None,
    };
    let mut inbox = build(
        &Sources {
            sessions,
            tickets: &tickets,
            waiting,
            store: view,
            person,
        },
        &load_marks(root),
        say,
    );
    inbox.problems.extend(problems);
    inbox
}

/// One item over MCP (behaviour 78); its words are already masked.
pub fn item_json(i: &Item, say: &Say) -> Value {
    serde_json::json!({
        "id": i.id,
        "group": i.group.name(),
        "source": i.source,
        "icon": i.icon,
        "who": i.who,
        "role": i.role,
        "sentence": i.sentence,
        "since": i.since,
        "age": crate::ai_sessions::age(i.since, say.now, say.offset),
        "target": i.target,
        "target_label": i.target.label(),
        "seen": i.seen,
        "dismissable": i.group.dismissable(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_sessions::Status;
    use crate::tickets::messages::NewMessage;
    use crate::tickets::team::team_toml;
    use crate::tickets::{ItemChange, Kind as ItemKind, NewItem, StoreKind};

    const NOW: u64 = 1_800_000_000;

    fn session(id: &str, name: &str, status: Status, since: u64, needs_you: bool) -> Session {
        Session {
            id: id.into(),
            kind: Kind::Agent,
            name: name.into(),
            subject: name.into(),
            title: None,
            status,
            since,
            step: None,
            step_since: None,
            needs_you,
            unseen: false,
            problem: None,
            approval: " to run a command".into(),
            turns: 1,
            mode: None,
            model: None,
            model_source: "agent_list",
            queue_length: 0,
            queue_paused: false,
        }
    }

    fn mask(text: &str) -> String {
        text.replace("sk-secret", "***")
    }

    fn scratch(tag: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("ferris-idea-inbox-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// A message of `kind` to `to` with `text`; a decision gets its reasons.
    fn msg(kind: MessageKind, to: Option<&str>, text: &str) -> NewMessage {
        let mut new = NewMessage::new(kind, text);
        new.to = to.map(|t| Recipient::parse(t).unwrap());
        if kind == MessageKind::Decision {
            new.why = Some("because".into());
        }
        new
    }

    fn post(store: &Store, from: &Actor, new: NewMessage, key: Option<&str>, at: u64) -> String {
        let loaded = store.load();
        let messages = store.load_messages(&loaded);
        let plan = store
            .plan_message(&loaded, &messages, key, new, from, at)
            .unwrap();
        store.apply_message(&plan, true).unwrap();
        plan.message.id
    }

    fn create(store: &Store, title: &str, by: &Actor, at: u64) -> String {
        let loaded = store.load();
        let plan = store
            .plan_create(&loaded, NewItem::new(ItemKind::Task, title), by, at)
            .unwrap();
        store.apply(&plan, true).unwrap();
        plan.item.id
    }

    fn update(store: &Store, id: &str, change: ItemChange, actor: &Actor, at: u64) {
        let loaded = store.load();
        let plan = store.plan_update(&loaded, id, change, actor, at).unwrap();
        store.apply(&plan, true).unwrap();
    }

    fn to_state(state: State) -> ItemChange {
        ItemChange {
            state: Some(state),
            ..ItemChange::default()
        }
    }

    /// SPEC-0363 AK-31 (behaviours 59–62, 65, 66) in the model.
    #[test]
    fn sources_groups_and_dismiss() {
        let root = scratch("groups");
        let store = Store::new(root.join("store"), StoreKind::Private);
        let ada = Actor::person("ada");
        let codex = Actor::agent("codex");
        let t = |n: u64| NOW - 1000 + n;
        let a = create(&store, "Parser fix", &ada, t(1));
        let b = create(&store, "Lexer review sk-secret", &ada, t(2));
        let c = create(&store, "Own work", &ada, t(3));
        let assign = ItemChange {
            assignee: Some(Some(ada.clone())),
            ..ItemChange::default()
        };
        update(&store, &a, assign.clone(), &codex, t(10));
        update(&store, &c, assign, &ada, t(11));
        for (state, n) in [
            (State::Ready, 12),
            (State::InProgress, 13),
            (State::InReview, 14),
        ] {
            update(&store, &b, to_state(state), &codex, t(n));
        }
        let mut team = Team::default();
        team.policy.review_before_done = true;
        team.roles.insert(codex.clone(), Role::Contributor);
        std::fs::write(root.join("store/team.toml"), team_toml(&team)).unwrap();
        let ask = msg(MessageKind::Question, Some("person:ada"), "Which parser?");
        let question = post(&store, &codex, ask, None, t(20));
        let esc = msg(MessageKind::Escalation, Some("owners"), "Blocked on CI");
        post(&store, &codex, esc, None, t(21));
        let hand = msg(MessageKind::Handoff, Some("person:ada"), "Over to you");
        let handoff = post(&store, &codex, hand, None, t(22));
        let all = msg(MessageKind::Question, Some("team"), "Anyone?");
        post(&store, &codex, all, None, t(23));
        let lexer = msg(MessageKind::Decision, None, "Use a hand-written lexer");
        post(&store, &codex, lexer, None, t(24));

        let loaded = store.load();
        let messages = store.load_messages(&loaded);
        let team = store.team().unwrap();
        assert!(team.policy.review_before_done);
        let mut sessions = vec![
            session("a1", "Codex", Status::NeedsApproval, NOW - 50, true),
            session("a2", "Gemini", Status::Error, NOW - 80, true),
            session("a3", "Claude", Status::Done, NOW - 5, false),
        ];
        sessions[2].unseen = true;
        let links = HashMap::from([("a3".to_owned(), "T-ABCD".to_owned())]);
        let say = Say {
            now: NOW,
            offset: 0,
            mask: &mask,
        };
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let inbox_with = |marks: &Marks| {
            build(
                &Sources {
                    sessions: &sessions,
                    tickets: &links,
                    waiting: &[],
                    store: Some(StoreView {
                        store: &store,
                        loaded: &loaded,
                        messages: &messages,
                        team: &team,
                    }),
                    person: &ada,
                },
                marks,
                &say,
            )
        };
        let inbox = inbox_with(&load_marks(&project));
        let groups: Vec<Group> = inbox.groups.iter().map(|(g, _)| *g).collect();
        assert_eq!(groups, Group::ALL.to_vec(), "{inbox:#?}");
        // Decide now: oldest first, with the sessions' sentences.
        let decide = inbox.group(Group::DecideNow);
        assert_eq!(decide.len(), 2);
        assert_eq!(decide[0].id, "session:a2");
        assert_eq!(
            decide[1].sentence,
            "Codex is waiting for your approval to run a command"
        );
        assert_eq!(decide[1].who, "Codex");
        // Messages to you: handoff, escalation (Ada is an owner by default), question; not team.
        let msgs = inbox.group(Group::MessagesToYou);
        let sources: Vec<&str> = msgs.iter().map(|i| i.source).collect();
        assert_eq!(sources, ["handoff", "escalation", "question"]);
        assert_eq!(msgs[2].sentence, "Question: Which parser?");
        assert_eq!(msgs[2].who, "codex");
        assert_eq!(msgs[2].role.as_deref(), Some("contributor"));
        assert_eq!(msgs[2].target.label(), "project");
        assert!(msgs.iter().all(|i| !i.sentence.contains("Anyone")));
        // To review: the item under the gate (title masked) and the unseen turn with its ticket.
        let review = inbox.group(Group::ToReview);
        assert_eq!(review.len(), 2);
        let item_row = review.iter().find(|i| i.source == "review").unwrap();
        assert!(
            item_row.sentence.contains("Lexer review *** · in_review"),
            "{}",
            item_row.sentence
        );
        assert!(item_row.sentence.ends_with("waits for your review"));
        let turn = review.iter().find(|i| i.source == "turn").unwrap();
        assert_eq!(turn.sentence, "Claude finished turn 1 · T-ABCD");
        // Assigned by an agent: only the item codex assigned, not Ada's own.
        let assigned = inbox.group(Group::AssignedToYou);
        assert_eq!(assigned.len(), 1);
        assert!(assigned[0].sentence.starts_with("codex assigned you"));
        assert!(assigned[0].sentence.contains("Parser fix"));
        let decisions = inbox.group(Group::DecisionsByAgents);
        assert_eq!(decisions[0].sentence, "Decision: Use a hand-written lexer");
        assert_eq!(inbox.open_count(), 9);
        let needs_you = sessions.iter().filter(|s| s.needs_you).count();
        assert_eq!(needs_you, 2, "the AI Chat count counts sessions only");

        // A Decide now row cannot be dismissed; an informational one can, and comes back.
        let err = dismiss(&project, &inbox, "session:a2", NOW).unwrap_err();
        assert!(err.contains("cannot be dismissed"), "{err}");
        let q = format!("message:{question}");
        dismiss(&project, &inbox, &q, NOW).unwrap();
        let after = inbox_with(&load_marks(&project));
        assert_eq!(after.open_count(), 8);
        assert_eq!(after.dismissed.len(), 1);
        assert_eq!(after.dismissed[0].id, q);
        restore(&project, &q).unwrap();
        assert_eq!(inbox_with(&load_marks(&project)).open_count(), 9);
        assert!(restore(&project, &q).is_err());
        // Dismissed rows are listed for seven days, then only stay hidden.
        dismiss(&project, &inbox, &q, NOW - 8 * DAY).unwrap();
        let later = inbox_with(&load_marks(&project));
        assert!(later.dismissed.is_empty() && later.find(&q).is_none());
        restore(&project, &q).unwrap();

        // Opening: a handoff leaves, a question stays (seen) until answered; a session stays.
        let h = format!("message:{handoff}");
        let target = open(&project, &inbox, &h, NOW).unwrap();
        assert_eq!(
            target,
            Target::Message {
                id: handoff.clone(),
                item: None
            }
        );
        open(&project, &inbox, &q, NOW).unwrap();
        assert_eq!(
            open(&project, &inbox, "session:a1", NOW).unwrap(),
            Target::Session { id: "a1".into() }
        );
        let marks = load_marks(&project);
        assert!(!marks.seen.contains_key("session:a1"));
        let opened = inbox_with(&marks);
        assert!(opened.find(&h).is_none());
        assert!(opened.find(&q).unwrap().seen);
        assert_eq!(opened.open_count(), 8);
        // The marks are local state listed in the generated ignore file; the store is untouched.
        let ignore = std::fs::read_to_string(project.join(".ferris-idea/.gitignore")).unwrap();
        assert!(ignore.lines().any(|l| l == MARKS_FILE));
        assert_eq!(store.load().tickets.len(), 3);
        assert_eq!(store.load_messages(&store.load()).all.len(), 5);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An answered question and an escalation whose item the person moved leave the inbox; a
    /// decision that a later one supersedes is not listed (behaviours 60, 62).
    #[test]
    fn answered_and_superseded_leave() {
        let root = scratch("answered");
        let store = Store::new(root.join("store"), StoreKind::Private);
        let ada = Actor::person("ada");
        let codex = Actor::agent("codex");
        let item = create(&store, "Blocked work", &ada, NOW);
        let ask = msg(MessageKind::Question, Some("person:ada"), "q");
        let q = post(&store, &codex, ask, None, NOW + 1);
        let mut answer = msg(MessageKind::Answer, Some("agent:codex"), "a");
        answer.reply_to = Some(q);
        post(&store, &ada, answer, None, NOW + 2);
        let esc = msg(MessageKind::Escalation, Some("owners"), "e");
        post(&store, &codex, esc, Some(&item), NOW + 3);
        update(&store, &item, to_state(State::Ready), &ada, NOW + 4);
        let first = msg(MessageKind::Decision, None, "first");
        let d1 = post(&store, &codex, first, None, NOW + 5);
        let mut second = msg(MessageKind::Decision, None, "second");
        second.supersedes = vec![d1];
        post(&store, &codex, second, None, NOW + 6);
        let loaded = store.load();
        let messages = store.load_messages(&loaded);
        let team = store.team().unwrap();
        let say = Say {
            now: NOW + 10,
            offset: 0,
            mask: &mask,
        };
        let inbox = build(
            &Sources {
                sessions: &[],
                tickets: &HashMap::new(),
                waiting: &[],
                store: Some(StoreView {
                    store: &store,
                    loaded: &loaded,
                    messages: &messages,
                    team: &team,
                }),
                person: &ada,
            },
            &Marks::default(),
            &say,
        );
        assert!(inbox.group(Group::MessagesToYou).is_empty(), "{inbox:#?}");
        let decisions = inbox.group(Group::DecisionsByAgents);
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].sentence, "Decision: second");
        let _ = std::fs::remove_dir_all(&root);
    }
}
