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

use std::collections::HashMap;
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
    self as cs, Block, Event, Expected, InitCheck, Mode, Outcome, Start, ToolKind,
};

/// The ACP protocol version spoken.
pub const PROTOCOL_VERSION: u64 = 1;
/// The models offered in the model popup (behaviour 18); free text is accepted too.
pub const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
/// The ACP extension notification with the session's models (behaviour 30): `sessionId`,
/// `modelChosen`, `modelUsed`, `header` (the header's text) and `warning` (drawn in the warning
/// style). Sent whenever one of the two changes; hosts that do not know it ignore it.
pub const MODEL_NOTICE: &str = "_ferris-idea/model";
/// The ACP extension notification of a failure that does not end the turn (behaviour 33):
/// `sessionId`, `code`, `sentence`, `fix`.
pub const FAILURE_NOTICE: &str = "_ferris-idea/failure";
/// The key in the `_meta` of a `session/prompt` answer that carries the turn's use per model
/// (`SPEC-0344` v5 behaviour 29): `model`, `input_tokens` (with the cache's),
/// `output_tokens`, `cost_micros` and `currency` of Claude Code's API-price estimate,
/// `estimate: true`, and `billed` (`false` under the plan, `true` with an API key).
pub const USAGE_META: &str = ferris_idea_core::agent_host::USAGE_META;

/// The [`USAGE_META`] entries of a turn's `result`; none when it reports no use. `billed` is
/// whether the session runs on an API key (`init.apiKeySource` not `none`).
pub fn usage_entries(r: &cs::TurnResult, billed: Option<bool>) -> Vec<Value> {
    let entry = |model: &str, t: &cs::Tokens, usd: f64| {
        json!({
            "model": model,
            "input_tokens": t.input_tokens + t.cache_creation_input_tokens + t.cache_read_input_tokens,
            "output_tokens": t.output_tokens,
            "cost_micros": (usd.max(0.0) * 1e6).round() as u64,
            "currency": "USD",
            "estimate": true,
            "billed": billed,
        })
    };
    if r.model_usage.is_empty() {
        let none = r.usage == cs::Tokens::default() && r.total_cost_usd <= 0.0;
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
    let old = std::fs::read_to_string(path).ok();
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
        "NotebookEdit" => input["new_source"].as_str()?.to_owned(),
        _ => return None,
    };
    Some(json!({"type": "diff", "path": path, "oldText": old, "newText": new}))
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
    last_limit: Option<String>,
    /// The turn's [`USAGE_META`] entries, for its answer.
    usage: Vec<Value>,
    /// Whether the session's use is billed: `init.apiKeySource` `none` is the plan.
    billed: Option<bool>,
    /// Requests this adapter sent to the host, waiting for their answers.
    waiting: HashMap<u64, Sender<Value>>,
    /// The turn's tool calls, by id: their name, for the result rows.
    tools: HashMap<String, String>,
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
        std::fs::create_dir_all(&o.folder).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&o.folder, std::fs::Permissions::from_mode(0o700));
        }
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
                return Err(reason.sentence());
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

    /// Claude Code's events into session updates (behaviours 26–30, 33).
    fn events(self: Arc<Self>, earlier: Vec<Output>, rx: Receiver<Output>) {
        let session = self
            .state
            .lock()
            .map(|s| s.session.clone())
            .unwrap_or_default();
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
                            if let Ok(mut s) = self.state.lock() {
                                s.tools.insert(id.clone(), name.clone());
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
                    let line = l.summary(|t| format!("{t}"));
                    if let Some(r) = l.reason(|t| format!("{t}"))
                        && let Ok(mut s) = self.state.lock()
                    {
                        s.failed = Some(r);
                    }
                    if let Ok(mut s) = self.state.lock() {
                        s.last_limit = Some(line);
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
                Output::Event(Event::Result(r)) => {
                    // Without an answer's model, the turn's own count names it (behaviour 30).
                    if let Some(last) = r.models().pop() {
                        self.set_models(|m| {
                            if m.used.is_empty() {
                                m.used = last;
                            }
                        });
                    }
                    if let Ok(mut s) = self.state.lock() {
                        s.usage = usage_entries(&r, s.billed);
                    }
                    let failed = self.state.lock().ok().and_then(|mut s| s.failed.take());
                    let limit = self.state.lock().ok().and_then(|s| s.last_limit.clone());
                    if let Some(l) = limit {
                        // The limit and the estimate as Claude Code reports them (behaviour 29).
                        update(
                            &self.out,
                            &session,
                            json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text",
                                "text": format!("Plan: {l}; API-price estimate {:.4} USD — your plan is not billed per token\n", r.total_cost_usd)}}),
                        );
                    }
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
        if let Some(d) = proposed_diff(&a.tool_name, &a.input) {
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
                cs::allow(&a.input)
            }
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
        let back = up_read.map(|up_read| {
            let write = write.clone();
            let lists = lists.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(up_read).lines() {
                    let Ok(line) = line else { break };
                    let Ok(mut v) = serde_json::from_str::<Value>(&line) else { continue };
                    let is_list = v.get("id").is_some_and(|id| {
                        let mut l = lists.lock().unwrap_or_else(|e| e.into_inner());
                        let at = l.iter().position(|x| x == id);
                        at.map(|i| l.remove(i)).is_some()
                    });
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
/// agent|chat --rights <edit,run,network> [--safe] [--model <m>] [--effort <e>]`.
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(&file)?;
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
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-acp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let claude = dir.join("claude");
        std::fs::write(&claude, script).unwrap();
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
                model: Some("haiku".into()),
                effort: None,
            },
            window_bridge: None,
            limits,
            needs_sign_in_token,
        };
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
        let limit = next(&|v| v["params"]["update"]["sessionUpdate"] == "agent_thought_chunk");
        assert!(
            limit
                .to_string()
                .contains("within limits — 10 % of the 5-hour limit used"),
            "{limit}"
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
