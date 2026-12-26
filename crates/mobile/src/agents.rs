//! Agents from the phone (`SPEC-0326` v12 behaviours 70 to 75): the hosted agents of the project on
//! the paired host, orders to them, their permission requests and their changes. The host checks
//! every right; an order has its own key, so none runs twice, and an outcome the phone does not
//! know is said and asked for. Everything an agent wrote is untrusted text.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferris_idea_session::{ErrorCode, RpcError};
use serde_json::{Value, json};

use crate::{MobileError, RemoteProject, lock};

/// Characters of a title or sentence the phone keeps.
const LINE_MAX: usize = 300;
/// Characters of a message, a command or one side of an edit.
const TEXT_MAX: usize = 64 * 1024;
/// Transcript entries one call returns at most.
const ENTRIES: u64 = 200;
/// How far back the last message of an agent is looked for.
const LAST_MESSAGE_IN: u64 = 100;
/// How long an order may take before its outcome is unclear.
const ORDER_LIMIT: Duration = Duration::from_secs(60);
const READ_LIMIT: Duration = Duration::from_secs(30);

/// What an agent does, as the person needs to know it (behaviour 70).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AgentState {
    /// A permission request, a question or a sign-in waits for the person.
    WaitsForYou,
    /// A turn ended and this phone has not opened the agent since.
    DoneUnseen,
    /// It ended with an error.
    Failed,
    /// It works.
    Working,
    /// It waits for the next task.
    Ready,
    /// It has ended.
    Ended,
}

/// One agent of the project.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentInfo {
    /// Its id on the host.
    pub id: String,
    /// The name of the agent's configuration.
    pub name: String,
    /// The title of its session, if it has one.
    pub title: Option<String>,
    /// What it does.
    pub state: AgentState,
    /// One sentence about the state.
    pub sentence: String,
    /// Its last message, if one is still kept.
    pub last_message: Option<String>,
    /// Permission requests that wait.
    pub waiting_requests: u32,
}

/// An agent that can be started.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentKind {
    /// Its id in the host's configuration.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// The agents of the project.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentOverview {
    /// The agents, those that wait for the person first.
    pub agents: Vec<AgentInfo>,
    /// What can be started.
    pub kinds: Vec<AgentKind>,
    /// Problems of the host's agent configuration.
    pub problems: Vec<String>,
    /// The device may give tasks, start and stop.
    pub may_order: bool,
    /// The device may approve a permission request.
    pub may_approve: bool,
}

/// An edit a request proposes.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentEdit {
    /// The file.
    pub path: String,
    /// The text before; `None` for a new file.
    pub old_text: Option<String>,
    /// The text after.
    pub new_text: String,
}

/// A permission request that waits.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentRequest {
    /// Its number.
    pub request: u64,
    /// The mark of the request as shown here; the answer carries it.
    pub seen: String,
    /// What the agent says it wants.
    pub title: String,
    /// The kind, in the agent's words (`edit`, `execute`, …).
    pub kind: String,
    /// The command, for a request to run one.
    pub command: Option<String>,
    /// The folder it runs in.
    pub folder: Option<String>,
    /// The edits it proposes.
    pub edits: Vec<AgentEdit>,
    /// All of the request is here, unchanged; only then can it be approved on the phone.
    pub complete: bool,
}

/// One entry of the transcript.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentEntry {
    /// Its number.
    pub seq: u64,
    /// `prompt`, `message`, `thought`, `tool_call`, `permission`, `answer`, `refused`, …
    pub kind: String,
    /// The text.
    pub text: String,
}

/// An opened agent.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentView {
    /// What it does.
    pub state: AgentState,
    /// More about the state.
    pub detail: String,
    /// The entries after the number asked for, oldest first.
    pub entries: Vec<AgentEntry>,
    /// Where to go on.
    pub next_since: u64,
    /// More entries are there already.
    pub more: bool,
    /// The requests that wait.
    pub requests: Vec<AgentRequest>,
}

/// One file an agent's turn changed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentFileChange {
    /// The file.
    pub path: String,
    /// `created`, `modified` or `deleted`.
    pub kind: String,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// The unified diff; `None` for a binary file or past the host's size limit.
    pub diff: Option<String>,
}

/// What a turn changed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentChanges {
    /// The turn.
    pub turn: u64,
    /// The turns whose changes are kept.
    pub turns: Vec<u64>,
    /// The files.
    pub files: Vec<AgentFileChange>,
    /// Not every changed file is listed.
    pub truncated: bool,
}

/// How an order went. A refusal is an error, not an outcome.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum OrderOutcome {
    /// The host carried it out; `agent` is the agent's id.
    Done {
        /// The agent.
        agent: String,
    },
    /// The agent was started but did not get its task.
    StartedWithoutTask {
        /// The agent.
        agent: String,
        /// Why.
        reason: String,
    },
    /// The connection ended while it was under way: it may or may not have been carried out.
    /// `check_order` with `key` asks the host.
    Unclear {
        /// The order's key.
        key: String,
    },
}

/// What the host says about an unclear order.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum OrderFate {
    /// It was carried out.
    Done,
    /// The host refused it; nothing was done.
    Refused {
        /// Why.
        reason: String,
    },
    /// It still runs; ask again.
    Running,
    /// It never arrived and will not run later; it may be given again.
    NeverArrived,
    /// The host was started again or forgot it; look at the agent.
    Unknown,
}

/// An order whose outcome the phone does not know.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct UnclearOrder {
    /// Its key.
    pub key: String,
    /// The agent, or the kind of agent that was to start.
    pub agent: String,
    /// What it was, in one line.
    pub what: String,
}

/// The phone's own knowledge about the agents of a project.
#[derive(Default)]
pub(crate) struct AgentMemory {
    /// Turns of each agent this phone has seen the end of.
    seen_turns: Vec<(String, u64)>,
    /// The last message of each agent and the output it was read at.
    last: Vec<(String, u64, Option<String>)>,
    /// Orders under way or unclear, so that a second tap finds the first.
    orders: Vec<KeptOrder>,
}

struct KeptOrder {
    order: UnclearOrder,
    /// The host session it was sent in.
    epoch: u64,
    /// Its call ended without an outcome.
    unclear: bool,
}

/// `text` without what can reorder, hide or end it, at most `max` characters, and whether it was
/// changed (behaviour 75).
fn clean(text: &str, max: usize) -> (String, bool) {
    let hidden = |c: char| {
        (c.is_control() && c != '\n' && c != '\t')
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    let mut out: String = text.chars().filter(|c| !hidden(*c)).take(max + 1).collect();
    let cut = out.chars().count() > max;
    if cut {
        out.pop();
        out.push_str("… (cut)");
    }
    let changed = cut || text.chars().any(hidden);
    (out, changed)
}

fn line(v: &Value) -> String {
    clean(v.as_str().unwrap_or_default(), LINE_MAX)
        .0
        .replace(['\n', '\t'], " ")
}

fn some_line(v: &Value) -> Option<String> {
    v.as_str().map(|_| line(v)).filter(|t| !t.is_empty())
}

fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v[key].as_array().into_iter().flatten()
}

fn count(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(u32::MAX)
}

/// The state from the host's status word, else its protocol state.
fn state_of(hosted: &Value, seen_turns: u64) -> AgentState {
    let ended_turn = hosted["turns"].as_u64().unwrap_or(0) > seen_turns;
    let unseen = |or| {
        if ended_turn {
            AgentState::DoneUnseen
        } else {
            or
        }
    };
    match hosted["status"].as_str() {
        Some("Needs approval" | "Needs input" | "Sign-in needed") => AgentState::WaitsForYou,
        Some("Working" | "No sign of life") => AgentState::Working,
        Some("Error") => AgentState::Failed,
        Some("Ready") => unseen(AgentState::Ready),
        Some("Done") => unseen(AgentState::Ended),
        Some("Stopped") => AgentState::Ended,
        _ => match hosted["state"].as_str() {
            Some("waiting_for_approval") => AgentState::WaitsForYou,
            Some("working") => AgentState::Working,
            Some("failed") => AgentState::Failed,
            Some("done") => unseen(AgentState::Ended),
            _ => unseen(AgentState::Ready),
        },
    }
}

fn request_of(p: &Value) -> Option<AgentRequest> {
    let mut whole = p["complete"].as_bool() == Some(true);
    let mut text = |v: &Value| {
        let (t, changed) = clean(v.as_str().unwrap_or_default(), TEXT_MAX);
        whole &= !changed;
        t
    };
    let title = text(&p["title"]);
    let kind = text(&p["kind"]);
    let command = p["command"].is_string().then(|| text(&p["command"]));
    let folder = p["cwd"].is_string().then(|| text(&p["cwd"]));
    let edits = list(p, "diffs")
        .map(|d| AgentEdit {
            path: text(&d["path"]),
            old_text: d["old_text"].is_string().then(|| text(&d["old_text"])),
            new_text: text(&d["new_text"]),
        })
        .collect();
    Some(AgentRequest {
        request: p["request"].as_u64()?,
        seen: p["seen"].as_str()?.to_owned(),
        title,
        kind,
        command,
        folder,
        edits,
        complete: whole,
    })
}

/// A key no other order of this device has.
fn new_key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{now:x}-{:x}", NEXT.fetch_add(1, Ordering::SeqCst))
}

#[uniffi::export]
impl RemoteProject {
    /// The agents of the project and what can be started (behaviour 70). Needs `agents`.
    pub fn agents(&self) -> Result<AgentOverview, MobileError> {
        let v = self.agent_tool("agent_host_list", json!({}))?;
        let names: Vec<AgentKind> = list(&v, "agents")
            .filter_map(|a| {
                Some(AgentKind {
                    id: a["id"].as_str()?.to_owned(),
                    name: some_line(&a["name"]).unwrap_or_else(|| line(&a["id"])),
                })
            })
            .collect();
        let mut agents = Vec::new();
        for h in list(&v, "hosted") {
            let Some(id) = h["id"].as_str() else { continue };
            // Another device started it: this one learns that it runs, not what it says, and
            // nothing of it waits here (SPEC-0349 behaviour 6d).
            let mine = h["steerable"].as_bool() != Some(false);
            let seen = if mine { self.seen_turns(id) } else { u64::MAX };
            let state = match state_of(h, seen) {
                AgentState::WaitsForYou if !mine => AgentState::Working,
                state => state,
            };
            // While it writes, its last message grows under the same number.
            let settled = !matches!(state, AgentState::Working);
            agents.push(AgentInfo {
                id: id.to_owned(),
                name: names
                    .iter()
                    .find(|k| Some(k.id.as_str()) == h["agent"].as_str())
                    .map_or_else(|| line(&h["agent"]), |k| k.name.clone()),
                title: some_line(&h["title"]),
                state,
                sentence: some_line(&h["status_sentence"]).unwrap_or_else(|| line(&h["detail"])),
                last_message: if mine {
                    self.last_message(id, h["output_seq"].as_u64().unwrap_or(0), settled)?
                } else {
                    None
                },
                waiting_requests: if mine {
                    count(&h["pending_approvals"])
                } else {
                    0
                },
            });
        }
        agents.sort_by_key(|a| a.state as u8);
        Ok(AgentOverview {
            agents,
            kinds: names,
            problems: list(&v, "problems").map(line).collect(),
            may_order: self.may("agents") && self.may("run"),
            may_approve: self.may("agents") && self.may("run") && self.may("edit"),
        })
    }

    /// Opens an agent: its state, the transcript after `since` and what waits (behaviour 71).
    pub fn agent(&self, id: String, since: u64) -> Result<AgentView, MobileError> {
        let v = self.agent_tool(
            "agent_host_read",
            json!({ "id": id, "since": since, "limit": ENTRIES }),
        )?;
        let hosted = &v["hosted"];
        let turns = hosted["turns"].as_u64().unwrap_or(0);
        // A turn under way is counted already; its end is seen with a later look.
        let ended = if hosted["state"] == "working" || hosted["state"] == "waiting_for_approval" {
            turns.saturating_sub(1)
        } else {
            turns
        };
        {
            let mut m = lock(&self.agent_memory);
            m.seen_turns.retain(|(a, _)| *a != id);
            m.seen_turns.push((id, ended));
        }
        Ok(AgentView {
            state: state_of(hosted, turns),
            detail: line(&hosted["detail"]),
            entries: list(&v, "entries")
                .filter_map(|e| {
                    Some(AgentEntry {
                        seq: e["seq"].as_u64()?,
                        kind: line(&e["kind"]),
                        text: clean(e["text"].as_str()?, TEXT_MAX).0,
                    })
                })
                .collect(),
            next_since: v["next_since"].as_u64().unwrap_or(since),
            more: v["more"].as_bool() == Some(true),
            requests: list(hosted, "pending_approvals")
                .filter_map(request_of)
                .collect(),
        })
    }

    /// What a turn changed, the newest without `turn` (behaviour 74). Needs `agents`.
    pub fn agent_changes(
        &self,
        id: String,
        turn: Option<u64>,
    ) -> Result<AgentChanges, MobileError> {
        let v = self.agent_call(
            "agent.changes",
            json!({ "id": id, "turn": turn }),
            READ_LIMIT,
        )?;
        Ok(AgentChanges {
            turn: v["turn"].as_u64().unwrap_or(0),
            turns: list(&v, "turns")
                .filter_map(|t| t["turn"].as_u64())
                .collect(),
            files: list(&v, "files")
                .map(|f| AgentFileChange {
                    path: line(&f["path"]),
                    kind: line(&f["kind"]),
                    added: count(&f["added"]),
                    removed: count(&f["removed"]),
                    diff: f["diff"]
                        .as_str()
                        .filter(|_| f["binary"].as_bool() != Some(true))
                        .map(|d| clean(d, usize::MAX - 1).0),
                })
                .collect(),
            truncated: v["truncated"].as_bool() == Some(true),
        })
    }

    /// Starts an agent of `kinds` and gives it its task (behaviour 72). Needs `agents` and `run`.
    pub fn start_agent(&self, kind: String, task: String) -> Result<OrderOutcome, MobileError> {
        let start = |arguments: Value| {
            self.order(
                &kind,
                format!("Start {}: {}", line(&json!(kind)), line(&json!(task))),
                "mcp.call",
                json!({ "tool": "agent_host_start", "arguments": arguments }),
            )
        };
        // Whether it starts only with its one prompt is the host's knowledge; the dry run says it.
        let plan = self.agent_tool("agent_host_start", json!({ "agent": kind }))?;
        let headless = plan["protocol"] == "headless_cli";
        let mut arguments = json!({ "agent": kind, "dry_run": false, "wait_seconds": 20 });
        if headless {
            arguments["prompt"] = json!(task);
        }
        let started = match start(arguments)? {
            Ok(v) => v,
            Err(key) => return Ok(OrderOutcome::Unclear { key }),
        };
        let agent = started["result"]["hosted"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if headless {
            return Ok(OrderOutcome::Done { agent });
        }
        match self.tell_agent(agent.clone(), task) {
            Ok(outcome) => Ok(outcome),
            Err(e) => Ok(OrderOutcome::StartedWithoutTask {
                agent,
                reason: e.to_string(),
            }),
        }
    }

    /// Gives an agent a task or a reply (behaviour 72). Needs `agents` and `run`.
    pub fn tell_agent(&self, id: String, text: String) -> Result<OrderOutcome, MobileError> {
        let what = format!("Tell the agent: {}", line(&json!(text)));
        let params = json!({
            "tool": "agent_host_prompt", "arguments": { "id": id, "text": text },
        });
        self.order(&id, what, "mcp.call", params)
            .map(|r| outcome(r, id))
    }

    /// Approves or refuses the request shown with the mark `seen` (behaviour 72). Approving needs
    /// `agents`, `edit` and `run`, refusing `agents`.
    pub fn answer_request(
        &self,
        id: String,
        request: u64,
        seen: String,
        approve: bool,
    ) -> Result<OrderOutcome, MobileError> {
        let what = format!(
            "{} request {request}",
            if approve { "Approve" } else { "Refuse" }
        );
        let params = json!({ "id": id, "request": request, "seen": seen, "approve": approve });
        self.order(&id, what, "agent.answer", params)
            .map(|r| outcome(r, id))
    }

    /// Stops an agent (behaviour 72). Needs `agents` and `run`.
    pub fn stop_agent(&self, id: String) -> Result<OrderOutcome, MobileError> {
        let params = json!({ "tool": "agent_host_stop", "arguments": { "id": id } });
        self.order(&id, "Stop the agent".to_owned(), "mcp.call", params)
            .map(|r| outcome(r, id))
    }

    /// The orders whose outcome is unclear (behaviour 73).
    pub fn unclear_orders(&self) -> Vec<UnclearOrder> {
        lock(&self.agent_memory)
            .orders
            .iter()
            .filter(|o| o.unclear)
            .map(|o| o.order.clone())
            .collect()
    }

    /// Asks the host what became of an order; every answer but "running" settles it.
    pub fn check_order(&self, key: String) -> Result<OrderFate, MobileError> {
        let v = self.agent_call("agent.order", json!({ "once": key }), READ_LIMIT)?;
        let epoch = self.epoch.load(Ordering::SeqCst);
        let same_host = lock(&self.agent_memory)
            .orders
            .iter()
            .any(|o| o.order.key == key && o.epoch == epoch);
        let fate = match v["state"].as_str() {
            Some("running") => return Ok(OrderFate::Running),
            Some("done") => OrderFate::Done,
            Some("refused") => OrderFate::Refused {
                reason: line(&v["reason"]),
            },
            // A host started again knows none of the keys before.
            Some("never_arrived") if same_host => OrderFate::NeverArrived,
            _ => OrderFate::Unknown,
        };
        self.settle(&key);
        Ok(fate)
    }
}

fn outcome(r: Result<Value, String>, agent: String) -> OrderOutcome {
    match r {
        Ok(_) => OrderOutcome::Done { agent },
        Err(key) => OrderOutcome::Unclear { key },
    }
}

impl RemoteProject {
    fn seen_turns(&self, id: &str) -> u64 {
        lock(&self.agent_memory)
            .seen_turns
            .iter()
            .find(|(a, _)| a == id)
            .map_or(0, |(_, t)| *t)
    }

    fn settle(&self, key: &str) {
        lock(&self.agent_memory)
            .orders
            .retain(|o| o.order.key != key);
    }

    /// A call that does not hold the session while it waits.
    fn agent_call(
        &self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, MobileError> {
        let conn = self.agent_connection()?;
        Ok(conn.call(method, params, limit)?)
    }

    fn agent_connection(&self) -> Result<ferris_idea_session::Connection, MobileError> {
        let session = self.session();
        let conn = session
            .connection()
            .ok_or_else(|| MobileError::Disconnected("not connected; nothing was sent".into()))?;
        if !session.info.capabilities.iter().any(|c| c == "agent") {
            return Err(MobileError::Remote(
                "this host is too old for agents from the phone, or has none; update Ferris IDEA there"
                    .into(),
            ));
        }
        Ok(conn)
    }

    fn agent_tool(&self, tool: &str, arguments: Value) -> Result<Value, MobileError> {
        let params = json!({ "tool": tool, "arguments": arguments });
        let mut v = self.agent_call("mcp.call", params, READ_LIMIT)?;
        Ok(v["result"].take())
    }

    /// The agent's last message, read again only when its output moved. An agent another caller
    /// conducts is not readable; it has none here.
    fn last_message(
        &self,
        id: &str,
        output_seq: u64,
        settled: bool,
    ) -> Result<Option<String>, MobileError> {
        if settled
            && let Some((_, _, text)) = lock(&self.agent_memory)
                .last
                .iter()
                .find(|(a, seq, _)| a == id && *seq == output_seq)
        {
            return Ok(text.clone());
        }
        let since = output_seq.saturating_sub(LAST_MESSAGE_IN);
        let text = match self.agent_tool(
            "agent_host_read",
            json!({ "id": id, "since": since, "limit": LAST_MESSAGE_IN }),
        ) {
            Ok(v) => list(&v, "entries")
                .filter(|e| e["kind"] == "message")
                .last()
                .and_then(|e| some_line(&e["text"])),
            Err(MobileError::NotGranted(_)) => None,
            Err(e) => return Err(e),
        };
        let mut m = lock(&self.agent_memory);
        m.last.retain(|(a, _, _)| a != id);
        if settled {
            m.last.push((id.to_owned(), output_seq, text.clone()));
        }
        Ok(text)
    }

    /// Sends an order once. `Ok(Err(key))`: it was under way when the connection ended or the time
    /// was up. `Err`: refused, or nothing was sent.
    fn order(
        &self,
        agent: &str,
        what: String,
        method: &str,
        mut params: Value,
    ) -> Result<Result<Value, String>, MobileError> {
        let conn = self.agent_connection()?;
        let key = new_key();
        params["once"] = json!(key);
        {
            let mut m = lock(&self.agent_memory);
            if let Some(o) = m.orders.iter().find(|o| o.order.agent == agent) {
                return Err(MobileError::Remote(format!(
                    "the outcome of an earlier order is not known yet ({}); check it first, nothing was sent",
                    o.order.what
                )));
            }
            let order = UnclearOrder {
                key: key.clone(),
                agent: agent.to_owned(),
                what,
            };
            let epoch = self.epoch.load(Ordering::SeqCst);
            m.orders.push(KeptOrder {
                order,
                epoch,
                unclear: false,
            });
        }
        match conn.call(method, params, ORDER_LIMIT) {
            Ok(v) => {
                self.settle(&key);
                Ok(Ok(v))
            }
            Err(e) if unclear(&e) => {
                for o in &mut lock(&self.agent_memory).orders {
                    o.unclear |= o.order.key == key;
                }
                Ok(Err(key))
            }
            Err(e) => {
                self.settle(&key);
                Err(e.into())
            }
        }
    }
}

/// An error after which the order may have been carried out.
fn unclear(e: &RpcError) -> bool {
    matches!(
        e.code,
        ErrorCode::Unavailable
            | ErrorCode::DeadlineExceeded
            | ErrorCode::Cancelled
            | ErrorCode::Internal
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ak64_states_come_from_the_hosts_words() {
        let s = |status: &str, turns: u64, seen| {
            state_of(&json!({ "status": status, "turns": turns }), seen)
        };
        assert_eq!(s("Needs approval", 1, 0), AgentState::WaitsForYou);
        assert_eq!(s("Sign-in needed", 0, 0), AgentState::WaitsForYou);
        assert_eq!(s("Working", 1, 0), AgentState::Working);
        assert_eq!(s("Error", 1, 0), AgentState::Failed);
        assert_eq!(s("Ready", 0, 0), AgentState::Ready);
        assert_eq!(s("Ready", 1, 0), AgentState::DoneUnseen);
        assert_eq!(s("Ready", 1, 1), AgentState::Ready);
        assert_eq!(s("Stopped", 1, 0), AgentState::Ended);
        let bare = json!({ "state": "waiting_for_approval", "status": null });
        assert_eq!(state_of(&bare, 0), AgentState::WaitsForYou);
    }

    #[test]
    fn ak68_hidden_marks_and_escapes_are_removed_and_make_a_request_incomplete() {
        let p = |command: &str| {
            json!({
                "request": 1, "seen": "m", "title": "Run", "kind": "execute",
                "command": command, "diffs": [], "complete": true,
            })
        };
        let plain = request_of(&p("ls -l\n\tpwd")).unwrap();
        assert!(plain.complete);
        assert_eq!(plain.command.as_deref(), Some("ls -l\n\tpwd"));
        for bad in ["ls\u{1b}[2K", "ls \u{202e}fr- mr", "l\u{200b}s", "ls\r"] {
            let r = request_of(&p(bad)).unwrap();
            assert!(!r.complete, "{bad:?}");
            let c = r.command.unwrap();
            assert!(
                !c.contains(['\u{1b}', '\u{202e}', '\u{200b}', '\r']),
                "{c:?}"
            );
        }
        let long = request_of(&p(&"x".repeat(TEXT_MAX + 1))).unwrap();
        assert!(!long.complete && long.command.unwrap().ends_with("(cut)"));
        // Without a mark there is nothing to answer.
        assert!(request_of(&json!({ "request": 1 })).is_none());
    }
}
