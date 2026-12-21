//! **Early preview (0.0.x): the API will change.** Calls the capabilities of Ferris IDEA from Rust.
//!
//! A [`Client`] starts `ferris-idea mcp <project> --tools all` and talks to it over its standard
//! streams, the way any MCP client does: the same rights, safe mode, agent log and cancellation as
//! every other caller (`SPEC-0366`). It speaks MCP revision `2026-07-28` without a session, and a
//! long call that the server turns into a task is polled until it ends; a program that does not
//! offer that revision is spoken to with a session of `2025-06-18`. A failed call answers an [`Error::Call`] with a stable
//! [`ErrorCode`] to branch on; the words of its message are free to improve.
//!
//! ```no_run
//! use ferris_idea_sdk::{Client, ErrorCode, Error};
//! use serde_json::json;
//!
//! let ide = Client::connect("path/to/project")?;
//! // By capability id (`ferris-idea capabilities` lists them) or by tool name.
//! let text = ide.call("workspace.read_file", json!({ "path": "README.md" }))?;
//! println!("{text}");
//! match ide.call("workspace.read_file", json!({ "path": "no/such/file" })) {
//!     Err(Error::Call { code: ErrorCode::NotFound, .. }) => println!("no such file"),
//!     other => println!("{other:?}"),
//! }
//! # Ok::<(), ferris_idea_sdk::Error>(())
//! ```
//!
//! The program is `ferris-idea` from `PATH`; [`Client::connect_with`] names another one. A call
//! blocks until its answer arrives ([`Client::call`]), is awaited on any executor
//! ([`Client::call_async`]), or is started and cancelled ([`Client::start`], [`Call`]);
//! [`Client::set_timeout`] limits how long a call may take. The main capabilities have typed
//! calls in [`verbs`], made with [`Client::run`].

use std::collections::HashMap;
use std::ffi::OsStr;
use std::future::Future;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::pin::Pin;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

pub mod verbs;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// The MCP revision the client speaks: no `initialize`, no session; each request names the client
/// in its `_meta` (`SPEC-0221` v7 behaviour 25).
const PROTOCOL_VERSION: &str = "2026-07-28";
/// The revision with a session, for a server that does not offer [`PROTOCOL_VERSION`].
const SESSION_VERSION: &str = "2025-06-18";
/// The Tasks extension: a long call answers with a handle the client polls (`SPEC-0221` v5).
const TASKS: &str = "io.modelcontextprotocol/tasks";

/// The stable code of a failed call (`SPEC-0006` v57 behaviour 13), as `error.data.code` carries
/// it, with the exit status `ferris-idea <domain> <verb>` ends with for it (`SPEC-0366`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCode {
    /// A right the user did not grant.
    NotGranted,
    /// The user said no in the window.
    Denied,
    /// A file that commonly holds secrets.
    Withheld,
    /// A guarded action was refused.
    Refused,
    /// The project is not trusted, so nothing in it runs.
    SafeMode,
    /// The call was cancelled.
    Cancelled,
    /// No tool or capability of that name.
    UnknownTool,
    /// An argument the capability does not take.
    UnknownArgument,
    /// An argument of the wrong kind or value.
    InvalidArgument,
    /// What the call names does not exist.
    NotFound,
    /// Ferris IDEA failed.
    Internal,
    /// A code this version of the SDK does not know yet (a capability may set its own).
    Other(String),
}

impl ErrorCode {
    /// Every code this version knows, in the order of the exit status table.
    pub const KNOWN: [ErrorCode; 11] = [
        ErrorCode::Internal,
        ErrorCode::InvalidArgument,
        ErrorCode::UnknownArgument,
        ErrorCode::UnknownTool,
        ErrorCode::NotFound,
        ErrorCode::NotGranted,
        ErrorCode::Denied,
        ErrorCode::Withheld,
        ErrorCode::Refused,
        ErrorCode::SafeMode,
        ErrorCode::Cancelled,
    ];

    /// The code from its name in `error.data.code`.
    pub fn parse(name: &str) -> ErrorCode {
        ErrorCode::KNOWN
            .into_iter()
            .find(|c| c.as_str() == name)
            .unwrap_or_else(|| ErrorCode::Other(name.to_owned()))
    }

    /// The name of the code, as `error.data.code` carries it.
    pub fn as_str(&self) -> &str {
        match self {
            ErrorCode::NotGranted => "not_granted",
            ErrorCode::Denied => "denied",
            ErrorCode::Withheld => "withheld",
            ErrorCode::Refused => "refused",
            ErrorCode::SafeMode => "safe_mode",
            ErrorCode::Cancelled => "cancelled",
            ErrorCode::UnknownTool => "unknown_tool",
            ErrorCode::UnknownArgument => "unknown_argument",
            ErrorCode::InvalidArgument => "invalid_argument",
            ErrorCode::NotFound => "not_found",
            ErrorCode::Internal => "internal",
            ErrorCode::Other(name) => name,
        }
    }

    /// The exit status of `ferris-idea <domain> <verb>` for this code (`SPEC-0366`): 1 the call
    /// failed, 2 the call was wrong (usage, unknown verb or argument, invalid value), 3 not found,
    /// 4 not granted, 5 denied, 6 withheld, 7 refused, 8 safe mode, 9 cancelled. A code this
    /// version does not know is 1. Status 0 is success.
    pub fn exit_status(&self) -> u8 {
        match self {
            ErrorCode::Internal | ErrorCode::Other(_) => 1,
            ErrorCode::InvalidArgument | ErrorCode::UnknownArgument | ErrorCode::UnknownTool => 2,
            ErrorCode::NotFound => 3,
            ErrorCode::NotGranted => 4,
            ErrorCode::Denied => 5,
            ErrorCode::Withheld => 6,
            ErrorCode::Refused => 7,
            ErrorCode::SafeMode => 8,
            ErrorCode::Cancelled => 9,
        }
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What went wrong.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The program could not be started or its streams failed.
    Io(std::io::Error),
    /// The program ended or answered something that is not MCP.
    Protocol(String),
    /// The call was made and failed: branch on `code`.
    Call {
        /// The stable code.
        code: ErrorCode,
        /// What happened, in words for a person.
        message: String,
        /// The other fields of `error.data` (the code included), `Null` when there were none.
        data: Value,
    },
    /// The answer did not have the shape the caller asked for.
    Decode(serde_json::Error),
    /// No answer came within the time; the call was cancelled (`SPEC-0366` v2 behaviour 14).
    TimedOut(Duration),
}

impl Error {
    /// The stable code of a failed call; `None` for the other errors.
    pub fn code(&self) -> Option<&ErrorCode> {
        match self {
            Error::Call { code, .. } => Some(code),
            _ => None,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "ferris-idea: {e}"),
            Error::Protocol(m) => write!(f, "ferris-idea: {m}"),
            Error::Call { code, message, .. } => write!(f, "{code}: {message}"),
            Error::Decode(e) => write!(f, "unexpected answer: {e}"),
            Error::TimedOut(t) => write!(f, "no answer within {t:?}; the call was cancelled"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Decode(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// One capability as the registry lists it (`SPEC-0361` behaviour 14).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct Capability {
    /// `domain.name`, stable across releases.
    pub id: String,
    /// The MCP tool that carries it.
    pub tool: String,
    /// Its semantic version.
    pub version: String,
    /// `read` or `change`.
    pub access: String,
    /// What it changes; empty when it only reads.
    #[serde(default)]
    pub changes: Vec<String>,
    /// What it reaches while reading.
    #[serde(default)]
    pub reaches: Vec<String>,
    /// The rights and checks a call must pass.
    #[serde(default)]
    pub rights: Vec<String>,
    /// The stable error codes a call may answer.
    #[serde(default)]
    pub errors: Vec<String>,
    /// Its input schema, when it was asked for one capability.
    #[serde(default)]
    pub input: Option<Value>,
    /// Its output schema, when it was asked for one capability and it declares one.
    #[serde(default)]
    pub output: Option<Value>,
}

/// A running `ferris-idea mcp` for one project. Dropping it closes the program's input and ends
/// the program.
///
/// A client is `Send` and `Sync`: several threads or tasks may call over one program at once, and
/// each answer reaches the call of its request (`SPEC-0366` v2 behaviour 16).
pub struct Client {
    shared: Arc<Shared>,
    child: Option<Child>,
    tools: Mutex<Option<HashMap<String, String>>>,
    timeout: Mutex<Option<Duration>>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("pid", &self.child.as_ref().map(Child::id))
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Starts `ferris-idea` from `PATH` for the project folder `project`.
    pub fn connect(project: impl AsRef<Path>) -> Result<Client, Error> {
        Client::connect_with("ferris-idea", project)
    }

    /// Starts the program `program` (a `ferris-idea` binary) for the project folder `project`.
    pub fn connect_with(
        program: impl AsRef<OsStr>,
        project: impl AsRef<Path>,
    ) -> Result<Client, Error> {
        Client::connect_command(Command::new(program), project)
    }

    /// Starts `command` (a `ferris-idea` binary with the environment and working folder the
    /// caller set) for the project folder `project`; the client adds the arguments and streams.
    pub fn connect_command(
        mut command: Command,
        project: impl AsRef<Path>,
    ) -> Result<Client, Error> {
        let mut child = command
            .arg("mcp")
            .arg(project.as_ref())
            .args(["--tools", "all"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Protocol("no standard streams".into()));
        };
        Client::over(output, input, Some(child))
    }

    /// A client over a server's output and input; `child` is ended with the client.
    fn over(
        output: impl Read + Send + 'static,
        input: impl Write + Send + 'static,
        child: Option<Child>,
    ) -> Result<Client, Error> {
        let shared = Arc::new(Shared {
            input: Mutex::new(Some(Box::new(input))),
            pending: Mutex::new(Pending::default()),
            next_id: AtomicU64::new(0),
            meta: OnceLock::new(),
        });
        let reader = shared.clone();
        std::thread::Builder::new()
            .name("ferris-idea-sdk reader".into())
            .spawn(move || read_answers(&reader, BufReader::new(output)))?;
        let client = Client {
            shared,
            child,
            tools: Mutex::new(None),
            timeout: Mutex::new(None),
        };
        let info = json!({"name": "ferris-idea-sdk", "version": env!("CARGO_PKG_VERSION")});
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
            "io.modelcontextprotocol/clientCapabilities": {"extensions": {TASKS: {}}},
            "io.modelcontextprotocol/clientInfo": info,
        });
        // `server/discover` first; a server that answers it without the revision, or with an
        // error, is spoken to with a session (`SPEC-0221` v7 behaviour 26).
        let discovered = client
            .begin("server/discover", json!({"_meta": meta}), checked)?
            .wait();
        match discovered {
            Ok(d) if offers(&d, PROTOCOL_VERSION) => {
                let _ = client.shared.meta.set(meta);
                return Ok(client);
            }
            Err(e @ (Error::Io(_) | Error::Protocol(_))) => return Err(e),
            _ => {}
        }
        client
            .begin(
                "initialize",
                json!({"protocolVersion": SESSION_VERSION, "capabilities": {}, "clientInfo": info}),
                checked,
            )?
            .wait()?;
        client
            .shared
            .send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(client)
    }

    /// The revision this client speaks with its server: `2026-07-28` without a session, or
    /// `2025-06-18` with one when the server does not offer the newer revision.
    pub fn protocol_version(&self) -> &'static str {
        if self.shared.meta.get().is_some() {
            PROTOCOL_VERSION
        } else {
            SESSION_VERSION
        }
    }

    /// Limits every call made after it to `timeout`; `None` (the default) waits as long as the
    /// call takes. A call over its time is cancelled and answers [`Error::TimedOut`].
    pub fn set_timeout(&self, timeout: Option<Duration>) {
        *lock(&self.timeout) = timeout;
    }

    /// Calls the capability `capability` (an id like `workspace.read_file`, or a tool name) with
    /// `arguments` (a JSON object) and returns its answer: the JSON it returned, or its text.
    pub fn call(&self, capability: &str, arguments: Value) -> Result<Value, Error> {
        self.start(capability, arguments)?.wait()
    }

    /// [`Client::call`] as a future, for any executor. Dropping it before the answer cancels the
    /// call.
    pub async fn call_async(&self, capability: &str, arguments: Value) -> Result<Value, Error> {
        let tool = self.tool_of_async(capability).await?;
        self.begin_tool(&tool, arguments, answer)?.await
    }

    /// Makes the typed call `verb` ([`verbs`]): the call [`Client::call`] makes, with the same
    /// rights, and its answer as the verb's type.
    pub fn run<V: verbs::Verb>(&self, verb: &V) -> Result<V::Answer, Error> {
        let tool = self.tool_of(V::CAPABILITY)?;
        let arguments = serde_json::to_value(verb).map_err(Error::Decode)?;
        self.begin_tool(&tool, arguments, V::decode)?.wait()
    }

    /// [`Client::run`] as a future, for any executor.
    pub async fn run_async<V: verbs::Verb>(&self, verb: &V) -> Result<V::Answer, Error> {
        let tool = self.tool_of_async(V::CAPABILITY).await?;
        let arguments = serde_json::to_value(verb).map_err(Error::Decode)?;
        self.begin_tool(&tool, arguments, V::decode)?.await
    }

    /// Sends the call and returns it at once, to wait for, await or cancel. An id is resolved
    /// through the registry first (once per client, blocking).
    pub fn start(&self, capability: &str, arguments: Value) -> Result<Call, Error> {
        let tool = self.tool_of(capability)?;
        self.begin_tool(&tool, arguments, answer)
    }

    /// [`Client::call`] with typed arguments and a typed answer.
    pub fn call_as<A: serde::Serialize, R: DeserializeOwned>(
        &self,
        capability: &str,
        arguments: &A,
    ) -> Result<R, Error> {
        let arguments = serde_json::to_value(arguments).map_err(Error::Decode)?;
        serde_json::from_value(self.call(capability, arguments)?).map_err(Error::Decode)
    }

    /// Every capability of the registry, sorted by id, without schemas.
    pub fn capabilities(&self) -> Result<Vec<Capability>, Error> {
        let listed = self.call("capabilities", json!({}))?;
        serde_json::from_value(listed["capabilities"].clone()).map_err(Error::Decode)
    }

    /// One capability, found by id or tool name, with its input and output schemas.
    pub fn capability(&self, id: &str) -> Result<Capability, Error> {
        let listed = self.call("capabilities", json!({"id": id}))?;
        serde_json::from_value(listed).map_err(Error::Decode)
    }

    /// Closes the program's input and waits for it to end.
    pub fn close(mut self) -> Result<std::process::ExitStatus, Error> {
        self.shared.close();
        match self.child.take() {
            Some(mut child) => Ok(child.wait()?),
            None => Err(Error::Protocol("no program to wait for".into())),
        }
    }

    /// The tool of `capability` when it is known without asking: a name without a dot is a tool
    /// name; an id is looked up in the registry once learnt.
    fn known_tool(&self, capability: &str) -> Option<String> {
        if !capability.contains('.') {
            return Some(capability.to_owned());
        }
        lock(&self.tools)
            .as_ref()
            .and_then(|t| t.get(capability).cloned())
    }

    /// The tool that carries `capability`; the registry is asked once.
    fn tool_of(&self, capability: &str) -> Result<String, Error> {
        if let Some(tool) = self.known_tool(capability) {
            return Ok(tool);
        }
        if lock(&self.tools).is_none() {
            let listed = self.begin_tool("capabilities", json!({}), answer)?.wait()?;
            self.learn(&listed)?;
        }
        self.known_tool(capability).ok_or_else(|| Error::Call {
            code: ErrorCode::UnknownTool,
            message: format!("no capability `{capability}`"),
            data: Value::Null,
        })
    }

    /// [`Client::tool_of`] without blocking.
    async fn tool_of_async(&self, capability: &str) -> Result<String, Error> {
        if let Some(tool) = self.known_tool(capability) {
            return Ok(tool);
        }
        let listed = self.begin_tool("capabilities", json!({}), answer)?.await?;
        self.learn(&listed)?;
        self.tool_of(capability)
    }

    /// Keeps the id → tool table of a `capabilities` answer.
    fn learn(&self, listed: &Value) -> Result<(), Error> {
        let all: Vec<Capability> =
            serde_json::from_value(listed["capabilities"].clone()).map_err(Error::Decode)?;
        *lock(&self.tools) = Some(all.into_iter().map(|c| (c.id, c.tool)).collect());
        Ok(())
    }

    fn begin_tool<T>(
        &self,
        tool: &str,
        arguments: Value,
        decode: fn(&Value) -> Result<T, Error>,
    ) -> Result<Call<T>, Error> {
        self.begin(
            "tools/call",
            json!({"name": tool, "arguments": arguments}),
            decode,
        )
    }

    /// Sends a request; its answer reaches the returned call.
    fn begin<T>(
        &self,
        method: &str,
        params: Value,
        decode: fn(&Value) -> Result<T, Error>,
    ) -> Result<Call<T>, Error> {
        let (id, slot) = self.shared.request(method, params)?;
        Ok(Call {
            canceller: Canceller {
                shared: self.shared.clone(),
                id,
                slot,
            },
            decode,
            timeout: *lock(&self.timeout),
            timer: false,
            done: false,
        })
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.shared.close();
        let Some(child) = self.child.as_mut() else {
            return;
        };
        // A program still busy after its input closed is ended.
        for _ in 0..20 {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// A call that was sent: wait for it ([`Call::wait`], [`Call::wait_timeout`]), await it (it is a
/// [`Future`]) or cancel it. Dropping it before its answer cancels it (`SPEC-0366` v2
/// behaviour 15).
#[must_use = "a call dropped before its answer is cancelled"]
pub struct Call<T = Value> {
    canceller: Canceller,
    decode: fn(&Value) -> Result<T, Error>,
    timeout: Option<Duration>,
    /// Whether the timer of an awaited call runs.
    timer: bool,
    done: bool,
}

impl<T> std::fmt::Debug for Call<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Call")
            .field("id", &self.canceller.id)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl<T> Call<T> {
    /// Waits for the answer, at most the client's timeout.
    pub fn wait(self) -> Result<T, Error> {
        let timeout = self.timeout;
        self.wait_until(timeout)
    }

    /// Waits for the answer at most `timeout`; then the call is cancelled and answers
    /// [`Error::TimedOut`].
    pub fn wait_timeout(self, timeout: Duration) -> Result<T, Error> {
        self.wait_until(Some(timeout))
    }

    /// A handle that cancels this call, also from another thread.
    pub fn canceller(&self) -> Canceller {
        self.canceller.clone()
    }

    /// Cancels the call: Ferris IDEA is told to stop it, and the call answers
    /// [`ErrorCode::Cancelled`] unless its answer had arrived.
    pub fn cancel(self) -> Result<T, Error> {
        self.canceller.cancel();
        self.wait_until(None)
    }

    fn wait_until(mut self, timeout: Option<Duration>) -> Result<T, Error> {
        let slot = &self.canceller.slot;
        let deadline = timeout.map(|t| Instant::now() + t);
        let mut state = lock(&slot.state);
        loop {
            if let Some(answer) = state.answer.take() {
                drop(state);
                self.done = true;
                return answer.and_then(|v| (self.decode)(&v));
            }
            match (deadline, timeout) {
                (Some(deadline), Some(timeout)) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        drop(state);
                        self.canceller.give_up(Error::TimedOut(timeout));
                        state = lock(&slot.state);
                        continue;
                    }
                    state = slot
                        .ready
                        .wait_timeout(state, left)
                        .map_or_else(|e| e.into_inner().0, |(s, _)| s);
                }
                _ => {
                    state = slot
                        .ready
                        .wait(state)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            }
        }
    }
}

impl<T> Future for Call<T> {
    type Output = Result<T, Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        let mut state = lock(&this.canceller.slot.state);
        if let Some(answer) = state.answer.take() {
            drop(state);
            this.done = true;
            return Poll::Ready(answer.and_then(|v| (this.decode)(&v)));
        }
        state.waker = Some(cx.waker().clone());
        drop(state);
        // The time of an awaited call is kept by a thread of its own: the SDK names no executor.
        if let (Some(timeout), false) = (this.timeout, this.timer) {
            this.timer = true;
            let canceller = this.canceller.clone();
            let _ = std::thread::Builder::new()
                .name("ferris-idea-sdk timeout".into())
                .spawn(move || {
                    let slot = &canceller.slot;
                    let state = lock(&slot.state);
                    let (state, waited) = slot
                        .ready
                        .wait_timeout_while(state, timeout, |s| !s.answered)
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    drop(state);
                    if waited.timed_out() {
                        canceller.give_up(Error::TimedOut(timeout));
                    }
                });
        }
        Poll::Pending
    }
}

impl<T> Drop for Call<T> {
    fn drop(&mut self) {
        if !self.done {
            self.canceller.cancel();
        }
    }
}

/// Cancels one call, from any thread; clone it freely.
#[derive(Clone)]
pub struct Canceller {
    shared: Arc<Shared>,
    id: u64,
    slot: Arc<Slot>,
}

impl std::fmt::Debug for Canceller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canceller").field("id", &self.id).finish()
    }
}

impl Canceller {
    /// Cancels the call unless its answer arrived: Ferris IDEA is told to stop it
    /// (`notifications/cancelled`), and it answers [`ErrorCode::Cancelled`].
    pub fn cancel(&self) {
        self.give_up(Error::Call {
            code: ErrorCode::Cancelled,
            message: "cancelled by the caller".into(),
            data: Value::Null,
        });
    }

    /// Ends a call that has no answer yet with `error` and tells the server to stop it; an
    /// answered call is left alone.
    fn give_up(&self, error: Error) {
        let removed = lock(&self.shared.pending).waiting.remove(&self.id);
        if removed.is_none() {
            return;
        }
        let reason = error.to_string();
        let task = lock(&self.slot.state).task.clone();
        self.slot.fill(Err(error));
        // A call that became a task is stopped through its task; that answer is not awaited.
        let _ = match task {
            Some(task) => self
                .shared
                .request("tasks/cancel", json!({"taskId": task}))
                .map(drop),
            None => self.shared.send(&json!({
                "jsonrpc": "2.0", "method": "notifications/cancelled",
                "params": {"requestId": self.id, "reason": reason},
            })),
        };
    }
}

/// What the client and the reader thread share.
struct Shared {
    input: Mutex<Option<Box<dyn Write + Send>>>,
    pending: Mutex<Pending>,
    next_id: AtomicU64,
    /// The `_meta` of every request without a session; unset while the client has a session.
    meta: OnceLock<Value>,
}

#[derive(Default)]
struct Pending {
    waiting: HashMap<u64, Arc<Slot>>,
    /// Why no answer comes any more, once the program's output ended.
    ended: Option<String>,
}

impl Shared {
    /// Sends a request, with the client's `_meta` when it has no session; its answer reaches the
    /// returned slot.
    fn request(&self, method: &str, mut params: Value) -> Result<(u64, Arc<Slot>), Error> {
        if let (Some(meta), Some(p)) = (self.meta.get(), params.as_object_mut()) {
            p.entry("_meta").or_insert_with(|| meta.clone());
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let slot = Arc::new(Slot::default());
        {
            let mut pending = lock(&self.pending);
            if let Some(reason) = &pending.ended {
                return Err(Error::Protocol(reason.clone()));
            }
            pending.waiting.insert(id, slot.clone());
        }
        let sent =
            self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        if let Err(e) = sent {
            lock(&self.pending).waiting.remove(&id);
            return Err(e);
        }
        Ok((id, slot))
    }

    fn send(&self, message: &Value) -> Result<(), Error> {
        let mut input = lock(&self.input);
        let input = input
            .as_mut()
            .ok_or_else(|| Error::Protocol("the client is closed".into()))?;
        let mut line = message.to_string();
        line.push('\n');
        input.write_all(line.as_bytes())?;
        input.flush()?;
        Ok(())
    }

    /// Closes the program's input, which ends it.
    fn close(&self) {
        *lock(&self.input) = None;
    }
}

/// Where the answer of one request arrives.
#[derive(Default)]
struct Slot {
    state: Mutex<SlotState>,
    ready: Condvar,
}

#[derive(Default)]
struct SlotState {
    answer: Option<Result<Value, Error>>,
    answered: bool,
    waker: Option<Waker>,
    /// The task the call became, once the server answered with a handle.
    task: Option<String>,
}

impl Slot {
    fn fill(&self, answer: Result<Value, Error>) {
        let mut state = lock(&self.state);
        state.answer = Some(answer);
        state.answered = true;
        let waker = state.waker.take();
        drop(state);
        self.ready.notify_all();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Waits for the answer, however long it takes.
    fn wait(&self) -> Result<Value, Error> {
        let mut state = lock(&self.state);
        loop {
            if let Some(answer) = state.answer.take() {
                return answer;
            }
            state = self
                .ready
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// The reader thread: hands each answer to the call of its id; requests of the server are
/// answered as not supported, notifications are skipped. When the output ends, every waiting call
/// fails.
fn read_answers(shared: &Arc<Shared>, mut output: impl BufRead) {
    let mut line = String::new();
    loop {
        line.clear();
        match output.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message.get("method").is_some() {
            if let Some(their_id) = message.get("id") {
                let _ = shared.send(&json!({
                    "jsonrpc": "2.0", "id": their_id,
                    "error": {"code": -32601, "message": "not supported by ferris-idea-sdk"},
                }));
            }
            continue;
        }
        let Some(id) = message.get("id").and_then(Value::as_u64) else {
            continue;
        };
        // A task handle keeps the call waiting while its task is polled (`SPEC-0221` v7
        // behaviour 27); the task is noted under the lock a cancellation takes too.
        let result = &message["result"];
        let task = (result["resultType"] == "task")
            .then(|| result["taskId"].as_str())
            .flatten();
        // An answer to a call that was cancelled or timed out is dropped.
        let slot = {
            let mut pending = lock(&shared.pending);
            match task {
                Some(task) => pending.waiting.get(&id).cloned().inspect(|slot| {
                    lock(&slot.state).task = Some(task.to_owned());
                }),
                None => pending.waiting.remove(&id),
            }
        };
        match (slot, task) {
            (Some(slot), Some(task)) => {
                let every = result["pollIntervalMs"].as_u64().unwrap_or(1000);
                let (shared, task) = (shared.clone(), task.to_owned());
                let _ = std::thread::Builder::new()
                    .name("ferris-idea-sdk task".into())
                    .spawn(move || poll_task(&shared, id, &slot, &task, every.clamp(10, 60_000)));
            }
            (Some(slot), None) => slot.fill(Ok(message)),
            (None, _) => {}
        }
    }
    let waiting = {
        let mut pending = lock(&shared.pending);
        pending.ended = Some("the program ended".into());
        std::mem::take(&mut pending.waiting)
    };
    for slot in waiting.into_values() {
        slot.fill(Err(Error::Protocol(
            "the program ended before answering".into(),
        )));
    }
}

/// Polls the task of call `id` every `every_ms` until it ends, then answers the call with what a
/// direct answer would have carried. A call no longer waiting (cancelled, timed out, the program
/// ended) stops the polling.
fn poll_task(shared: &Shared, id: u64, slot: &Slot, task: &str, every_ms: u64) {
    loop {
        std::thread::sleep(Duration::from_millis(every_ms));
        if !lock(&shared.pending).waiting.contains_key(&id) {
            return;
        }
        let got = shared
            .request("tasks/get", json!({"taskId": task}))
            .and_then(|(_, s)| s.wait());
        let status = got
            .as_ref()
            .ok()
            .and_then(|m| m["result"]["status"].as_str())
            .map(str::to_owned);
        if matches!(status.as_deref(), Some("working" | "input_required")) {
            continue;
        }
        let ended = match (status.as_deref(), got) {
            (Some("completed"), Ok(m)) => Ok(json!({"result": m["result"]["result"]})),
            (Some("failed"), Ok(m)) => Ok(json!({"error": m["result"]["error"]})),
            (Some("cancelled"), Ok(_)) => Err(Error::Call {
                code: ErrorCode::Cancelled,
                message: "the task was cancelled".into(),
                data: Value::Null,
            }),
            // An error of `tasks/get` itself (an unknown task) is the call's error.
            (_, other) => other,
        };
        if lock(&shared.pending).waiting.remove(&id).is_some() {
            slot.fill(ended);
        }
        return;
    }
}

/// Whether a `server/discover` response lists `version`.
fn offers(discovered: &Value, version: &str) -> bool {
    discovered["result"]["supportedVersions"]
        .as_array()
        .is_some_and(|v| v.iter().any(|s| s == version))
}

/// A lock that a panicked holder did not spoil: every value behind these locks stays whole.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The answer of a request that is not a tool call: the whole response, or its error.
fn checked(response: &Value) -> Result<Value, Error> {
    match response.get("error") {
        Some(e) => Err(call_error(e)),
        None => Ok(response.clone()),
    }
}

/// The error of a JSON-RPC `error` object.
fn call_error(e: &Value) -> Error {
    let data = e.get("data").cloned().unwrap_or(Value::Null);
    let code = data["code"]
        .as_str()
        .map_or(ErrorCode::Internal, ErrorCode::parse);
    Error::Call {
        code,
        message: e["message"]
            .as_str()
            .unwrap_or("the call failed")
            .to_owned(),
        data,
    }
}

/// The answer of a `tools/call` response: its structured content, the JSON of its one text, the
/// text itself, or the whole result; an error with its stable code. A result with `isError` is an
/// argument the capability's schema does not take (`SPEC-0006` v57 behaviour 13).
pub fn answer(response: &Value) -> Result<Value, Error> {
    if let Some(e) = response.get("error") {
        return Err(call_error(e));
    }
    let result = &response["result"];
    let texts: Vec<&str> = result["content"]
        .as_array()
        .map(|c| c.iter().filter_map(|b| b["text"].as_str()).collect())
        .unwrap_or_default();
    if result["isError"] == json!(true) {
        return Err(Error::Call {
            code: ErrorCode::InvalidArgument,
            message: if texts.is_empty() {
                "the call failed".to_owned()
            } else {
                texts.join("\n")
            },
            data: Value::Null,
        });
    }
    if let Some(structured) = result.get("structuredContent") {
        return Ok(structured.clone());
    }
    Ok(match texts.as_slice() {
        [one] => serde_json::from_str(one).unwrap_or_else(|_| json!(one)),
        _ => result.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_have_stable_exit_statuses() {
        for c in ErrorCode::KNOWN {
            assert_eq!(ErrorCode::parse(c.as_str()), c);
        }
        let statuses: Vec<u8> = ErrorCode::KNOWN
            .iter()
            .map(ErrorCode::exit_status)
            .collect();
        assert_eq!(statuses, [1, 2, 2, 2, 3, 4, 5, 6, 7, 8, 9]);
        let own = ErrorCode::parse("deadline_exceeded");
        assert_eq!(own, ErrorCode::Other("deadline_exceeded".into()));
        assert_eq!(own.exit_status(), 1);
        assert_eq!(own.to_string(), "deadline_exceeded");
    }

    #[test]
    fn answers_results_and_errors() {
        let ok = json!({"result": {"content": [{"type": "text", "text": "{\"a\":1}"}]}});
        assert_eq!(answer(&ok).unwrap(), json!({"a": 1}));
        let text = json!({"result": {"content": [{"type": "text", "text": "plain"}]}});
        assert_eq!(answer(&text).unwrap(), json!("plain"));
        let structured = json!({"result": {"structuredContent": {"b": 2}, "content": []}});
        assert_eq!(answer(&structured).unwrap(), json!({"b": 2}));
        let refused = json!({"error": {"code": -32602, "message": "withheld: .env",
            "data": {"code": "withheld", "path": ".env"}}});
        match answer(&refused) {
            Err(Error::Call {
                code,
                message,
                data,
            }) => {
                assert_eq!(code, ErrorCode::Withheld);
                assert_eq!(message, "withheld: .env");
                assert_eq!(data["path"], ".env");
            }
            other => panic!("{other:?}"),
        }
        let no_code = json!({"error": {"code": -32603, "message": "boom"}});
        assert_eq!(
            answer(&no_code).unwrap_err().code(),
            Some(&ErrorCode::Internal)
        );
        let schema =
            json!({"result": {"isError": true, "content": [{"type": "text", "text": "bad"}]}});
        assert_eq!(
            answer(&schema).unwrap_err().code(),
            Some(&ErrorCode::InvalidArgument)
        );
    }
}

#[cfg(test)]
mod client_tests;

#[cfg(test)]
mod package {
    /// SPEC-0366 AK-9: the crate is a preview that builds alone from crates.io.
    #[test]
    fn the_package_is_a_standalone_preview() {
        let manifest = include_str!("../Cargo.toml");
        let readme = include_str!("../README.md");
        assert!(manifest.contains("version = \"0.0."), "{manifest}");
        assert!(manifest.contains("publish = [\"crates-io\"]"));
        assert!(
            !manifest.contains("path ="),
            "no workspace crate: {manifest}"
        );
        let dependencies = manifest.split("[dependencies]").nth(1).unwrap_or_default();
        assert!(!dependencies.contains("ferris-idea"), "no workspace crate");
        for field in [
            "description",
            "license",
            "repository",
            "readme",
            "keywords",
            "categories",
        ] {
            assert!(manifest.contains(&format!("\n{field}")), "{field}");
        }
        assert!(readme.contains("Early preview (0.0.x). The API will change."));
    }
}
