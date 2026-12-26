//! Debugging a run configuration on the paired host (`SPEC-0326` v5 behaviours 34 to 38): the
//! host starts the adapter (`dap.plan`, `dap.start`) and relays its messages unchanged on one
//! session stream; the core speaks the Debug Adapter Protocol on it. The host checks the right
//! `debug` on every request and refuses an untrusted project.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_session::ErrorCode;
use serde_json::{Value, json};

use crate::{MobileError, RemoteProject, lock};

/// How long a request waits for the adapter's answer.
const REQUEST_LIMIT: Duration = Duration::from_secs(30);
/// The largest DAP message taken (behaviour 38).
const MAX_MESSAGE: usize = 8 << 20;
/// The program's output kept between two `state` calls.
const MAX_OUTPUT: usize = 1 << 20;
/// Characters of a value shown (behaviour 36).
const MAX_VALUE: usize = 1000;
/// Frames of a stopped thread listed.
const MAX_FRAMES: u32 = 100;
/// Own bytes kept to send again after a resume.
const MAX_SENT: usize = 4 << 20;

/// A line breakpoint in a project file.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Breakpoint {
    /// Path in the project.
    pub path: String,
    /// Line, from 1.
    pub line: u32,
}

/// What the adapter made of a breakpoint.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BreakpointState {
    /// The line it is on, from 1 (the adapter may move it).
    pub line: u32,
    /// The adapter could place it.
    pub verified: bool,
    /// Why not, if it says.
    pub message: Option<String>,
}

/// One frame of a stopped thread.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct StackFrame {
    /// The adapter's id, for [`RemoteDebug::variables`].
    pub id: i64,
    /// Function or method.
    pub name: String,
    /// Path in the project; `None` for a frame outside it.
    pub path: Option<String>,
    /// The host's path, for a frame outside the project.
    pub host_path: Option<String>,
    /// Line, from 1.
    pub line: u32,
}

/// Where the debug session is.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DebugState {
    /// Starting: the adapter is being configured.
    Starting,
    /// The program runs.
    Running,
    /// A thread stopped.
    Stopped {
        /// Why: `breakpoint`, `step`, `pause`, `exception`, …
        reason: String,
        /// The adapter's text for an exception, if any.
        text: Option<String>,
        /// The stopped thread.
        thread: i64,
        /// Its stack, innermost first.
        frames: Vec<StackFrame>,
    },
    /// The session ended.
    Ended {
        /// The program's exit code, if the adapter said.
        exit_code: Option<i32>,
        /// Why, when it was not the program's own end.
        reason: Option<String>,
    },
}

/// The state and what the program printed since the last call.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DebugUpdate {
    /// Where the session is.
    pub state: DebugState,
    /// Output of the program and the adapter since the last call.
    pub output: String,
}

/// A variable or member.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Variable {
    /// Its name.
    pub name: String,
    /// The adapter's display text, at most 1000 characters.
    pub value: String,
    /// Its type, if the adapter says.
    pub type_name: Option<String>,
    /// Non-zero when it has members: pass it to [`RemoteDebug::children`].
    pub reference: i64,
}

/// A scope of a frame with its variables.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Scope {
    /// `Locals`, `Globals`, …
    pub name: String,
    /// Its variables.
    pub variables: Vec<Variable>,
}

/// The kinds this slice debugs from the phone and their adapters (behaviour 34).
fn adapter_for(kind: &str) -> Option<&'static str> {
    match kind {
        "python" => Some("debugpy"),
        "native" => Some("lldb-dap"),
        _ => None,
    }
}

/// The `launch` arguments for a plan of `dap.plan`, as the desktop sends them.
fn launch_arguments(plan: &Value) -> Value {
    if plan["kind"] == "native" {
        let env: Vec<String> = plan["env"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()))
                    .collect()
            })
            .unwrap_or_default();
        return json!({
            "program": plan["program"], "args": plan["args"], "cwd": plan["cwd"],
            "env": env, "stopOnEntry": false,
        });
    }
    let mut a = json!({
        "type": "python", "request": "launch", "program": plan["program"],
        "args": plan["args"], "cwd": plan["cwd"], "env": plan["env"],
        "console": "internalConsole", "justMyCode": true, "stopOnEntry": false,
    });
    if let Some(python) = plan["interpreter"].as_str().filter(|p| !p.is_empty()) {
        a["python"] = json!(python);
    }
    a
}

struct Dap {
    stream: u32,
    generation: u64,
    epoch: u64,
    /// Bytes of the adapter's output read so far, for `dap.attach` after a resume.
    read_at: u64,
    /// What arrived and is not a whole message yet.
    buffer: Vec<u8>,
    /// Own bytes sent, from `sent_base` on, for a resend after a resume.
    sent: Vec<u8>,
    sent_base: u64,
    seq: i64,
    responses: HashMap<i64, Value>,
    events: VecDeque<Value>,
    state: DebugState,
    output: String,
    exit_code: Option<i32>,
    /// The adapter answered `initialized`.
    initialized: bool,
}

/// A debug session started from the phone.
#[derive(uniffi::Object)]
pub struct RemoteDebug {
    project: Arc<RemoteProject>,
    /// The host's id of the adapter session.
    session: String,
    /// The project's folder on the host, for paths.
    root: String,
    dap: Mutex<Dap>,
}

#[uniffi::export]
impl RemoteProject {
    /// Debugs the run configuration `name` on the host with `breakpoints` (right `debug`).
    pub fn start_debug(
        self: Arc<Self>,
        name: String,
        breakpoints: Vec<Breakpoint>,
    ) -> Result<Arc<RemoteDebug>, MobileError> {
        let plan = self.session().call("dap.plan", json!({ "name": name }))?;
        let kind = plan["kind"].as_str().unwrap_or_default().to_owned();
        let adapter = adapter_for(&kind).ok_or_else(|| {
            MobileError::Remote(format!(
                "{name} is a {kind} program; the phone debugs Python and native programs, \
                 debug this one from the desktop for now"
            ))
        })?;
        // The name lets the host look for the adapter beside the configuration's interpreter.
        let mut params = json!({ "adapter": adapter, "mode": "launch", "name": name });
        if let Some(p) = plan["prepare"].as_str().filter(|p| !p.trim().is_empty()) {
            params["prepare"] = json!(p);
        }
        let started = self.session().call("dap.start", params)?;
        let stream = started["stream"]
            .as_u64()
            .and_then(|s| u32::try_from(s).ok())
            .ok_or_else(|| MobileError::Remote("the host sent no debug stream".to_owned()))?;
        if let Some(c) = self.session().connection() {
            c.open_sending(stream);
        }
        let root = plan["root"]
            .as_str()
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_owned();
        let debug = Arc::new(RemoteDebug {
            session: started["session"].as_str().unwrap_or_default().to_owned(),
            root,
            dap: Mutex::new(Dap {
                stream,
                generation: self.generation.load(Ordering::SeqCst),
                epoch: self.epoch.load(Ordering::SeqCst),
                read_at: 0,
                buffer: Vec::new(),
                sent: Vec::new(),
                sent_base: 0,
                seq: 0,
                responses: HashMap::new(),
                events: VecDeque::new(),
                state: DebugState::Starting,
                output: started["prepared"].as_str().unwrap_or_default().to_owned(),
                exit_code: None,
                initialized: false,
            }),
            project: self,
        });
        if let Err(e) = debug.configure(adapter, &launch_arguments(&plan), &breakpoints) {
            let _ = debug.stop();
            return Err(e);
        }
        Ok(debug)
    }
}

#[uniffi::export]
impl RemoteDebug {
    /// The state, after waiting up to `wait_ms` for news, and the output since the last call.
    pub fn state(&self, wait_ms: u32) -> Result<DebugUpdate, MobileError> {
        let mut d = lock(&self.dap);
        let deadline = Instant::now() + Duration::from_millis(wait_ms.into());
        let before = d.state.clone();
        loop {
            self.pump(&mut d, Duration::from_millis(50))?;
            self.handle_events(&mut d)?;
            if d.state != before || !d.output.is_empty() || Instant::now() >= deadline {
                break;
            }
        }
        Ok(DebugUpdate {
            state: d.state.clone(),
            output: std::mem::take(&mut d.output),
        })
    }

    /// Continues the stopped thread (DAP `continue`; `continue` is a keyword in Swift and Kotlin).
    pub fn resume(&self) -> Result<(), MobileError> {
        self.step("continue")
    }

    /// Steps over the current line.
    pub fn step_over(&self) -> Result<(), MobileError> {
        self.step("next")
    }

    /// Steps into the call on the current line.
    pub fn step_into(&self) -> Result<(), MobileError> {
        self.step("stepIn")
    }

    /// Steps out of the current function.
    pub fn step_out(&self) -> Result<(), MobileError> {
        self.step("stepOut")
    }

    /// Pauses the running program.
    pub fn pause(&self) -> Result<(), MobileError> {
        let mut d = lock(&self.dap);
        let thread = match &d.state {
            DebugState::Stopped { thread, .. } => *thread,
            _ => {
                let v = self.request(&mut d, "threads", json!({}))?;
                v["body"]["threads"][0]["id"].as_i64().unwrap_or(1)
            }
        };
        self.request(&mut d, "pause", json!({ "threadId": thread }))?;
        Ok(())
    }

    /// The host's name for it, as [`crate::RunningWork::id`].
    pub fn id(&self) -> String {
        self.session.clone()
    }

    /// Ends the program and the adapter on the host.
    pub fn stop(&self) -> Result<(), MobileError> {
        {
            let mut d = lock(&self.dap);
            if !matches!(d.state, DebugState::Ended { .. }) {
                if let Ok(seq) =
                    self.send(&mut d, "disconnect", json!({ "terminateDebuggee": true }))
                {
                    let _ = self.wait_for(&mut d, seq, Duration::from_secs(3));
                }
                d.state = DebugState::Ended {
                    exit_code: d.exit_code,
                    reason: Some("stopped".to_owned()),
                };
            }
        }
        match self
            .project
            .session()
            .call("dap.stop", json!({ "session": self.session }))
        {
            Ok(_) => Ok(()),
            Err(e) if e.code == ErrorCode::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Replaces the breakpoints of the project file `path` (behaviour 35).
    pub fn set_breakpoints(
        &self,
        path: String,
        lines: Vec<u32>,
    ) -> Result<Vec<BreakpointState>, MobileError> {
        let mut d = lock(&self.dap);
        self.breakpoints(&mut d, &path, &lines)
    }

    /// The scopes of `frame` with their variables (behaviour 36).
    pub fn variables(&self, frame: i64) -> Result<Vec<Scope>, MobileError> {
        let mut d = lock(&self.dap);
        let scopes = self.request(&mut d, "scopes", json!({ "frameId": frame }))?;
        let mut out = Vec::new();
        for s in scopes["body"]["scopes"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            let reference = s["variablesReference"].as_i64().unwrap_or(0);
            let variables = if reference > 0 {
                self.members(&mut d, reference)?
            } else {
                Vec::new()
            };
            out.push(Scope {
                name: s["name"].as_str().unwrap_or_default().to_owned(),
                variables,
            });
        }
        Ok(out)
    }

    /// The members of a structured value.
    pub fn children(&self, reference: i64) -> Result<Vec<Variable>, MobileError> {
        let mut d = lock(&self.dap);
        self.members(&mut d, reference)
    }
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(MAX_VALUE) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}

impl RemoteDebug {
    fn configure(
        &self,
        adapter: &str,
        launch: &Value,
        breakpoints: &[Breakpoint],
    ) -> Result<(), MobileError> {
        let mut d = lock(&self.dap);
        self.request(
            &mut d,
            "initialize",
            json!({
                "clientID": "ferris-idea-mobile", "clientName": "Ferris IDEA mobile",
                "adapterID": adapter, "linesStartAt1": true, "columnsStartAt1": true,
                "pathFormat": "path", "supportsVariableType": true,
            }),
        )?;
        // Some adapters answer `launch` only after `configurationDone`: wait for `initialized`.
        let launch_seq = self.send(&mut d, "launch", launch.clone())?;
        let deadline = Instant::now() + REQUEST_LIMIT;
        while !d.initialized {
            if let Some(r) = d.responses.remove(&launch_seq) {
                check(&r, "launch")?;
                d.responses.insert(launch_seq, r);
            }
            if Instant::now() >= deadline {
                return Err(MobileError::Remote(
                    "the debug adapter did not get ready in 30 seconds".to_owned(),
                ));
            }
            self.pump(&mut d, Duration::from_millis(100))?;
            self.handle_events(&mut d)?;
            if let DebugState::Ended { reason, .. } = &d.state {
                return Err(MobileError::Remote(format!(
                    "the debug session ended while starting: {}",
                    reason.clone().unwrap_or_default()
                )));
            }
        }
        let mut files: Vec<&str> = breakpoints.iter().map(|b| b.path.as_str()).collect();
        files.sort_unstable();
        files.dedup();
        for f in files {
            let lines: Vec<u32> = breakpoints
                .iter()
                .filter(|b| b.path == f)
                .map(|b| b.line)
                .collect();
            self.breakpoints(&mut d, f, &lines)?;
        }
        self.request(&mut d, "configurationDone", json!({}))?;
        let r = self.wait_for(&mut d, launch_seq, REQUEST_LIMIT)?;
        check(&r, "launch")?;
        if d.state == DebugState::Starting {
            d.state = DebugState::Running;
        }
        Ok(())
    }

    fn breakpoints(
        &self,
        d: &mut Dap,
        path: &str,
        lines: &[u32],
    ) -> Result<Vec<BreakpointState>, MobileError> {
        let path = ferris_idea_session::paths::check_relative(path)?;
        let source = format!("{}/{path}", self.root);
        let wanted: Vec<Value> = lines.iter().map(|l| json!({ "line": l })).collect();
        let v = self.request(
            d,
            "setBreakpoints",
            json!({ "source": { "path": source }, "breakpoints": wanted }),
        )?;
        Ok(v["body"]["breakpoints"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .zip(lines)
            .map(|(b, asked)| BreakpointState {
                line: b["line"]
                    .as_u64()
                    .and_then(|l| u32::try_from(l).ok())
                    .unwrap_or(*asked),
                verified: b["verified"].as_bool() == Some(true),
                message: b["message"].as_str().map(str::to_owned),
            })
            .collect())
    }

    fn members(&self, d: &mut Dap, reference: i64) -> Result<Vec<Variable>, MobileError> {
        let v = self.request(d, "variables", json!({ "variablesReference": reference }))?;
        Ok(v["body"]["variables"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|x| Variable {
                name: x["name"].as_str().unwrap_or_default().to_owned(),
                value: cut(x["value"].as_str().unwrap_or_default()),
                type_name: x["type"]
                    .as_str()
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned),
                reference: x["variablesReference"].as_i64().unwrap_or(0),
            })
            .collect())
    }

    fn step(&self, command: &str) -> Result<(), MobileError> {
        let mut d = lock(&self.dap);
        let DebugState::Stopped { thread, .. } = d.state else {
            return Err(MobileError::Remote(
                "the program is not stopped at a breakpoint or step".to_owned(),
            ));
        };
        // Running before the request: the adapter's next `stopped` may arrive with the answer
        // and must not be overwritten by it.
        let stopped = std::mem::replace(&mut d.state, DebugState::Running);
        if let Err(e) = self.request(&mut d, command, json!({ "threadId": thread })) {
            if d.state == DebugState::Running {
                d.state = stopped;
            }
            return Err(e);
        }
        Ok(())
    }

    /// A request and its answer; a failed answer is an error naming the request.
    fn request(&self, d: &mut Dap, command: &str, arguments: Value) -> Result<Value, MobileError> {
        let seq = self.send(d, command, arguments)?;
        let r = self.wait_for(d, seq, REQUEST_LIMIT)?;
        check(&r, command)?;
        Ok(r)
    }

    fn send(&self, d: &mut Dap, command: &str, arguments: Value) -> Result<i64, MobileError> {
        if let DebugState::Ended { .. } = d.state {
            return Err(MobileError::Remote(
                "the debug session has ended".to_owned(),
            ));
        }
        self.attached(d)?;
        d.seq += 1;
        let seq = d.seq;
        let body = serde_json::to_vec(
            &json!({ "seq": seq, "type": "request", "command": command, "arguments": arguments }),
        )
        .map_err(|e| MobileError::Remote(e.to_string()))?;
        let mut frame = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        frame.extend_from_slice(&body);
        d.sent.extend_from_slice(&frame);
        if d.sent.len() > MAX_SENT {
            let drop = d.sent.len() - MAX_SENT;
            d.sent.drain(..drop);
            d.sent_base += drop as u64;
        }
        let conn = self
            .project
            .session()
            .connection()
            .ok_or_else(|| MobileError::Disconnected("not connected".to_owned()))?;
        // A lost connection keeps the message for the resend after the next attach.
        conn.send_data(d.stream, &frame, Duration::from_secs(5))
            .map_err(MobileError::from)?;
        Ok(seq)
    }

    fn wait_for(&self, d: &mut Dap, seq: i64, limit: Duration) -> Result<Value, MobileError> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(r) = d.responses.remove(&seq) {
                return Ok(r);
            }
            if let DebugState::Ended { .. } = d.state {
                return Err(MobileError::Remote(
                    "the debug session has ended".to_owned(),
                ));
            }
            if Instant::now() >= deadline {
                return Err(MobileError::Remote(format!(
                    "the debug adapter did not answer request {seq} in {} seconds",
                    limit.as_secs()
                )));
            }
            self.pump(d, Duration::from_millis(100))?;
            self.handle_events(d)?;
        }
    }

    /// After a reconnection: attaches again from the last byte read and sends again what the
    /// adapter has not got (behaviour 37).
    fn attached(&self, d: &mut Dap) -> Result<(), MobileError> {
        let generation = self.project.generation.load(Ordering::SeqCst);
        if d.generation == generation {
            return Ok(());
        }
        if d.epoch != self.project.epoch.load(Ordering::SeqCst) {
            d.generation = generation;
            d.state = DebugState::Ended {
                exit_code: None,
                reason: Some("the host opened a new session; the debug session ended".to_owned()),
            };
            return Ok(());
        }
        let session = self.project.session();
        let v = match session.call(
            "dap.attach",
            json!({ "session": self.session, "from": d.read_at }),
        ) {
            Ok(v) => v,
            Err(e) if e.code == ErrorCode::NotFound => {
                d.generation = generation;
                d.state = DebugState::Ended {
                    exit_code: d.exit_code,
                    reason: Some("the debug session ended on the host".to_owned()),
                };
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };
        d.stream = v["stream"]
            .as_u64()
            .and_then(|s| u32::try_from(s).ok())
            .ok_or_else(|| MobileError::Remote("the host sent no debug stream".to_owned()))?;
        let start = v["start"].as_u64().unwrap_or(d.read_at);
        if start != d.read_at {
            d.buffer.clear();
            d.read_at = start;
        }
        d.generation = generation;
        let conn = session
            .connection()
            .ok_or_else(|| MobileError::Disconnected("not connected".to_owned()))?;
        drop(session);
        conn.open_sending(d.stream);
        let received = v["received"].as_u64().unwrap_or(0);
        let from = received.saturating_sub(d.sent_base) as usize;
        if from < d.sent.len() {
            conn.send_data(d.stream, &d.sent[from..], Duration::from_secs(5))?;
        }
        Ok(())
    }

    /// Reads what arrived and splits it into messages.
    fn pump(&self, d: &mut Dap, wait: Duration) -> Result<(), MobileError> {
        if let DebugState::Ended { .. } = d.state {
            return Ok(());
        }
        self.attached(d)?;
        if let DebugState::Ended { .. } = d.state {
            return Ok(());
        }
        let conn = self
            .project
            .session()
            .connection()
            .ok_or_else(|| MobileError::Disconnected("not connected".to_owned()))?;
        let (bytes, end) = conn.read_stream(d.stream, wait);
        d.read_at += bytes.len() as u64;
        d.buffer.extend_from_slice(&bytes);
        while let Some(message) = take_message(&mut d.buffer)? {
            match message["type"].as_str() {
                Some("response") => {
                    if let Some(seq) = message["request_seq"].as_i64() {
                        d.responses.insert(seq, message);
                    }
                }
                Some("event") => d.events.push_back(message),
                _ => {}
            }
        }
        match end.as_deref() {
            None => Ok(()),
            Some("the connection is closed") => Err(MobileError::Disconnected(
                "the connection is closed".to_owned(),
            )),
            Some(reason) => {
                d.state = DebugState::Ended {
                    exit_code: d.exit_code,
                    reason: (reason != "done" && reason != "exited").then(|| reason.to_owned()),
                };
                Ok(())
            }
        }
    }

    fn handle_events(&self, d: &mut Dap) -> Result<(), MobileError> {
        while let Some(e) = d.events.pop_front() {
            let body = &e["body"];
            match e["event"].as_str() {
                Some("initialized") => d.initialized = true,
                Some("output") => {
                    if body["category"] != "telemetry" {
                        d.output
                            .push_str(body["output"].as_str().unwrap_or_default());
                        if d.output.len() > MAX_OUTPUT {
                            let mut cut = d.output.len() - MAX_OUTPUT;
                            while !d.output.is_char_boundary(cut) {
                                cut += 1;
                            }
                            d.output.drain(..cut);
                        }
                    }
                }
                Some("stopped") => {
                    let thread = body["threadId"].as_i64().unwrap_or(1);
                    let frames = self.frames(d, thread)?;
                    d.state = DebugState::Stopped {
                        reason: body["reason"].as_str().unwrap_or("pause").to_owned(),
                        text: body["text"]
                            .as_str()
                            .or(body["description"].as_str())
                            .map(str::to_owned),
                        thread,
                        frames,
                    };
                }
                Some("continued") => {
                    if !matches!(d.state, DebugState::Ended { .. }) {
                        d.state = DebugState::Running;
                    }
                }
                Some("exited") => {
                    d.exit_code = body["exitCode"]
                        .as_i64()
                        .and_then(|c| i32::try_from(c).ok());
                }
                Some("terminated") => {
                    d.state = DebugState::Ended {
                        exit_code: d.exit_code,
                        reason: None,
                    };
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn frames(&self, d: &mut Dap, thread: i64) -> Result<Vec<StackFrame>, MobileError> {
        let v = self.request(
            d,
            "stackTrace",
            json!({ "threadId": thread, "startFrame": 0, "levels": MAX_FRAMES }),
        )?;
        let prefix = format!("{}/", self.root);
        Ok(v["body"]["stackFrames"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|f| {
                let host = f["source"]["path"].as_str().map(str::to_owned);
                let path = host
                    .as_deref()
                    .and_then(|h| h.strip_prefix(&prefix))
                    .map(str::to_owned);
                StackFrame {
                    id: f["id"].as_i64().unwrap_or(0),
                    name: f["name"].as_str().unwrap_or_default().to_owned(),
                    host_path: if path.is_some() { None } else { host },
                    path,
                    line: f["line"]
                        .as_u64()
                        .and_then(|l| u32::try_from(l).ok())
                        .unwrap_or(0),
                }
            })
            .collect())
    }
}

/// A failed answer of the adapter names the request and the adapter's message.
fn check(response: &Value, command: &str) -> Result<(), MobileError> {
    if response["success"].as_bool() == Some(true) {
        return Ok(());
    }
    let why = response["body"]["error"]["format"]
        .as_str()
        .or(response["message"].as_str())
        .unwrap_or("failed");
    Err(MobileError::Remote(format!("{command}: {why}")))
}

/// One whole DAP message off the front of `buffer`, if it is there.
fn take_message(buffer: &mut Vec<u8>) -> Result<Option<Value>, MobileError> {
    let Some(head_end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") else {
        if buffer.len() > 4096 {
            return Err(MobileError::Remote(
                "the debug adapter sent a malformed message".to_owned(),
            ));
        }
        return Ok(None);
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let length = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<usize>().ok())?
        })
        .ok_or_else(|| MobileError::Remote("a DAP message without Content-Length".to_owned()))?;
    if length > MAX_MESSAGE {
        return Err(MobileError::TooLarge {
            path: "a debug adapter message".to_owned(),
            size: length as u64,
        });
    }
    let start = head_end + 4;
    if buffer.len() < start + length {
        return Ok(None);
    }
    let body: Value = serde_json::from_slice(&buffer[start..start + length])
        .map_err(|e| MobileError::Remote(format!("a malformed DAP message: {e}")))?;
    buffer.drain(..start + length);
    Ok(Some(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_split_by_content_length_also_across_reads() {
        let one = br#"{"seq":1,"type":"event","event":"initialized"}"#;
        let mut buf = format!("Content-Length: {}\r\n\r\n", one.len()).into_bytes();
        buf.extend_from_slice(&one[..10]);
        assert_eq!(take_message(&mut buf).unwrap(), None);
        buf.extend_from_slice(&one[10..]);
        buf.extend_from_slice(b"Content-Length: 2\r\n\r\n{}");
        let m = take_message(&mut buf).unwrap().unwrap();
        assert_eq!(m["event"], "initialized");
        assert_eq!(take_message(&mut buf).unwrap(), Some(json!({})));
        assert!(buf.is_empty());
    }

    #[test]
    fn an_oversized_message_is_refused() {
        let mut buf = b"Content-Length: 99999999\r\n\r\n".to_vec();
        assert!(matches!(
            take_message(&mut buf),
            Err(MobileError::TooLarge { .. })
        ));
    }

    #[test]
    fn only_python_and_native_are_debugged_from_the_phone() {
        assert_eq!(adapter_for("python"), Some("debugpy"));
        assert_eq!(adapter_for("native"), Some("lldb-dap"));
        for other in ["java", "node", "go", "kotlin", "browser", ""] {
            assert_eq!(adapter_for(other), None);
        }
    }

    #[test]
    fn launch_arguments_follow_the_plan() {
        let plan = json!({
            "kind": "python", "program": "/p/main.py", "args": ["a"], "cwd": "/p",
            "env": { "X": "1" }, "interpreter": "/usr/bin/python3",
        });
        let a = launch_arguments(&plan);
        assert_eq!(a["python"], "/usr/bin/python3");
        assert_eq!(a["justMyCode"], true);
        let mut native = plan.clone();
        native["kind"] = json!("native");
        let a = launch_arguments(&native);
        assert_eq!(a["env"], json!(["X=1"]));
        assert!(a.get("python").is_none());
    }

    #[test]
    fn values_are_cut_at_a_thousand_characters() {
        assert_eq!(cut("short"), "short");
        let long = "é".repeat(1500);
        assert_eq!(cut(&long).chars().count(), MAX_VALUE + 1);
    }
}
