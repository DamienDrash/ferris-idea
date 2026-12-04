//! **Early preview (0.0.x): the API will change.** Calls the capabilities of Ferris IDEA from Rust.
//!
//! A [`Client`] starts `ferris-idea mcp <project> --tools all` and talks to it over its standard
//! streams, the way any MCP client does: the same rights, safe mode, agent log and cancellation as
//! every other caller (`SPEC-0366`). A failed call answers an [`Error::Call`] with a stable
//! [`ErrorCode`] to branch on; the words of its message are free to improve.
//!
//! ```no_run
//! use ferris_idea_sdk::{Client, ErrorCode, Error};
//! use serde_json::json;
//!
//! let mut ide = Client::connect("path/to/project")?;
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
//! The program is `ferris-idea` from `PATH`; [`Client::connect_with`] names another one. Calls block
//! until the answer arrives.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// The MCP revision the client speaks.
const PROTOCOL_VERSION: &str = "2025-06-18";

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
pub struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: u64,
    tools: Option<HashMap<String, String>>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("pid", &self.child.id())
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
            return Err(Error::Protocol("no standard streams".into()));
        };
        let mut client = Client {
            child,
            input: Some(input),
            output: BufReader::new(output),
            next_id: 0,
            tools: None,
        };
        client.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "ferris-idea-sdk", "version": env!("CARGO_PKG_VERSION")},
            }),
        )?;
        client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(client)
    }

    /// Calls the capability `capability` (an id like `workspace.read_file`, or a tool name) with
    /// `arguments` (a JSON object) and returns its answer: the JSON it returned, or its text.
    pub fn call(&mut self, capability: &str, arguments: Value) -> Result<Value, Error> {
        let tool = self.tool_of(capability)?;
        let response = self.request("tools/call", json!({"name": tool, "arguments": arguments}))?;
        answer(&response)
    }

    /// [`Client::call`] with typed arguments and a typed answer.
    pub fn call_as<A: serde::Serialize, R: DeserializeOwned>(
        &mut self,
        capability: &str,
        arguments: &A,
    ) -> Result<R, Error> {
        let arguments = serde_json::to_value(arguments).map_err(Error::Decode)?;
        serde_json::from_value(self.call(capability, arguments)?).map_err(Error::Decode)
    }

    /// Every capability of the registry, sorted by id, without schemas.
    pub fn capabilities(&mut self) -> Result<Vec<Capability>, Error> {
        let listed = self.call("capabilities", json!({}))?;
        serde_json::from_value(listed["capabilities"].clone()).map_err(Error::Decode)
    }

    /// One capability, found by id or tool name, with its input and output schemas.
    pub fn capability(&mut self, id: &str) -> Result<Capability, Error> {
        let listed = self.call("capabilities", json!({"id": id}))?;
        serde_json::from_value(listed).map_err(Error::Decode)
    }

    /// Closes the program's input and waits for it to end.
    pub fn close(mut self) -> Result<std::process::ExitStatus, Error> {
        self.input = None;
        Ok(self.child.wait()?)
    }

    /// The tool that carries `capability`: a name without a dot is a tool name; an id is looked up
    /// in the registry once.
    fn tool_of(&mut self, capability: &str) -> Result<String, Error> {
        if !capability.contains('.') {
            return Ok(capability.to_owned());
        }
        if self.tools.is_none() {
            let tools = self
                .capabilities()?
                .into_iter()
                .map(|c| (c.id, c.tool))
                .collect();
            self.tools = Some(tools);
        }
        self.tools
            .as_ref()
            .and_then(|t| t.get(capability).cloned())
            .ok_or_else(|| Error::Call {
                code: ErrorCode::UnknownTool,
                message: format!("no capability `{capability}`"),
                data: Value::Null,
            })
    }

    fn send(&mut self, message: &Value) -> Result<(), Error> {
        let input = self
            .input
            .as_mut()
            .ok_or_else(|| Error::Protocol("the client is closed".into()))?;
        let mut line = message.to_string();
        line.push('\n');
        input.write_all(line.as_bytes())?;
        input.flush()?;
        Ok(())
    }

    /// Sends a request and reads until its response; requests of the server are answered as not
    /// supported, notifications are skipped.
    fn request(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        loop {
            let mut line = String::new();
            if self.output.read_line(&mut line)? == 0 {
                return Err(Error::Protocol(format!(
                    "the program ended before answering `{method}`"
                )));
            }
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message.get("method").is_some() {
                if let Some(their_id) = message.get("id") {
                    self.send(&json!({
                        "jsonrpc": "2.0", "id": their_id,
                        "error": {"code": -32601, "message": "not supported by ferris-idea-sdk"},
                    }))?;
                }
                continue;
            }
            if message["id"] == json!(id) {
                if method != "tools/call"
                    && let Some(e) = message.get("error")
                {
                    return Err(call_error(e));
                }
                return Ok(message);
            }
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.input = None;
        // A program still busy after its input closed is ended.
        for _ in 0..20 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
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
