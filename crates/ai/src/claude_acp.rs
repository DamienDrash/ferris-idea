//! A plan session as an agent of the agent host (`SPEC-0368` behaviours 14, 22, 26–30, 33):
//! `ferris-idea claude-acp` speaks ACP to the host on standard input and output and drives the
//! person's own Claude Code over `stream-json` ([`crate::claude_run`]). So a plan session feeds the
//! same session model as every hosted agent (SPEC-0363) and the AI Chat window draws it natively:
//! streamed text, the thinking line, tool calls with their kinds and targets, approvals with the
//! diff of the file on disk, Stop, mode and model.
//!
//! Approvals: the session's MCP configuration names the server `ferris-idea`, started by Claude
//! Code as `ferris-idea claude-bridge <socket>`. The socket is this adapter's: it takes the token,
//! answers `server/discover` with "method not found", answers `approve` by asking the host
//! (`session/request_permission`) and passes everything else to the workspace's tools — the
//! window's session bridge when one is named, else `ferris-idea mcp <folder>` with the rights the
//! person granted agents. Nothing is allowed by default, by timeout or for the session; a request
//! before the turn's `init` passed its checks is denied without a card (behaviour 22).

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::claude_plan::Reason;
use crate::claude_run::{Escalation, Limits, Output, Process, Watch};
use crate::claude_session::{
    self as cs, Block, Edits, Event, Expected, InitCheck, Mode, Outcome, Start, ToolKind,
};

/// The ACP protocol version spoken.
pub const PROTOCOL_VERSION: u64 = 1;
/// The models offered in the model popup (behaviour 18); free text is accepted too.
pub const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
/// The ACP extension notification with the session's models (behaviour 30): `sessionId`,
/// `modelChosen`, `modelUsed`, `header` (the header's text) and `warning` (drawn in the warning
/// style). Sent whenever one of the two changes; hosts that do not know it ignore it.
pub const MODEL_NOTICE: &str = ferris_idea_core::agent_host::MODEL_NOTICE;
/// The ACP extension notification with a turn's use and the plan's limits (behaviour 29).
pub const USAGE_NOTICE: &str = ferris_idea_core::agent_host::reported::USAGE_NOTICE;
/// The ACP extension notification of a failure that does not end the turn (behaviour 33):
/// `sessionId`, `code`, `sentence`, `fix`.
pub const FAILURE_NOTICE: &str = "_ferris-idea/failure";
/// The key in the `_meta` of a `session/prompt` answer that carries the turn's use per model
/// (`SPEC-0344` v5 behaviour 29): `model`, `input_tokens` (with the cache's),
/// `output_tokens`, `cost_micros` and `currency` of Claude Code's API-price estimate (both left
/// out when it gave none: unknown, not 0), `estimate: true`, and `billed` (`false` under the plan, `true` with an API key).
pub const USAGE_META: &str = ferris_idea_core::agent_host::USAGE_META;

/// An estimate in millionths of a US dollar.
fn micros(usd: Option<f64>) -> Option<u64> {
    usd.filter(|u| u.is_finite())
        .map(|u| (u.max(0.0) * 1e6).round() as u64)
}

/// The [`USAGE_NOTICE`] of a turn that ended (`SPEC-0368` v2.12 behaviour 29): its use per model
/// and the latest limits; without a count per model the turn's own goes under `used`. What Claude Code did not report is left out, never sent as 0.
pub fn usage_notice(
    session: &str,
    used: &str,
    result: &cs::TurnResult,
    billed: Option<bool>,
    limit: Option<&cs::Limit>,
) -> Value {
    let given = |pairs: Vec<(&str, Option<Value>)>| -> Value {
        let pairs = pairs.into_iter();
        Value::Object(
            pairs
                .filter_map(|(k, v)| Some((k.to_owned(), v?)))
                .collect(),
        )
    };
    let model = |name: &str, t: &cs::Tokens, usd: Option<f64>| {
        given(vec![
            ("model", Some(json!(name))),
            ("input_tokens", t.input().map(Value::from)),
            ("cached_tokens", t.cache_read_input_tokens.map(Value::from)),
            ("output_tokens", t.output_tokens.map(Value::from)),
            ("cost_micros", micros(usd).map(Value::from)),
            ("billed", billed.map(Value::from)),
        ])
    };
    let nothing = result.usage == cs::Tokens::default() && result.total_cost_usd.is_none();
    let models: Vec<Value> = if !result.model_usage.is_empty() {
        let each = result.model_usage.iter();
        each.map(|(m, u)| model(m, &u.tokens, u.cost_usd)).collect()
    } else if nothing {
        Vec::new()
    } else {
        let used = if used.is_empty() { "claude" } else { used };
        vec![model(used, &result.usage, result.total_cost_usd)]
    };
    let window = |name: &str, w: &cs::LimitWindow| {
        let used = w.utilization.filter(|u| u.is_finite() && *u >= 0.0);
        given(vec![
            ("window", Some(json!(name))),
            ("status", Some(json!(w.status))),
            (
                "used_percent",
                used.map(|u| json!((u * 100.0).round() as u64)),
            ),
            ("resets_at", w.resets_at.map(Value::from)),
        ])
    };
    let mut limits = Vec::new();
    if let Some(l) = limit {
        // The window the report is about first, then the others.
        limits.push(window(&l.kind, &l.window));
        let others = l.windows.iter().filter(|(k, _)| **k != l.kind);
        limits.extend(others.map(|(k, w)| window(k, w)));
    }
    json!({"jsonrpc": "2.0", "method": USAGE_NOTICE, "params": {
        "sessionId": session, "models": models, "limits": limits,
        "extra_usage": limit.is_some_and(|l| l.using_overage)}})
}

/// The [`USAGE_META`] entries of a turn's `result`; none when it reports no use. `billed` is
/// whether the session runs on an API key (`init.apiKeySource` not `none`).
pub fn usage_entries(r: &cs::TurnResult, billed: Option<bool>) -> Vec<Value> {
    let entry = |model: &str, t: &cs::Tokens, usd: Option<f64>| {
        let mut entry = json!({
            "model": model,
            "input_tokens": t.input().unwrap_or(0),
            "output_tokens": t.output_tokens.unwrap_or(0),
            "estimate": true,
            "billed": billed,
        });
        if let Some(cost) = micros(usd) {
            entry["cost_micros"] = json!(cost);
            entry["currency"] = json!("USD");
        }
        entry
    };
    if r.model_usage.is_empty() {
        let none = r.usage.input().unwrap_or(0) == 0
            && r.usage.output_tokens.unwrap_or(0) == 0
            && r.total_cost_usd.unwrap_or(0.0) <= 0.0;
        return if none {
            Vec::new()
        } else {
            vec![entry("claude", &r.usage, r.total_cost_usd)]
        };
    }
    r.model_usage
        .iter()
        .map(|(m, u)| entry(m, &u.tokens, u.cost_usd))
        .collect()
}

/// A plan session's models (behaviour 30): the one chosen (start card, model popup) and the one
/// Claude Code actually used (the latest `assistant.message.model`, else `result.modelUsage`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Models {
    /// The model chosen; empty: Claude Code's default.
    pub chosen: String,
    /// The model used; empty until Claude Code answered.
    pub used: String,
}

impl Models {
    /// The header's text and whether it is drawn in the warning style ("sonnet-5-5 · chosen:
    /// haiku" when the two differ).
    pub fn header(&self) -> (String, bool) {
        cs::model_line(&self.chosen, &self.used)
    }

    /// The [`MODEL_NOTICE`] of session `session`.
    pub fn notice(&self, session: &str) -> Value {
        let (header, warning) = self.header();
        json!({"jsonrpc": "2.0", "method": MODEL_NOTICE, "params": {"sessionId": session,
               "modelChosen": self.chosen, "modelUsed": self.used,
               "header": header, "warning": warning}})
    }
}

/// The bridge socket's name in the session folder: the one Unix socket the sandbox opens
/// (`SPEC-0368` v2.3 behaviour 39).
pub const SOCKET: &str = "adapter.sock";

/// How a plan session is started (`ferris-idea claude-acp` arguments).
#[derive(Debug, Clone)]
pub struct Options {
    /// The person's Claude Code, found and checked (behaviour 8).
    pub program: PathBuf,
    /// This binary, for the bridge's command line.
    pub self_program: PathBuf,
    /// The session's private folder (0700): the MCP configuration and the socket.
    pub folder: PathBuf,
    /// The session as started: mode, tools, rights, configuration, model. Its id is made here.
    pub start: Start,
    /// The window's session bridge: socket and token file, when the window serves one.
    pub window_bridge: Option<(PathBuf, PathBuf)>,
    /// How long Claude Code may stay silent (`no_answer`).
    pub limits: Limits,
    /// Whether `session/new` needs the sign-in token from the vault (`SPEC-0368` v2.3 behaviour
    /// 39: on macOS, where the sandbox never opens the keychain).
    pub needs_sign_in_token: bool,
}

type Out = Arc<Mutex<Box<dyn Write + Send>>>;

/// Where the workspace's tools are served: its input, its output, and the child process if any.
type Upstream = (
    Box<dyn Write + Send>,
    Box<dyn Read + Send>,
    Option<std::process::Child>,
);

fn send(out: &Out, v: Value) {
    if let Ok(mut o) = out.lock() {
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    }
}

fn update(out: &Out, session: &str, u: Value) {
    send(
        out,
        json!({"jsonrpc": "2.0", "method": "session/update",
               "params": {"sessionId": session, "update": u}}),
    );
}

/// The ACP kind of a tool (behaviour 26).
fn acp_kind(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Search => "search",
        ToolKind::Execute => "execute",
        ToolKind::Fetch => "fetch",
        ToolKind::Think => "think",
        ToolKind::Other => "other",
    }
}

/// A tool call's title: the tool and what it works on.
fn title(name: &str, input: &Value) -> String {
    let target = [
        "file_path",
        "notebook_path",
        "path",
        "command",
        "url",
        "pattern",
        "query",
    ]
    .iter()
    .find_map(|k| input[*k].as_str());
    let name = name.strip_prefix("mcp__ferris-idea__").unwrap_or(name);
    match target {
        Some(t) => format!("{name} {}", t.chars().take(200).collect::<String>()),
        None => name.to_owned(),
    }
}

/// The diff of an edit against the file on disk (behaviour 22): `Edit` and `MultiEdit` applied to
/// the file's text, `Write` against the file or nothing, `NotebookEdit` as the cell's new source.
pub fn proposed_diff(tool: &str, input: &Value) -> Option<Value> {
    let path = input["file_path"]
        .as_str()
        .or_else(|| input["notebook_path"].as_str())?;
    let old = match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        // A file that is there but no readable text is never shown as a new one.
        Err(_) => return None,
    };
    let replace = |text: &str, e: &Value| -> Option<String> {
        let from = e["old_string"].as_str()?;
        let to = e["new_string"].as_str()?;
        Some(if e["replace_all"] == true {
            text.replace(from, to)
        } else {
            text.replacen(from, to, 1)
        })
    };
    let new = match tool {
        "Write" => input["content"].as_str()?.to_owned(),
        "Edit" => replace(old.as_deref()?, input)?,
        "MultiEdit" => {
            let mut t = old.clone()?;
            for e in input["edits"].as_array()? {
                t = replace(&t, e)?;
            }
            t
        }
        "NotebookEdit" => {
            let (before, after) = cell_change(old.as_deref()?, input)?;
            return Some(
                json!({"type": "diff", "path": path, "oldText": before, "newText": after}),
            );
        }
        _ => return None,
    };
    Some(json!({"type": "diff", "path": path, "oldText": old, "newText": new}))
}

/// A notebook cell's source before and after a `NotebookEdit` (v2.10 behaviour 22).
fn cell_change(notebook: &str, input: &Value) -> Option<(String, String)> {
    let new = input["new_source"].as_str().unwrap_or_default().to_owned();
    if input["edit_mode"] == "insert" {
        return Some((String::new(), new));
    }
    let id = input["cell_id"].as_str()?;
    let notebook: Value = serde_json::from_str(notebook).ok()?;
    let cells = notebook["cells"].as_array()?;
    let cell = cells.iter().find(|c| c["id"] == id).or_else(|| {
        // Cells of older notebooks have no id; Claude Code names them by their place.
        cells.get(id.strip_prefix("cell-")?.parse::<usize>().ok()?)
    })?;
    let source = match &cell["source"] {
        Value::String(s) => s.clone(),
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect(),
        _ => return None,
    };
    let delete = input["edit_mode"] == "delete";
    Some((source, if delete { String::new() } else { new }))
}

/// Why an edit without the edit right gets no card (v2.10 behaviour 22): nothing could be shown.
const NOT_SHOWN: &str = "Not changed: Ferris IDEA asks the person about every change and could not show this one (the text to replace is not in the file, nothing would change, the file is no text, or it is too long). Read the file again and make a smaller, exact edit.";
/// Why an allowed edit is not made after all (v2.10 behaviour 22).
const CHANGED_MEANWHILE: &str =
    "Not changed: the file changed while the person was asked. Read it again and repeat the edit.";

/// Whether `diff` shows the person the whole change: the sides differ and the card keeps both.
fn shows_change(diff: &Value) -> bool {
    let whole = |side: &Value| {
        side.as_str().unwrap_or_default().chars().count()
            <= ferris_idea_core::agent_host::DIFF_SIDE_CHARS
    };
    let created = diff["oldText"].is_null();
    (created || diff["oldText"] != diff["newText"])
        && whole(&diff["oldText"])
        && whole(&diff["newText"])
}

/// What Claude Code is told instead of the bridge's refusal for a missing `right` (v2.10
/// behaviour 20): the server runs in the sandbox, so its own words name a file that helps nobody.
fn bridge_refusal(right: &str, edits: Edits) -> String {
    match (right, edits) {
        ("write", Edits::Off) => "Files can't be changed in this session: a change could happen without the person being asked. Say so and go on without it.".into(),
        ("write", _) => "Not changed: Ferris IDEA's own tools can't change files in this session. Use your Edit or Write tool; the person sees the change and allows it.".into(),
        _ => format!("Agents don't have the `{right}` right in this project, and nobody was asked. Say which step needs it and go on without it."),
    }
}

/// What Claude Code is told when the person chose Don't allow (v2.14 behaviour 22): a decision, so
/// it looks for no fault and no other way.
const DECLINED: &str = "The person chose Don't allow in Ferris IDEA, so this was not done. It is their decision, not a fault and not a missing right. Don't try it another way; say what was not done and ask what they want instead.";

/// The answer of the tool `agent_permissions` for a session whose server runs in the sandbox (v2.14
/// behaviour 20): the person's file of rights is kept from it on purpose, so neither the file (there
/// or not) nor the failed reading is passed on, only what holds here.
fn rights_in_the_sandbox(answer: &mut Value, edits: Edits) {
    let rights = answer["result"]["content"][0]["text"]
        .as_str()
        .and_then(|t| serde_json::from_str::<Value>(t).ok());
    let Some(rights) = rights.filter(|r| r["allow"].is_array()) else {
        return;
    };
    let own = match edits {
        Edits::Granted => "Your own Edit and Write tools may change files.",
        Edits::Asked => {
            "With your own Edit and Write tools the person is asked about each change; Don't allow is their decision."
        }
        Edits::Off => "Files can't be changed in this session.",
    };
    let text = json!({"allow": rights["allow"], "note": format!(
        "These are the rights of Ferris IDEA's own tools in this session. They are limited on purpose: nothing is broken and there is nothing to repair. {own}"
    )});
    answer["result"]["content"] = json!([{"type": "text", "text": text.to_string()}]);
}

#[derive(Default)]
struct State {
    session: String,
    claude_session: String,
    process: Option<Arc<Process>>,
    /// The `session/prompt` waiting for its turn's end.
    prompt: Option<Value>,
    /// The turn's `init` passed its checks.
    checked: bool,
    expected: Option<Expected>,
    /// The latest limit report and the turn's usage, for the turn's end.
    last_limit: Option<cs::Limit>,
    /// The turn's [`USAGE_META`] entries, for its answer.
    usage: Vec<Value>,
    /// Whether the session's use is billed: `init.apiKeySource` `none` is the plan.
    billed: Option<bool>,
    /// Requests this adapter sent to the host, waiting for their answers.
    waiting: HashMap<u64, Sender<Value>>,
    /// The session's calls of edit tools without an answer yet, by id: the file.
    edits: HashMap<String, String>,
    /// The edits the person allowed, by the call's id (v2.10 behaviour 22).
    allowed: HashSet<String>,
    /// A turn failed with this reason (behaviour 33).
    failed: Option<Reason>,
    models: Models,
    /// The silence watch of the running turn (behaviour 33).
    watch: Option<Watch>,
    /// Approvals waiting for the person: their wait is not Claude Code's silence.
    asking: usize,
}

/// The adapter.
pub struct Adapter {
    options: Options,
    out: Out,
    state: Arc<Mutex<State>>,
    next: AtomicU64,
    stopped: Arc<AtomicBool>,
    token: String,
}

impl Adapter {
    /// An adapter writing ACP to `out`.
    pub fn new(options: Options, out: Box<dyn Write + Send>) -> Arc<Adapter> {
        Arc::new(Adapter {
            options,
            out: Arc::new(Mutex::new(out)),
            state: Arc::default(),
            next: AtomicU64::new(1),
            stopped: Arc::default(),
            token: hex_token(),
        })
    }

    /// Reads ACP from `input` until it closes; then ends Claude Code.
    pub fn run(self: &Arc<Self>, input: impl Read) {
        for line in BufReader::new(input).lines() {
            let Ok(line) = line else { break };
            let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            self.handle(msg);
        }
        let p = self.state.lock().ok().and_then(|s| s.process.clone());
        if let Some(p) = p {
            p.close();
        }
    }

    fn reply(&self, id: Value, result: Value) {
        send(
            &self.out,
            json!({"jsonrpc": "2.0", "id": id, "result": result}),
        );
    }

    fn fail(&self, id: Value, message: &str) {
        send(
            &self.out,
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": message}}),
        );
    }

    fn handle(self: &Arc<Self>, msg: Value) {
        let id = msg.get("id").filter(|v| !v.is_null()).cloned();
        let method = msg["method"].as_str().unwrap_or_default().to_owned();
        let params = &msg["params"];
        match (method.as_str(), id) {
            ("", Some(id)) => {
                // An answer of the host to a request of ours.
                let tx = id.as_u64().and_then(|n| {
                    self.state
                        .lock()
                        .ok()
                        .and_then(|mut s| s.waiting.remove(&n))
                });
                if let Some(tx) = tx {
                    let _ = tx.send(msg["result"].clone());
                }
            }
            ("initialize", Some(id)) => self.reply(
                id,
                json!({"protocolVersion": PROTOCOL_VERSION,
                       "agentCapabilities": {"loadSession": false},
                       "authMethods": []}),
            ),
            ("session/new", Some(id)) => match self.open() {
                Ok(result) => self.reply(id, result),
                Err(e) => self.fail(id, &e),
            },
            ("session/prompt", Some(id)) => self.prompt(id, params),
            ("session/cancel", None) => self.cancel(),
            ("session/set_mode", Some(id)) => {
                let mode = params["modeId"].as_str().and_then(Mode::from_reported);
                if mode == Some(Mode::AcceptEdits) && !self.options.start.rights.edit {
                    // v2.10 behaviour 19a: never without the right; Claude Code is not asked.
                    return self.fail(id, cs::NO_UNASKED_EDITS);
                }
                match (mode, self.process()) {
                    (Some(m), Some(p)) if p.set_mode(m).is_ok() => {
                        if let Ok(mut s) = self.state.lock()
                            && let Some(e) = s.expected.as_mut()
                        {
                            e.mode = m;
                        }
                        self.reply(id, json!({}))
                    }
                    _ => self.fail(
                        id,
                        "only Asks before changes, Edits without asking and Plans only",
                    ),
                }
            }
            ("session/set_model", Some(id)) => {
                let model = params["modelId"].as_str().unwrap_or_default();
                match self.process().map(|p| p.set_model(model)) {
                    Some(Ok(_)) => {
                        self.reply(id, json!({}));
                        self.set_models(|m| m.chosen = model.to_owned());
                    }
                    _ => self.fail(id, "the model was not changed"),
                }
            }
            (_, Some(id)) => send(
                &self.out,
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}}),
            ),
            _ => {}
        }
    }

    fn process(&self) -> Option<Arc<Process>> {
        self.state.lock().ok().and_then(|s| s.process.clone())
    }

    /// The session's models as known now (behaviour 30), for the header and `claude_plan`.
    pub fn models(&self) -> Models {
        self.state
            .lock()
            .map(|s| s.models.clone())
            .unwrap_or_default()
    }

    /// Changes the models; sends [`MODEL_NOTICE`] when that changed them.
    fn set_models(&self, change: impl FnOnce(&mut Models)) {
        let changed = self.state.lock().ok().and_then(|mut s| {
            let before = s.models.clone();
            change(&mut s.models);
            (s.models != before).then(|| (s.session.clone(), s.models.clone()))
        });
        if let Some((session, models)) = changed {
            send(&self.out, models.notice(&session));
        }
    }

    /// The next output of Claude Code; while a turn runs, its silence is watched and reported
    /// as `no_answer` without ending the turn (behaviour 33: Stop or Wait). `None`: the reader
    /// ended.
    fn next_output(&self, rx: &Receiver<Output>, session: &str) -> Option<Output> {
        loop {
            let due = self
                .state
                .lock()
                .ok()
                .and_then(|s| s.watch.and_then(|w| w.due_in(Instant::now())));
            // Without a turn the watch is looked at again each second, for a prompt sent meanwhile.
            match rx.recv_timeout(due.unwrap_or(Duration::from_secs(1))) {
                Ok(out) => {
                    if let Ok(mut s) = self.state.lock()
                        && let Some(w) = s.watch.as_mut()
                    {
                        w.heard(Instant::now());
                    }
                    return Some(out);
                }
                Err(RecvTimeoutError::Timeout) => {
                    let reason = self.state.lock().ok().and_then(|mut s| {
                        let asking = s.asking > 0;
                        let w = s.watch.as_mut()?;
                        if asking {
                            w.heard(Instant::now());
                            return None;
                        }
                        w.overdue(Instant::now())
                    });
                    if let Some(r) = reason {
                        send(
                            &self.out,
                            json!({"jsonrpc": "2.0", "method": FAILURE_NOTICE, "params": {
                                "sessionId": session, "code": r.code(),
                                "sentence": r.sentence(), "fix": r.fix()}}),
                        );
                        update(
                            &self.out,
                            session,
                            json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text",
                                "text": format!("{} Stop ends the turn; else waiting goes on.\n", r.sentence())}}),
                        );
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// `session/new`: the bridge socket, the MCP configuration, Claude Code started and asked
    /// `initialize` (behaviours 15, 16, 20, 28).
    fn open(self: &Arc<Self>) -> Result<Value, String> {
        let o = &self.options;
        // Behaviour 39: without the token Claude Code cannot sign in inside the sandbox; nothing
        // is started, and the sentence names the fix.
        if o.needs_sign_in_token && !crate::claude_plan::has_sign_in_token() {
            return Err(ferris_idea_core::agent_host::claude_adapter::NO_TOKEN.to_owned());
        }
        // Holds the session's token (ADR-0036 decision 3.2): no session without protection.
        ferris_idea_core::private_fs::create_dir_all(&o.folder).map_err(|e| e.to_string())?;
        let socket = o.folder.join(SOCKET);
        let _ = std::fs::remove_file(&socket);
        #[cfg(unix)]
        {
            let listener =
                std::os::unix::net::UnixListener::bind(&socket).map_err(|e| e.to_string())?;
            let me = self.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { break };
                    if me.stopped.load(Ordering::SeqCst) {
                        break;
                    }
                    let me = me.clone();
                    std::thread::spawn(move || me.serve_mcp(stream));
                }
            });
        }
        let config = write_config(&o.folder, &o.self_program, &socket, &self.token)
            .map_err(|e| e.to_string())?;
        let mut start = o.start.clone();
        let id = new_uuid();
        start.session_id = Some(id.clone());
        start.resume = None;
        start.mcp_config = config.display().to_string();
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        let (process, rx) = Process::start(&o.program, &start, &cwd).map_err(|e| e.to_string())?;
        let process = Arc::new(process);
        let asked = process.initialize().map_err(|e| e.to_string())?;
        // The answer to `initialize` is the first sign of life (behaviour 28).
        let earlier = match crate::claude_run::await_answer(&rx, &asked, o.limits.first_answer) {
            Ok(earlier) => earlier,
            Err(reason) => {
                process.close();
                // Its last words, masked: "stopped (exit 1)" alone does not say why.
                let last = process.log().into_iter().rfind(|l| !l.trim().is_empty());
                return Err(match last {
                    Some(l) => format!("{} It said: {}", reason.sentence(), l.trim()),
                    None => reason.sentence(),
                });
            }
        };
        let (allowed, _) = start.tools();
        {
            let mut s = self.state.lock().map_err(|_| "state")?;
            s.session = format!("claude-plan-{id}");
            s.claude_session = id;
            s.process = Some(process);
            s.expected = Some(Expected {
                tools: allowed,
                mode: start.mode,
                not_a_plan_allowed: false,
                edits_granted: start.rights.edit,
            });
            s.models.chosen = start.model.clone().unwrap_or_default();
            s.watch = Some(Watch::new(o.limits));
        }
        let me = self.clone();
        std::thread::spawn(move || me.events(earlier, rx));
        let session = self
            .state
            .lock()
            .map(|s| s.session.clone())
            .unwrap_or_default();
        let mode = |m: Mode, name: &str| json!({"id": m.id(), "name": name});
        Ok(json!({
            "sessionId": session,
            "modes": {
                "availableModes": [
                    mode(Mode::Manual, "Asks before changes"),
                    mode(Mode::AcceptEdits, "Edits without asking"),
                    mode(Mode::Plan, "Plans only"),
                ],
                "currentModeId": start.mode.id(),
            },
            "models": {
                "availableModels": MODELS.iter().map(|m| json!({"modelId": m, "name": m})).collect::<Vec<_>>(),
                "currentModelId": start.model.clone().unwrap_or_default(),
            },
        }))
    }

    fn prompt(self: &Arc<Self>, id: Value, params: &Value) {
        let text: Vec<String> = params["prompt"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|b| b["text"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let Some(p) = self.process() else {
            self.fail(id, "no session");
            return;
        };
        if let Ok(mut s) = self.state.lock() {
            s.prompt = Some(id.clone());
            s.checked = false;
            s.failed = None;
            if let Some(w) = s.watch.as_mut() {
                w.turn_started(Instant::now());
            }
        }
        let (first, rest) = text
            .split_first()
            .map_or((String::new(), &[][..]), |(f, r)| (f.clone(), r));
        if let Err(e) = p.prompt(&first, rest) {
            if let Ok(mut s) = self.state.lock() {
                s.prompt = None;
                if let Some(w) = s.watch.as_mut() {
                    w.turn_ended();
                }
            }
            self.fail(id, &format!("Claude Code did not take the prompt: {e}"));
        }
    }

    /// Stop (behaviour 28): `interrupt`, then signals when no `result` comes.
    fn cancel(self: &Arc<Self>) {
        let Some(p) = self.process() else { return };
        let _ = p.interrupt();
        let state = self.state.clone();
        std::thread::spawn(move || {
            let pending = || state.lock().map(|s| s.prompt.is_none()).unwrap_or(true);
            p.escalate(&pending, Escalation::default());
        });
    }

    fn end_turn(&self, result: Result<&'static str, String>) {
        let (id, usage) = self
            .state
            .lock()
            .map(|mut s| {
                if let Some(w) = s.watch.as_mut() {
                    w.turn_ended();
                }
                (s.prompt.take(), std::mem::take(&mut s.usage))
            })
            .unwrap_or_default();
        if let Some(id) = id {
            match result {
                Ok(reason) if usage.is_empty() => self.reply(id, json!({"stopReason": reason})),
                Ok(reason) => self.reply(
                    id,
                    json!({"stopReason": reason, "_meta": {"ferris-idea/usage": usage}}),
                ),
                Err(e) => self.fail(id, &e),
            }
        }
    }

    /// Ends Claude Code at once: it changed a file, or may do so, without asking (v2.10 behaviours
    /// 22, 27). The turn ends here with the reason, not when the output closes: a program Claude
    /// Code started can hold that open. The caller reads no further.
    fn end_unasked(&self) {
        if let Some(p) = self.state.lock().ok().and_then(|mut s| s.process.take()) {
            p.kill();
        }
        self.end_turn(Err(Reason::UnaskedChange.sentence()));
    }

    /// Whether the call `id` that reported success changed a file of the workspace although the
    /// person has neither granted the edit right nor allowed this edit. Claude Code's own files
    /// (its plan, its notes) are not the workspace's.
    fn changed_unasked(&self, id: &str) -> bool {
        let Ok(mut s) = self.state.lock() else {
            return true;
        };
        let (file, allowed) = (s.edits.remove(id), s.allowed.remove(id));
        let Some(file) = file.filter(|_| !allowed && !self.options.start.rights.edit) else {
            return false;
        };
        let Ok(root) = std::env::current_dir() else {
            return true;
        };
        let real = |p: PathBuf| p.canonicalize().unwrap_or(p);
        real(root.join(file)).starts_with(real(root))
    }

    /// Claude Code's events into session updates (behaviours 26–30, 33).
    fn events(self: Arc<Self>, earlier: Vec<Output>, rx: Receiver<Output>) {
        let session = self
            .state
            .lock()
            .map(|s| s.session.clone())
            .unwrap_or_default();
        // Claude Code's counts per model of this process so far (v2.14 behaviour 29).
        let mut counted = Default::default();
        let mut earlier = earlier.into_iter();
        while let Some(out) = earlier.next().or_else(|| self.next_output(&rx, &session)) {
            match out {
                Output::Event(Event::Init(init)) => {
                    if let Ok(mut s) = self.state.lock() {
                        s.billed = Some(init.api_key_source != "none");
                    }
                    let expected = self.state.lock().ok().and_then(|s| s.expected.clone());
                    let Some(expected) = expected else { continue };
                    match cs::check_init(&init, &expected) {
                        Ok(InitCheck::Passed) => {
                            if let Ok(mut s) = self.state.lock() {
                                s.checked = true;
                            }
                        }
                        Ok(InitCheck::OtherMode(m)) => {
                            if let Ok(mut s) = self.state.lock() {
                                s.checked = true;
                            }
                            update(
                                &self.out,
                                &session,
                                json!({"sessionUpdate": "current_mode_update", "currentModeId": m}),
                            );
                        }
                        Err(Reason::UnaskedChange) => return self.end_unasked(),
                        Err(reason) => {
                            // Stopped before any tool runs (behaviour 27).
                            if let Some(p) = self.process() {
                                let _ = p.interrupt();
                            }
                            if let Ok(mut s) = self.state.lock() {
                                s.failed = Some(reason);
                            }
                        }
                    }
                }
                Output::Event(Event::Status { mode: Some(m), .. }) => {
                    if !cs::mode_may_run(&m, self.options.start.rights.edit) {
                        return self.end_unasked();
                    }
                    update(
                        &self.out,
                        &session,
                        json!({"sessionUpdate": "current_mode_update", "currentModeId": m}),
                    );
                }
                Output::Event(Event::Text(t)) => update(
                    &self.out,
                    &session,
                    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": t}}),
                ),
                Output::Event(Event::Thinking(n)) => update(
                    &self.out,
                    &session,
                    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": format!("Thinking… (about {n} tokens)\n")}}),
                ),
                Output::Event(Event::Assistant { model, blocks }) => {
                    if !model.is_empty() {
                        self.set_models(|m| m.used = model.clone());
                    }
                    for b in blocks {
                        if let Block::ToolUse { id, name, input } = b {
                            if cs::tool_kind(&name) == ToolKind::Edit
                                && let Ok(mut s) = self.state.lock()
                            {
                                let file = input["file_path"]
                                    .as_str()
                                    .or_else(|| input["notebook_path"].as_str());
                                s.edits.insert(id.clone(), file.unwrap_or("").to_owned());
                            }
                            let mut call = json!({
                                "sessionUpdate": "tool_call",
                                "toolCallId": id,
                                "title": title(&name, &input),
                                "kind": acp_kind(cs::tool_kind(&name)),
                                "status": "pending",
                                "rawInput": input,
                            });
                            if let Some(p) = input["file_path"].as_str() {
                                call["locations"] = json!([{"path": p}]);
                            }
                            update(&self.out, &session, call);
                        }
                    }
                }
                Output::Event(Event::ToolResult {
                    tool_use_id,
                    text,
                    is_error,
                    allowed_by,
                }) => {
                    if self.changed_unasked(&tool_use_id) && !is_error {
                        return self.end_unasked();
                    }
                    let by = allowed_by.map(|a| a.words()).unwrap_or_default();
                    let mut shown: String = text.chars().take(4000).collect();
                    if !by.is_empty() {
                        shown = format!("{by}\n{shown}");
                    }
                    update(
                        &self.out,
                        &session,
                        json!({"sessionUpdate": "tool_call_update", "toolCallId": tool_use_id,
                               "status": if is_error { "failed" } else { "completed" },
                               "content": [{"type": "content", "content": {"type": "text", "text": shown}}]}),
                    );
                }
                Output::Event(Event::RateLimit(l)) => {
                    if let Some(r) = l.reason(crate::claude_plan::utc_time)
                        && let Ok(mut s) = self.state.lock()
                    {
                        s.failed = Some(r);
                    }
                    if let Ok(mut s) = self.state.lock() {
                        let before = s.last_limit.take();
                        s.last_limit = Some(l.after(before));
                    }
                }
                Output::Event(Event::AuthFailed { .. }) => {
                    let signed = crate::claude_plan::sign_in(&self.options.program)
                        .is_some_and(|s| s.is_plan());
                    if let Ok(mut s) = self.state.lock() {
                        s.failed = Some(cs::auth_failure(signed, None));
                    }
                }
                Output::Event(Event::ApiError(t)) => {
                    if let Ok(mut s) = self.state.lock()
                        && s.failed.is_none()
                    {
                        s.failed = Some(Reason::NotAPlan(t.chars().take(500).collect()));
                    }
                }
                Output::Event(Event::Result(mut r)) => {
                    r.keep_own_use(&mut counted);
                    // Without an answer's model, the turn's own count names it (behaviour 30).
                    if let Some(last) = r.models().pop() {
                        self.set_models(|m| {
                            if m.used.is_empty() {
                                m.used = last;
                            }
                        });
                    }
                    // Before the turn's answer: a failed turn's answer carries no figures.
                    let notice = self.state.lock().ok().map(|mut s| {
                        s.usage = usage_entries(&r, s.billed);
                        usage_notice(
                            &session,
                            &s.models.used,
                            &r,
                            s.billed,
                            s.last_limit.as_ref(),
                        )
                    });
                    if let Some(notice) = notice {
                        send(&self.out, notice);
                    }
                    let failed = self.state.lock().ok().and_then(|mut s| s.failed.take());
                    match (failed, r.outcome()) {
                        (Some(reason), _) => self.end_turn(Err(reason.sentence())),
                        (None, Outcome::Done) => self.end_turn(Ok("end_turn")),
                        (None, Outcome::Stopped) => self.end_turn(Ok("cancelled")),
                        (None, Outcome::ApiError) => {
                            self.end_turn(Err("Claude Code's request failed.".into()))
                        }
                        (None, Outcome::Failed(why)) => self.end_turn(Err(format!(
                            "{} ({why})",
                            Reason::ProgramExited(None).sentence()
                        ))),
                    }
                }
                Output::Mismatch(_) => {}
                Output::Ended(code) => {
                    self.end_turn(Err(Reason::ProgramExited(code).sentence()));
                    if let Ok(mut s) = self.state.lock() {
                        s.process = None;
                    }
                    break;
                }
                Output::Event(_) => {}
            }
        }
    }

    /// Asks the host whether Claude Code may use a tool (behaviour 22); the approve tool's
    /// answer text.
    fn approve(&self, arguments: &Value) -> String {
        let Some(a) = cs::approval(arguments) else {
            return cs::deny(Some(
                "Not allowed in Ferris IDEA: the request had another form",
            ));
        };
        if a.is_bridge_tool() {
            return cs::allow(&a.input);
        }
        let (checked, session) = self
            .state
            .lock()
            .map(|s| (s.checked, s.session.clone()))
            .unwrap_or_default();
        if !checked {
            return cs::deny(None);
        }
        let diff = proposed_diff(&a.tool_name, &a.input);
        // v2.10 behaviour 22: without the edit right the person decides on what the card shows.
        let must_show =
            cs::tool_kind(&a.tool_name) == ToolKind::Edit && !self.options.start.rights.edit;
        if must_show && let Ok(mut s) = self.state.lock() {
            // Also when its announcement could not be read: made without an answer, it ends the
            // session (`changed_unasked`).
            let file = a.input["file_path"]
                .as_str()
                .or_else(|| a.input["notebook_path"].as_str());
            s.edits
                .insert(a.tool_use_id.clone(), file.unwrap_or("").to_owned());
        }
        if must_show && !diff.as_ref().is_some_and(shows_change) {
            return cs::deny(Some(NOT_SHOWN));
        }
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        if let Ok(mut s) = self.state.lock() {
            s.waiting.insert(n, tx);
            s.asking += 1;
        }
        let mut call = json!({
            "toolCallId": a.tool_use_id,
            "title": title(&a.tool_name, &a.input),
            "kind": acp_kind(cs::tool_kind(&a.tool_name)),
            "status": "pending",
            "rawInput": a.input,
        });
        if let Some(d) = &diff {
            call["content"] = json!([d]);
        }
        send(
            &self.out,
            json!({"jsonrpc": "2.0", "id": n, "method": "session/request_permission",
                   "params": {"sessionId": session, "toolCall": call, "options": [
                       {"optionId": "allow", "name": "Allow once", "kind": "allow_once"},
                       {"optionId": "deny", "name": "Don't allow", "kind": "reject_once"}]}}),
        );
        // Nothing is allowed by timeout: the answer waits for the person (or Stop's cancel).
        let answer = rx.recv();
        if let Ok(mut s) = self.state.lock() {
            s.asking = s.asking.saturating_sub(1);
        }
        match answer {
            Ok(r)
                if r["outcome"]["outcome"] == "selected" && r["outcome"]["optionId"] == "allow" =>
            {
                if must_show {
                    if proposed_diff(&a.tool_name, &a.input) != diff {
                        return cs::deny(Some(CHANGED_MEANWHILE));
                    }
                    if let Ok(mut s) = self.state.lock() {
                        s.allowed.insert(a.tool_use_id);
                    }
                }
                cs::allow(&a.input)
            }
            Ok(r) if r["outcome"]["outcome"] == "selected" => cs::deny(Some(DECLINED)),
            _ => cs::deny(None),
        }
    }

    /// The `ferris-idea` MCP server Claude Code reaches through `claude-bridge` (behaviour 20).
    #[cfg(unix)]
    fn serve_mcp(self: Arc<Self>, stream: std::os::unix::net::UnixStream) {
        use std::os::unix::net::UnixStream;
        let Ok(write) = stream.try_clone() else {
            return;
        };
        let write = Arc::new(Mutex::new(write));
        let mut read = BufReader::new(stream);
        let mut first = String::new();
        if (&mut read).take(256).read_line(&mut first).is_err()
            || !same_secret(first.trim().as_bytes(), self.token.as_bytes())
        {
            return;
        }
        let answer = |v: Value| {
            if let Ok(mut w) = write.lock() {
                let _ = writeln!(w, "{v}");
                let _ = w.flush();
            }
        };
        // Upstream: the window's bridge, else `ferris-idea mcp <folder>`.
        let upstream: Option<Upstream> = match &self.options.window_bridge {
            Some((socket, token_file)) => (|| {
                let mut s = UnixStream::connect(socket).ok()?;
                let token = std::fs::read_to_string(token_file).ok()?;
                writeln!(s, "{}", token.trim()).ok()?;
                let r = s.try_clone().ok()?;
                Some((
                    Box::new(s) as Box<dyn Write + Send>,
                    Box::new(r) as Box<dyn Read + Send>,
                    None,
                ))
            })(),
            None => (|| {
                let mut child = std::process::Command::new(&self.options.self_program)
                    .arg("mcp")
                    .arg(std::env::current_dir().ok()?)
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .ok()?;
                let w = child.stdin.take()?;
                let r = child.stdout.take()?;
                Some((
                    Box::new(w) as Box<dyn Write + Send>,
                    Box::new(r) as Box<dyn Read + Send>,
                    Some(child),
                ))
            })(),
        };
        let (mut up_write, up_read, child) = match upstream {
            Some((w, r, c)) => (Some(w), Some(r), c),
            None => (None, None, None),
        };
        let lists: Arc<Mutex<Vec<Value>>> = Arc::default();
        // Calls of `agent_permissions` to the server started here, in this process's sandbox.
        let rights: Arc<Mutex<Vec<Value>>> = Arc::default();
        let sandboxed = self.options.window_bridge.is_none();
        let edits = self.options.start.edits();
        let back = up_read.map(|up_read| {
            let write = write.clone();
            let (lists, rights) = (lists.clone(), rights.clone());
            std::thread::spawn(move || {
                for line in BufReader::new(up_read).lines() {
                    let Ok(line) = line else { break };
                    let Ok(mut v) = serde_json::from_str::<Value>(&line) else { continue };
                    let missing = v["error"]["message"]
                        .as_str()
                        .and_then(ferris_idea_core::refused_right)
                        .map(|right| bridge_refusal(right, edits));
                    if let Some(words) = missing {
                        v["error"]["message"] = json!(words);
                    }
                    let answers = |asked: &Mutex<Vec<Value>>| {
                        v.get("id").is_some_and(|id| {
                            let mut l = asked.lock().unwrap_or_else(|e| e.into_inner());
                            let at = l.iter().position(|x| x == id);
                            at.map(|i| l.remove(i)).is_some()
                        })
                    };
                    let (is_list, is_rights) = (answers(&lists), answers(&rights));
                    if is_rights {
                        rights_in_the_sandbox(&mut v, edits);
                    }
                    if is_list
                        && let Some(tools) = v["result"]["tools"].as_array_mut()
                        && !tools.iter().any(|t| t["name"] == "approve")
                    {
                        tools.push(json!({"name": "approve",
                            "description": "Asks the person in Ferris IDEA whether Claude Code may use a tool.",
                            "inputSchema": {"type": "object", "properties": {
                                "tool_name": {"type": "string"}, "input": {"type": "object"},
                                "tool_use_id": {"type": "string"}}, "required": ["tool_name", "input"]}}));
                    }
                    if let Ok(mut w) = write.lock() {
                        if writeln!(w, "{v}").is_err() {
                            break;
                        }
                        let _ = w.flush();
                    }
                }
            })
        });
        for line in read.lines() {
            let Ok(line) = line else { break };
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let id = v.get("id").cloned();
            match v["method"].as_str().unwrap_or_default() {
                "server/discover" => {
                    if let Some(id) = id {
                        answer(
                            json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}}),
                        );
                    }
                    continue;
                }
                "tools/list" => {
                    if let Some(id) = &id {
                        lists
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push(id.clone());
                    }
                }
                "tools/call" if sandboxed && v["params"]["name"] == "agent_permissions" => {
                    let mut l = rights.lock().unwrap_or_else(|e| e.into_inner());
                    l.extend(id.clone());
                }
                "tools/call" if v["params"]["name"] == "approve" => {
                    let me = self.clone();
                    let write = write.clone();
                    let args = v["params"]["arguments"].clone();
                    std::thread::spawn(move || {
                        let text = me.approve(&args);
                        if let (Some(id), Ok(mut w)) = (id, write.lock()) {
                            let _ = writeln!(
                                w,
                                "{}",
                                json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": text}]}})
                            );
                            let _ = w.flush();
                        }
                    });
                    continue;
                }
                _ => {}
            }
            match up_write.as_mut() {
                Some(up) => {
                    if writeln!(up, "{v}").and_then(|_| up.flush()).is_err() {
                        break;
                    }
                }
                // Without the workspace's tools only the approval tool is served.
                None => match (v["method"].as_str().unwrap_or_default(), id) {
                    ("initialize", Some(id)) => {
                        answer(json!({"jsonrpc": "2.0", "id": id, "result": {
                        "protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                        "serverInfo": {"name": "ferris-idea", "version": env!("CARGO_PKG_VERSION")}}}))
                    }
                    ("tools/list", Some(id)) => answer(
                        json!({"jsonrpc": "2.0", "id": id, "result": {"tools": [{"name": "approve",
                        "description": "Asks the person in Ferris IDEA whether Claude Code may use a tool.",
                        "inputSchema": {"type": "object"}}]}}),
                    ),
                    (_, Some(id)) => answer(
                        json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Ferris IDEA's tools are not available"}}),
                    ),
                    _ => {}
                },
            }
        }
        drop(up_write);
        if let Some(mut c) = child {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(b) = back {
            let _ = b.join();
        }
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_dir_all(&self.options.folder);
    }
}

fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn hex_token() -> String {
    ferris_idea_core::random::hex::<32>()
}

fn new_uuid() -> String {
    ferris_idea_core::random::uuid_v4()
}

/// `ferris-idea claude-acp --pipe <socket>`: the `ferris-idea` MCP server as Claude Code starts
/// it — presents the token of `FERRIS_IDEA_BRIDGE_TOKEN` to the adapter's socket and pipes
/// standard input and output through.
#[cfg(unix)]
pub fn pipe(socket: &Path) -> std::io::Result<()> {
    let token = std::env::var("FERRIS_IDEA_BRIDGE_TOKEN")
        .map_err(|_| std::io::Error::other("FERRIS_IDEA_BRIDGE_TOKEN is not set"))?;
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    writeln!(stream, "{token}")?;
    let mut back = stream.try_clone()?;
    let out = std::thread::spawn(move || {
        let _ = std::io::copy(&mut back, &mut std::io::stdout());
    });
    let _ = std::io::copy(&mut std::io::stdin(), &mut stream);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = out.join();
    Ok(())
}

/// Reads `claude-acp`'s arguments: `--program <claude> --folder <dir> --mode <m> --tools
/// agent|chat --rights <edit,run,network> [--ask-edits] [--safe] [--model <m>] [--effort <e>]`.
pub fn options_from(args: &[String], self_program: PathBuf) -> Result<Options, String> {
    let get = |flag: &str| -> Option<String> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let program = PathBuf::from(get("--program").ok_or("--program is missing")?);
    // The sign-in token from the vault, given to this process by the host (behaviour 39).
    crate::claude_plan::take_sign_in_token();
    // The program is checked again here: only the person's own, from no project (behaviour 8).
    let program = crate::claude_plan::check_program(
        &program,
        &crate::claude_plan::project_folders(),
        ferris_idea_core::shell_env::own_account().map(|(u, _)| u),
    )
    .map_err(|r| r.sentence())?;
    crate::claude_plan::version(&program).map_err(|r| r.sentence())?;
    let folder = PathBuf::from(get("--folder").ok_or("--folder is missing")?);
    let mode = get("--mode")
        .as_deref()
        .and_then(Mode::from_reported)
        .unwrap_or(Mode::Manual);
    let rights = get("--rights").unwrap_or_default();
    let has = |r: &str| rights.split(',').any(|x| x == r);
    let tools = if get("--tools").as_deref() == Some("agent") {
        cs::ToolSet::ClaudeAndFerris
    } else {
        cs::ToolSet::FerrisOnly
    };
    let name = |v: Option<String>| -> Result<Option<String>, String> {
        match v {
            Some(v) if !cs::plain_name(&v) => Err(format!("`{v}` is not a plain name")),
            other => Ok(other),
        }
    };
    Ok(Options {
        program,
        self_program,
        folder,
        start: Start {
            session_id: None,
            resume: None,
            mode,
            tools,
            rights: cs::Rights {
                edit: has("edit"),
                run: has("run"),
                network: has("network"),
            },
            config: match get("--config").as_deref() {
                Some("mine") => cs::ConfigUse::Mine,
                Some("both") => cs::ConfigUse::MineAndProject,
                _ => cs::ConfigUse::Nothing,
            },
            safe_mode: args.iter().any(|a| a == "--safe"),
            mcp_config: String::new(),
            // The project's servers only with its configuration allowed (behaviour 23).
            project_mcp: (get("--config").as_deref() == Some("both"))
                .then(|| std::env::current_dir().ok())
                .flatten()
                .map(|d| d.join(".mcp.json"))
                .filter(|f| f.is_file())
                .map(|f| f.display().to_string()),
            model: name(get("--model"))?,
            effort: name(get("--effort"))?,
            ask_edits: args.iter().any(|a| a == "--ask-edits"),
        },
        window_bridge: None,
        limits: Limits::default(),
        needs_sign_in_token: ferris_idea_core::agent_host::claude_adapter::TOKEN_REQUIRED,
    })
}

/// The session's MCP configuration (0600): the server `ferris-idea` as `<self> claude-bridge
/// <socket>` with the token in its environment (behaviour 20).
pub fn write_config(
    folder: &Path,
    program: &Path,
    socket: &Path,
    token: &str,
) -> std::io::Result<PathBuf> {
    let config = json!({"mcpServers": {cs::BRIDGE: {
        "type": "stdio", "command": program, "args": ["claude-acp", "--pipe", socket],
        "env": {"FERRIS_IDEA_BRIDGE_TOKEN": token}}}});
    let file = folder.join("mcp.json");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let mut f = ferris_idea_core::private_fs::open(&file, &mut options)?;
    f.write_all(config.to_string().as_bytes())?;
    Ok(file)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::claude_session::{ConfigUse, Rights, ToolSet};
    use std::os::unix::fs::PermissionsExt;

    /// The adapter's ACP output, one line per message.
    struct Lines(Sender<String>, Vec<u8>);
    impl Write for Lines {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.1.extend_from_slice(b);
            while let Some(i) = self.1.iter().position(|c| *c == b'\n') {
                let line: Vec<u8> = self.1.drain(..=i).collect();
                let _ = self
                    .0
                    .send(String::from_utf8_lossy(&line).trim().to_owned());
            }
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// An adapter on the stand-in `script` with `limits` and the model `haiku` chosen.
    fn adapter_on(tag: &str, script: &str, limits: Limits) -> (Arc<Adapter>, Receiver<String>) {
        adapter_needing(tag, script, limits, false)
    }

    /// [`adapter_on`], needing the sign-in token or not.
    fn adapter_needing(
        tag: &str,
        script: &str,
        limits: Limits,
        needs_sign_in_token: bool,
    ) -> (Arc<Adapter>, Receiver<String>) {
        adapter_with(tag, script, limits, needs_sign_in_token, |_| ())
    }

    /// [`adapter_needing`], its start changed by `change`.
    fn adapter_with(
        tag: &str,
        script: &str,
        limits: Limits,
        needs_sign_in_token: bool,
        change: impl FnOnce(&mut Start),
    ) -> (Arc<Adapter>, Receiver<String>) {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-acp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let claude = dir.join("claude");
        std::fs::write(&claude, script).unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut options = Options {
            program: claude,
            self_program: PathBuf::from("/nonexistent/ferris-idea"),
            folder: dir.join("session"),
            start: Start {
                session_id: None,
                resume: None,
                mode: Mode::Manual,
                tools: ToolSet::FerrisOnly,
                rights: Rights::default(),
                config: ConfigUse::Nothing,
                safe_mode: false,
                mcp_config: String::new(),
                project_mcp: None,
                model: Some("haiku".into()),
                effort: None,
                ask_edits: false,
            },
            window_bridge: None,
            limits,
            needs_sign_in_token,
        };
        change(&mut options.start);
        let (tx, rx) = channel::<String>();
        (Adapter::new(options, Box::new(Lines(tx, Vec::new()))), rx)
    }

    fn next_where(rx: &Receiver<String>, want: &dyn Fn(&Value) -> bool) -> Value {
        loop {
            let l = rx.recv_timeout(Duration::from_secs(10)).expect("in time");
            let v: Value = serde_json::from_str(&l).unwrap();
            if want(&v) {
                return v;
            }
        }
    }

    /// v2.3 AK-27 (behaviour 39): where the token is needed and none was taken, `session/new`
    /// fails with `no_sign_in_token` and the fix, and Claude Code is never started.
    #[test]
    fn without_the_sign_in_token_nothing_starts() {
        if crate::claude_plan::has_sign_in_token() {
            return;
        }
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-acp-token-{}", std::process::id()));
        let ran = dir.join("ran");
        let (adapter, rx) = adapter_needing(
            "token",
            &format!(
                "#!/bin/sh\ntouch {}\nwhile IFS= read -r l; do :; done\n",
                ran.display()
            ),
            Limits::default(),
            true,
        );
        adapter.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}));
        let failed = next_where(&rx, &|v| v["id"] == 2);
        let message = failed["error"]["message"].as_str().unwrap_or_default();
        assert!(
            message.starts_with("no_sign_in_token") && message.contains("claude setup-token"),
            "{failed}"
        );
        assert!(adapter.process().is_none() && !ran.exists());
    }

    /// `no_answer` after the start (behaviour 28): a stand-in that never answers `initialize`
    /// fails `session/new` with the sentence once the limit has passed.
    #[test]
    fn no_first_answer_fails_the_session() {
        let limits = Limits {
            first_answer: Duration::from_millis(200),
            ..Limits::default()
        };
        let (adapter, rx) = adapter_on(
            "mute",
            "#!/bin/sh\nwhile IFS= read -r l; do :; done\n",
            limits,
        );
        adapter.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}));
        let failed = next_where(&rx, &|v| v["id"] == 2);
        assert_eq!(
            failed["error"]["message"],
            "Claude Code did not answer after its start."
        );
        assert!(adapter.process().is_none());
    }

    /// AK-22 (the adapter's part) and `no_answer` in a turn (behaviour 33): answers by Sonnet
    /// with Haiku chosen give the model notice "sonnet-5-5 · chosen: haiku" in the warning style
    /// and [`Adapter::models`]; a model change updates it; a silent turn reports `no_answer`
    /// without ending the turn, and Stop still ends it.
    #[test]
    fn the_model_used_and_a_silent_turn_are_reported() {
        let script = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
  case "$line" in
    *'"subtype":"interrupt"'*) echo '{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"aborted_streaming"}';;
    *'"type":"control_request"'*) echo '{"type":"control_response","response":{"subtype":"success","request_id":"'"$id"'","response":{}}}';;
    *'"type":"user"'*)
      echo '{"type":"system","subtype":"init","session_id":"s","tools":[],"mcp_servers":[{"name":"ferris-idea","status":"connected"}],"permissionMode":"default","apiKeySource":"none","model":"claude-haiku-5-5","claude_code_version":"2.1.334"}'
      echo '{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"text","text":"thinking it over"}]}}';;
  esac
done
"#;
        let limits = Limits {
            silence: Duration::from_millis(300),
            ..Limits::default()
        };
        let (adapter, rx) = adapter_on("model", script, limits);
        adapter.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}));
        let opened = next_where(&rx, &|v| v["id"] == 2);
        assert_eq!(opened["result"]["models"]["currentModelId"], "haiku");
        let session = opened["result"]["sessionId"].as_str().unwrap().to_owned();
        adapter.handle(json!({"jsonrpc": "2.0", "id": 3, "method": "session/prompt", "params": {"sessionId": session, "prompt": [{"type": "text", "text": "hi"}]}}));
        let notice = next_where(&rx, &|v| v["method"] == MODEL_NOTICE);
        assert_eq!(
            notice["params"],
            json!({"sessionId": session, "modelChosen": "haiku", "modelUsed": "claude-sonnet-5-5",
                   "header": "sonnet-5-5 · chosen: haiku", "warning": true})
        );
        assert_eq!(
            adapter.models().header(),
            ("sonnet-5-5 · chosen: haiku".into(), true)
        );
        let silent = next_where(&rx, &|v| v["method"] == FAILURE_NOTICE || v["id"] == 3);
        assert_eq!(silent["params"]["code"], "no_answer", "{silent}");
        assert_eq!(silent["params"]["fix"], "Stop");
        adapter.handle(json!({"jsonrpc": "2.0", "id": 4, "method": "session/set_model", "params": {"sessionId": session, "modelId": "opus"}}));
        let changed = next_where(&rx, &|v| v["method"] == MODEL_NOTICE);
        assert_eq!(changed["params"]["header"], "sonnet-5-5 · chosen: opus");
        adapter.handle(
            json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}}),
        );
        let stopped = next_where(&rx, &|v| v["id"] == 3);
        assert_eq!(stopped["result"]["stopReason"], "cancelled");
    }

    /// SPEC-0344 AK-12: one entry per model with cache tokens counted as input, the estimate in
    /// micro-dollars, billed with an API key only; nothing for a turn without use.
    #[test]
    fn a_turns_use_is_an_estimate_per_model() {
        let r: cs::TurnResult = serde_json::from_str(
            r#"{"subtype":"success","total_cost_usd":0.012,"usage":{"input_tokens":10,"output_tokens":5},"modelUsage":{"claude-haiku-5-5":{"inputTokens":4,"outputTokens":1,"cacheReadInputTokens":2,"costUSD":0.001},"claude-sonnet-5-5":{"inputTokens":6,"outputTokens":4,"costUSD":0.011}}}"#,
        )
        .unwrap();
        let plan = usage_entries(&r, Some(false));
        assert_eq!(plan.len(), 2);
        assert_eq!(
            plan[0],
            json!({"model": "claude-haiku-5-5", "input_tokens": 6, "output_tokens": 1,
                "cost_micros": 1000, "currency": "USD", "estimate": true, "billed": false})
        );
        assert_eq!(plan[1]["cost_micros"], 11_000);
        assert_eq!(usage_entries(&r, Some(true))[1]["billed"], true);
        let nothing: cs::TurnResult = serde_json::from_str(r#"{"subtype":"success"}"#).unwrap();
        assert!(usage_entries(&nothing, None).is_empty());
    }

    /// v2.14 AK-39: Claude Code's counts add up over its process. Three turns in one process, the
    /// second stopped, the third on another model: each turn's figures and its history entries
    /// (which the budget counts) are its own; a turn stopped before a model answered has none.
    #[test]
    fn a_turn_counts_only_its_own_use() {
        let script = r#"#!/bin/sh
turn() { echo '{"type":"result","subtype":"'"$1"'","is_error":'"$2"',"terminal_reason":"'"$3"'","total_cost_usd":'"$4"',"modelUsage":{'"$5"'}}'; }
opus() { printf '"claude-opus-5-5":{"inputTokens":%s,"outputTokens":%s,"cacheReadInputTokens":%s,"cacheCreationInputTokens":0,"costUSD":%s}' "$@"; }
sonnet='"claude-sonnet-5-5":{"inputTokens":2,"outputTokens":4,"cacheReadInputTokens":0,"cacheCreationInputTokens":0,"costUSD":0.25}'
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
  case "$line" in
    *'"type":"control_request"'*) echo '{"type":"control_response","response":{"subtype":"success","request_id":"'"$id"'","response":{}}}'; continue;;
  esac
  echo '{"type":"system","subtype":"init","session_id":"s","tools":[],"mcp_servers":[{"name":"ferris-idea","status":"connected"}],"permissionMode":"default","apiKeySource":"none","claude_code_version":"2.1.341"}'
  case "$line" in
    *first*) turn success false completed 0.5 "$(opus 10 100 1000 0.5)";;
    *second*) turn error_during_execution true aborted_streaming 0.75 "$(opus 12 150 3000 0.75)";;
    *third*) turn success false completed 1 "$(opus 12 150 3000 0.75),$sonnet";;
    *fourth*) turn error_during_execution true aborted_streaming 1 "$(opus 12 150 3000 0.75),$sonnet";;
  esac
done
"#;
        let (adapter, rx) = adapter_on("own-use", script, Limits::default());
        adapter.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}));
        let opened = next_where(&rx, &|v| v["id"] == 2);
        let session = opened["result"]["sessionId"].as_str().unwrap().to_owned();
        let turn = |id: u64, text: &str| {
            say(&adapter, &session, id, text);
            let shown = next_where(&rx, &|v| v["method"] == USAGE_NOTICE);
            let ended = next_where(&rx, &|v| v["id"] == id);
            let figures = |list: &Value, cost: &str| -> Vec<(String, u64, u64, u64)> {
                let list = list.as_array().cloned().unwrap_or_default();
                list.iter()
                    .map(|m| {
                        let n = |k: &str| m[k].as_u64().unwrap();
                        let model = m["model"].as_str().unwrap().to_owned();
                        (model, n("input_tokens"), n("output_tokens"), n(cost))
                    })
                    .collect()
            };
            let shown = figures(&shown["params"]["models"], "cost_micros");
            let kept = figures(&ended["result"]["_meta"][USAGE_META], "cost_micros");
            assert_eq!(shown, kept, "{text}: the window and the history agree");
            shown
        };
        let opus = |i, o, c| vec![("claude-opus-5-5".to_owned(), i, o, c)];
        assert_eq!(turn(3, "first"), opus(1010, 100, 500_000));
        assert_eq!(turn(4, "second"), opus(2002, 50, 250_000));
        assert_eq!(
            turn(5, "third"),
            [("claude-sonnet-5-5".to_owned(), 2, 4, 250_000)]
        );
        assert!(turn(6, "fourth").is_empty());
        adapter.process().unwrap().kill();
    }

    /// v2.14 behaviour 29: an unknown figure has no difference, a count that fell starts anew.
    #[test]
    fn a_turns_own_use_never_invents_a_figure() {
        let mut counted = Default::default();
        let mut own = |usage: &str| {
            let mut r: cs::TurnResult =
                serde_json::from_str(&format!(r#"{{"modelUsage":{{"a":{usage}}}}}"#)).unwrap();
            r.keep_own_use(&mut counted);
            usage_entries(&r, Some(false)).pop().unwrap()
        };
        let use_of = |v: &Value| (v["output_tokens"].clone(), v.get("cost_micros").cloned());
        let first = own(r#"{"inputTokens":4,"outputTokens":10}"#);
        assert_eq!(use_of(&first), (json!(10), None));
        // The price came only now and holds both turns: this turn's is unknown.
        let second = own(r#"{"inputTokens":8,"outputTokens":15,"costUSD":0.5}"#);
        assert_eq!(use_of(&second), (json!(5), None));
        let third = own(r#"{"inputTokens":9,"outputTokens":16,"costUSD":0.75}"#);
        assert_eq!(use_of(&third), (json!(1), Some(json!(250_000))));
        let anew = own(r#"{"inputTokens":2,"outputTokens":3,"costUSD":0.25}"#);
        assert_eq!(use_of(&anew), (json!(3), Some(json!(250_000))));
    }

    /// v2.14 AK-40: the rights as the sandboxed server answers them name no file and no failure.
    #[test]
    fn the_rights_in_the_sandbox_name_no_file_to_repair() {
        let answer = |problem: Value| {
            let text = json!({"allow": [], "file": "/w/agent-permissions.toml",
                "problem": problem, "connections": []});
            json!({"id": 1, "result": {"content": [{"type": "text", "text": text.to_string()}]}})
        };
        let mut unread = answer(json!("Operation not permitted (os error 1)"));
        rights_in_the_sandbox(&mut unread, Edits::Asked);
        let text = unread["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains(r#""allow":[]"#), "{text}");
        assert!(text.contains("nothing to repair"), "{text}");
        assert!(
            text.contains("the person is asked about each change"),
            "{text}"
        );
        assert!(
            !text.contains(".toml") && !text.contains("not permitted"),
            "{text}"
        );
        // Without a file there is nothing to name either; another answer stays as it is.
        let mut none = answer(Value::Null);
        rights_in_the_sandbox(&mut none, Edits::Asked);
        assert_eq!(none, unread);
        let error = json!({"id": 1, "error": {"message": "no"}});
        let mut same = error.clone();
        rights_in_the_sandbox(&mut same, Edits::Asked);
        assert_eq!(same, error);
    }

    /// SPEC-0344 AK-12, SPEC-0348 AK-36: a price Claude Code did not report is left out, a reported
    /// 0 is 0.
    #[test]
    fn a_price_not_reported_is_unknown() {
        let entries = |text: &str| usage_entries(&serde_json::from_str(text).unwrap(), Some(false));
        let e = entries(
            r#"{"subtype":"success","modelUsage":{"a":{"inputTokens":4,"outputTokens":1},"b":{"inputTokens":6,"outputTokens":4,"costUSD":0}}}"#,
        );
        assert_eq!(
            e[0],
            json!({"model": "a", "input_tokens": 4, "output_tokens": 1, "estimate": true,
                "billed": false})
        );
        assert_eq!(e[1]["cost_micros"], 0);
        assert_eq!(e[1]["currency"], "USD");
        let e = entries(r#"{"subtype":"success","usage":{"input_tokens":10,"output_tokens":5}}"#);
        assert_eq!(e.len(), 1);
        assert!(e[0].get("cost_micros").is_none(), "{e:?}");
    }

    /// SPEC-0368 AK-38: every figure reported is sent, a missing one is left out; the newest
    /// report of each window counts, and a reached limit names its reset as a date.
    #[test]
    fn a_turns_notice_leaves_out_what_was_not_reported() {
        let r: cs::TurnResult = serde_json::from_str(
            r#"{"subtype":"success","modelUsage":{"claude-haiku-5-5":{"outputTokens":1},"claude-sonnet-5-5":{"inputTokens":6,"outputTokens":4,"cacheReadInputTokens":2,"cacheCreationInputTokens":3,"costUSD":0.011}}}"#,
        )
        .unwrap();
        let limit = |text: &str| serde_json::from_str::<cs::Limit>(text).unwrap();
        let week = limit(
            r#"{"status":"allowed_warning","rateLimitType":"seven_day","utilization":0.73,"resetsAt":1766930400,"isUsingOverage":true}"#,
        );
        let hours = limit(
            r#"{"status":"rejected","rateLimitType":"five_hour","resetsAt":1766930400,"isUsingOverage":true}"#,
        );
        assert!(
            hours
                .reason(crate::claude_plan::utc_time)
                .unwrap()
                .sentence()
                .contains("until 2025-12-28 14:00 UTC")
        );
        let both = hours.after(Some(week));
        let n = usage_notice("s", "", &r, Some(false), Some(&both));
        assert_eq!(
            n["params"]["models"],
            json!([{"model": "claude-haiku-5-5", "output_tokens": 1, "billed": false},
                {"model": "claude-sonnet-5-5", "input_tokens": 11, "cached_tokens": 2,
                 "output_tokens": 4, "cost_micros": 11_000, "billed": false}])
        );
        assert_eq!(
            n["params"]["limits"],
            json!([{"window": "five_hour", "status": "rejected", "resets_at": 1766930400},
                {"window": "seven_day", "status": "allowed_warning", "used_percent": 73,
                 "resets_at": 1766930400}])
        );
        assert_eq!(n["params"]["extra_usage"], true);
        let nothing: cs::TurnResult = serde_json::from_str(r#"{"subtype":"success"}"#).unwrap();
        let n = usage_notice("s", "", &nothing, None, None);
        assert_eq!(
            (&n["params"]["models"], &n["params"]["limits"]),
            (&json!([]), &json!([]))
        );
    }

    #[test]
    fn diffs_are_made_against_the_file_on_disk() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-acp-diff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.rs");
        std::fs::write(&f, "fn a() {}\nfn a() {}\n").unwrap();
        let p = f.display().to_string();
        let d = proposed_diff(
            "Edit",
            &json!({"file_path": p, "old_string": "a()", "new_string": "b()"}),
        )
        .unwrap();
        assert_eq!(d["newText"], "fn b() {}\nfn a() {}\n");
        assert_eq!(d["oldText"], "fn a() {}\nfn a() {}\n");
        let d = proposed_diff(
            "Edit",
            &json!({"file_path": p, "old_string": "a()", "new_string": "b()", "replace_all": true}),
        )
        .unwrap();
        assert_eq!(d["newText"], "fn b() {}\nfn b() {}\n");
        let n = dir.join("new.rs").display().to_string();
        let d = proposed_diff("Write", &json!({"file_path": n, "content": "x"})).unwrap();
        assert!(d["oldText"].is_null() && d["newText"] == "x");
        assert!(proposed_diff("Bash", &json!({"command": "ls"})).is_none());
        assert_eq!(title("Bash", &json!({"command": "ls -la"})), "Bash ls -la");
        assert_eq!(
            title("mcp__ferris-idea__read_file", &json!({"path": "a"})),
            "read_file a"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// v2.10: nothing is shown as another change than it is: a file that is no text is never a new
    /// one, a notebook's diff is its cell's, and a side longer than a card keeps is not shown.
    #[test]
    fn a_change_is_shown_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-acp-show-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = |n: &str| dir.join(n).display().to_string();
        std::fs::write(path("bin"), [0xff, 0xfe, 0x00]).unwrap();
        assert!(
            proposed_diff("Write", &json!({"file_path": path("bin"), "content": "x"})).is_none()
        );
        std::fs::write(
            path("n.ipynb"),
            r#"{"cells":[{"id":"a","source":["x = 1\n","y = 2"]},{"source":"z"}]}"#,
        )
        .unwrap();
        let cell = |input: Value| {
            let mut input = input;
            input["notebook_path"] = json!(path("n.ipynb"));
            proposed_diff("NotebookEdit", &input).map(|d| {
                let side = |k: &str| d[k].as_str().unwrap_or("(none)").to_owned();
                (side("oldText"), side("newText"))
            })
        };
        let pair = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(
            cell(json!({"cell_id": "a", "new_source": "x = 3"})),
            pair("x = 1\ny = 2", "x = 3")
        );
        assert_eq!(
            cell(json!({"cell_id": "cell-1", "edit_mode": "delete", "new_source": "kept?"})),
            pair("z", "")
        );
        assert_eq!(
            cell(json!({"edit_mode": "insert", "new_source": "new"})),
            pair("", "new")
        );
        assert_eq!(cell(json!({"cell_id": "gone", "new_source": "x"})), None);
        let long = "x".repeat(ferris_idea_core::agent_host::DIFF_SIDE_CHARS + 1);
        for (old, new, shown) in [
            (json!(null), json!(""), true),
            (json!("a"), json!("b"), true),
            (json!("a"), json!("a"), false),
            (json!("a"), json!(long), false),
            (json!(long), json!("a"), false),
        ] {
            assert_eq!(
                shows_change(&json!({"oldText": old, "newText": new})),
                shown
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// v2.10 AK-36: what Claude Code reads for a missing right names no file and says what works.
    #[test]
    fn a_missing_right_is_said_without_a_file_to_edit() {
        let refusal = ferris_idea_core::AgentPermissions::default()
            .refusal(ferris_idea_core::Grant::Write, Path::new("/w/tree"));
        let right = ferris_idea_core::refused_right(&refusal).unwrap();
        let asked = bridge_refusal(right, Edits::Asked);
        assert!(asked.contains("Use your Edit or Write tool"), "{asked}");
        let off = bridge_refusal(right, Edits::Off);
        assert!(off.contains("can't be changed in this session"), "{off}");
        let run = bridge_refusal("run", Edits::Asked);
        for text in [asked, off, run] {
            assert!(
                !text.contains(".toml") && !text.contains("/w/tree"),
                "{text}"
            );
        }
    }

    /// Claude Code as a stand-in that answers control requests, notes every line it reads in
    /// `$DIR/lines` and, by the prompt's word, goes to another mode or edits without a question.
    const UNASKING: &str = r#"#!/bin/sh
init='{"type":"system","subtype":"init","session_id":"s","tools":["Edit"],"mcp_servers":[{"name":"ferris-idea","status":"connected"}],"permissionMode":"default","apiKeySource":"none","claude_code_version":"2.1.334"}'
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$0.lines"
  id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
  case "$line" in
    *'"type":"control_request"'*) echo '{"type":"control_response","response":{"subtype":"success","request_id":"'"$id"'","response":{}}}';;
    *switched*) echo "$init"; echo '{"type":"system","subtype":"status","permissionMode":"acceptEdits"}'; sleep 30;;
    *begun*) printf '%s\n' "$init" | sed 's/"default"/"acceptEdits"/'; sleep 30;;
    *unasked*) echo "$init"
      echo '{"type":"assistant","message":{"model":"m","content":[{"type":"tool_use","id":"e1","name":"Edit","input":{"file_path":"src/lib.rs","old_string":"a","new_string":"b"}}]}}'
      echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"e1","content":"done","is_error":false}]}}'; sleep 30;;
    *'"type":"user"'*) echo "$init"; echo '{"type":"assistant","message":{"model":"m","content":[{"type":"text","text":"ready"}]}}';;
  esac
done
"#;

    /// An adapter on [`UNASKING`] without the edit right, its session open; the session's id.
    fn asking(tag: &str) -> (Arc<Adapter>, Receiver<String>, String) {
        let (adapter, rx) = adapter_with(tag, UNASKING, Limits::default(), false, |s| {
            s.tools = ToolSet::ClaudeAndFerris;
            s.ask_edits = true;
        });
        adapter.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}));
        let opened = next_where(&rx, &|v| v["id"] == 2);
        let session = opened["result"]["sessionId"].as_str().unwrap().to_owned();
        (adapter, rx, session)
    }

    fn say(adapter: &Arc<Adapter>, session: &str, id: u64, text: &str) {
        adapter.handle(json!({"jsonrpc": "2.0", "id": id, "method": "session/prompt", "params": {"sessionId": session, "prompt": [{"type": "text", "text": text}]}}));
    }

    /// v2.10 AK-35, AK-37 at the adapter: without the edit right each edit is asked with its diff
    /// and allowed one time; one that cannot be shown, or whose file changed while it was asked,
    /// is denied; Edits without asking is refused before it reaches Claude Code.
    #[test]
    fn without_the_edit_right_every_edit_is_asked() {
        let (adapter, rx, session) = asking("asked");
        let file = adapter.options.program.with_file_name("util.cpp");
        std::fs::write(&file, "int a();\n").unwrap();
        let edit = |id: &str, from: &str| {
            json!({"tool_name": "Edit", "tool_use_id": id, "input":
                {"file_path": file, "old_string": from, "new_string": "int b();"}})
        };
        // Before the turn's init passed, nothing is asked.
        assert!(adapter.approve(&edit("t0", "int a();")).contains("deny"));
        say(&adapter, &session, 3, "hello");
        next_where(&rx, &|v| {
            v["params"]["update"]["content"]["text"] == "ready" || v["method"] == MODEL_NOTICE
        });

        let answer = |call: Value, option: &str, meanwhile: &dyn Fn()| {
            let me = adapter.clone();
            let waiting = std::thread::spawn(move || me.approve(&call));
            let ask = next_where(&rx, &|v| v["method"] == "session/request_permission");
            meanwhile();
            adapter.handle(json!({"jsonrpc": "2.0", "id": ask["id"], "result": {"outcome": {"outcome": "selected", "optionId": option}}}));
            (ask, waiting.join().unwrap())
        };
        let (ask, said) = answer(edit("t1", "int a();"), "allow", &|| ());
        assert_eq!(
            ask["params"]["toolCall"]["content"][0]["newText"],
            "int b();\n"
        );
        assert!(said.contains(r#""behavior":"allow""#), "{said}");
        let (_, said) = answer(edit("t2", "int a();"), "deny", &|| ());
        assert!(said.contains(r#""behavior":"deny""#), "{said}");
        // v2.14: Claude Code reads that the person decided, not that something failed.
        assert!(said.contains("The person chose Don't allow"), "{said}");
        let (_, said) = answer(edit("t3", "int a();"), "allow", &|| {
            std::fs::write(&file, "int a();\nint c();\n").unwrap()
        });
        assert!(said.contains("the file changed while"), "{said}");
        // Each asked edit is known by its id without Claude Code's own announcement of the call.
        {
            let s = adapter.state.lock().unwrap();
            assert!(s.edits.contains_key("t2") && !s.allowed.contains("t2"));
        }
        // No card for what cannot be shown: this returns without an answer of the person.
        let said = adapter.approve(&edit("t4", "not in the file"));
        assert!(said.contains("could not show this one"), "{said}");

        adapter.handle(json!({"jsonrpc": "2.0", "id": 9, "method": "session/set_mode", "params": {"sessionId": session, "modeId": "acceptEdits"}}));
        let refused = next_where(&rx, &|v| v["id"] == 9);
        assert_eq!(refused["error"]["message"], cs::NO_UNASKED_EDITS);
        adapter.handle(json!({"jsonrpc": "2.0", "id": 10, "method": "session/set_mode", "params": {"sessionId": session, "modeId": "plan"}}));
        assert!(next_where(&rx, &|v| v["id"] == 10)["error"].is_null());
        let lines = PathBuf::from(format!("{}.lines", adapter.options.program.display()));
        let end = Instant::now() + Duration::from_secs(10);
        let read = || std::fs::read_to_string(&lines).unwrap_or_default();
        while !read().contains(r#""mode":"plan""#) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(read().contains(r#""mode":"plan""#), "{}", read());
        assert!(!read().contains("acceptEdits"), "{}", read());
        adapter.process().unwrap().kill();
    }

    /// v2.10 AK-37: a Claude Code that goes to Edits without asking by itself, starts a turn in
    /// it, or reports an edit nobody allowed, is ended at once with the reason.
    #[test]
    fn a_change_without_a_question_ends_the_session() {
        for word in ["switched", "begun", "unasked"] {
            let (adapter, rx, session) = asking(word);
            let process = adapter.process().unwrap();
            say(&adapter, &session, 3, word);
            let ended = next_where(&rx, &|v| v["id"] == 3);
            assert_eq!(
                ended["error"]["message"],
                Reason::UnaskedChange.sentence(),
                "{word}"
            );
            assert!(!process.running(), "{word}");
            assert!(adapter.process().is_none(), "{word}");
        }
    }

    /// The host's ACP in, Claude Code's stream-json out: a turn with text, a tool call and its
    /// result, the end of the turn; Stop as `cancelled`; an approval through the adapter's MCP
    /// socket asks the host and answers allow (AK-11, AK-12, AK-17 through ACP).
    #[test]
    fn a_plan_session_speaks_acp() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-acp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let claude = dir.join("claude");
        std::fs::write(
            &claude,
            r#"#!/bin/sh
while IFS= read -r line; do
  case "$line" in
    *'"subtype":"initialize"'*) id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/'); echo '{"type":"control_response","response":{"subtype":"success","request_id":"'"$id"'","response":{}}}';;
    *'"subtype":"interrupt"'*) echo '{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"aborted_streaming"}';;
    *'"type":"user"'*)
      echo '{"type":"system","subtype":"init","session_id":"s","tools":[],"mcp_servers":[{"name":"ferris-idea","status":"connected"}],"permissionMode":"default","apiKeySource":"none","claude_code_version":"2.1.334"}'
      echo '{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"Hello"}}}'
      echo '{"type":"assistant","message":{"model":"claude-haiku-5-5","content":[{"type":"tool_use","id":"t1","name":"mcp__ferris-idea__read_file","input":{"path":"a.txt"}}]}}'
      echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"text","is_error":false}]},"tool_result_meta":[{"permission_decision":{"decision":"accept","source":"user_temporary"}}]}'
      echo '{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","utilization":0.1}}'
      case "$line" in *wait*) ;; *) echo '{"type":"result","subtype":"success","is_error":false,"terminal_reason":"completed","total_cost_usd":0.01}';; esac;;
  esac
done
"#,
        )
        .unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        let options = Options {
            program: claude,
            self_program: PathBuf::from("/nonexistent/ferris-idea"),
            folder: dir.join("session"),
            start: Start {
                session_id: None,
                resume: None,
                mode: Mode::Manual,
                tools: ToolSet::FerrisOnly,
                rights: Rights::default(),
                config: ConfigUse::Nothing,
                safe_mode: false,
                mcp_config: String::new(),
                project_mcp: None,
                model: None,
                effort: None,
                ask_edits: false,
            },
            window_bridge: None,
            limits: Limits::default(),
            needs_sign_in_token: false,
        };
        let (out_tx, out_rx) = channel::<String>();
        let adapter = Adapter::new(options, Box::new(Lines(out_tx, Vec::new())));
        let next = |want: &dyn Fn(&Value) -> bool| -> Value {
            loop {
                let l = out_rx
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .expect("in time");
                let v: Value = serde_json::from_str(&l).unwrap();
                if want(&v) {
                    return v;
                }
            }
        };
        adapter.handle(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1}}));
        assert_eq!(next(&|v| v["id"] == 1)["result"]["protocolVersion"], 1);
        adapter.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": "/", "mcpServers": []}}));
        let opened = next(&|v| v["id"] == 2);
        let session = opened["result"]["sessionId"].as_str().unwrap().to_owned();
        assert!(session.starts_with("claude-plan-"));
        assert_eq!(opened["result"]["modes"]["currentModeId"], "manual");
        adapter.handle(json!({"jsonrpc": "2.0", "id": 3, "method": "session/prompt", "params": {"sessionId": session, "prompt": [{"type": "text", "text": "hi"}]}}));
        let text = next(&|v| v["params"]["update"]["sessionUpdate"] == "agent_message_chunk");
        assert_eq!(text["params"]["update"]["content"]["text"], "Hello");
        let call = next(&|v| v["params"]["update"]["sessionUpdate"] == "tool_call");
        assert_eq!(call["params"]["update"]["title"], "read_file a.txt");
        let result = next(&|v| v["params"]["update"]["sessionUpdate"] == "tool_call_update");
        assert!(
            result["params"]["update"]["content"][0]["content"]["text"]
                .as_str()
                .unwrap()
                .starts_with("allowed by you")
        );
        // The turn's use and the limit before the answer, no tokens where none were reported
        // (SPEC-0368 AK-38).
        let usage = next(&|v| {
            let update = &v["params"]["update"]["sessionUpdate"];
            assert_ne!(
                update, "agent_thought_chunk",
                "no figures among the thoughts"
            );
            v["method"] == USAGE_NOTICE
        });
        assert_eq!(
            usage["params"],
            json!({"sessionId": session,
                "models": [{"model": "claude-haiku-5-5", "cost_micros": 10_000, "billed": false}],
                "limits": [{"window": "five_hour", "status": "allowed", "used_percent": 10}],
                "extra_usage": false})
        );
        let ended = next(&|v| v["id"] == 3);
        assert_eq!(ended["result"]["stopReason"], "end_turn");
        // The turn's estimate goes with the answer, not billed under the plan (SPEC-0344 b. 29).
        assert_eq!(
            ended["result"]["_meta"][USAGE_META],
            json!([{"model": "claude", "input_tokens": 0, "output_tokens": 0, "cost_micros": 10_000,
                "currency": "USD", "estimate": true, "billed": false}])
        );

        // An approval: through the adapter's socket, as Claude Code's bridge would.
        let socket = dir.join("session/adapter.sock");
        let token = adapter.token.clone();
        let mut s = std::os::unix::net::UnixStream::connect(&socket).unwrap();
        writeln!(s, "{token}").unwrap();
        writeln!(
            s,
            r#"{{"jsonrpc":"2.0","id":9,"method":"server/discover"}}"#
        )
        .unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        assert!(l.contains("-32601"), "{l}");
        writeln!(s, r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"approve","arguments":{{"tool_name":"Bash","input":{{"command":"touch b"}},"tool_use_id":"t2"}}}}}}"#).unwrap();
        let ask = next(&|v| v["method"] == "session/request_permission");
        assert_eq!(ask["params"]["toolCall"]["kind"], "execute");
        adapter.handle(json!({"jsonrpc": "2.0", "id": ask["id"], "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}}));
        l.clear();
        r.read_line(&mut l).unwrap();
        assert!(l.contains(r#"\"behavior\":\"allow\""#), "{l}");

        // Stop: the turn ends as cancelled, the process stays.
        adapter.handle(json!({"jsonrpc": "2.0", "id": 4, "method": "session/prompt", "params": {"sessionId": session, "prompt": [{"type": "text", "text": "wait"}]}}));
        next(&|v| v["params"]["update"]["sessionUpdate"] == "tool_call");
        adapter.handle(
            json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}}),
        );
        assert_eq!(next(&|v| v["id"] == 4)["result"]["stopReason"], "cancelled");
        assert!(adapter.process().is_some_and(|p| p.running()));
        let _ = std::fs::remove_dir_all(dir);
    }
}
