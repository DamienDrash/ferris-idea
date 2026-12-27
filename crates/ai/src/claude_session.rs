//! A plan session's protocol with Claude Code over `stream-json` (`SPEC-0368` behaviours 15, 19,
//! 22 and 26–30, 33): the arguments a session starts with, the prompt and control-request lines
//! it writes, the lines it reads as typed events, the checks of every `init`, and the approval
//! tool's shapes. Pure functions: the process and the window come in later steps.
//!
//! Everything Claude Code writes is untrusted data. Only the fields named here are read; others —
//! among them `credential_expires_at`, hook output, the person's plugin, skill and command names —
//! are skipped by the parser and never kept (S8).

use serde::Deserialize;
use serde_json::{Value, json};

use crate::claude_plan::{Reason, Version};

/// The longest line read; a longer one is `protocol_mismatch` (behaviour 26).
pub const MAX_LINE: usize = 16 * 1024 * 1024;

/// The MCP server of the session bridge (behaviour 20) and its approval tool (behaviour 22).
pub const BRIDGE: &str = "ferris-idea";
/// The approval tool as Claude Code names it.
pub const APPROVE_TOOL: &str = "mcp__ferris-idea__approve";

/// A plan session's mode (behaviour 15): only these three can be chosen; never a mode without
/// questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Asks before changes (the default).
    Manual,
    /// Edits without asking.
    AcceptEdits,
    /// Plans only.
    Plan,
}

impl Mode {
    /// The value of `--permission-mode` and `set_permission_mode`.
    pub fn id(self) -> &'static str {
        match self {
            Mode::Manual => "manual",
            Mode::AcceptEdits => "acceptEdits",
            Mode::Plan => "plan",
        }
    }

    /// The mode Claude Code reports (`init.permissionMode`, `status.permissionMode`); 2.1.334
    /// reports `manual` as `default` (behaviour 27). `None` for any other value.
    pub fn from_reported(value: &str) -> Option<Mode> {
        match value {
            "manual" | "default" => Some(Mode::Manual),
            "acceptEdits" => Some(Mode::AcceptEdits),
            "plan" => Some(Mode::Plan),
            _ => None,
        }
    }
}

/// Modes that never ask: a session reporting one is stopped (behaviour 27).
pub const MODES_WITHOUT_QUESTIONS: [&str; 3] = ["bypassPermissions", "dontAsk", "auto"];

/// The rights the person granted agents (SPEC-0053) that decide Claude Code's built-in tools.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rights {
    /// Edit files.
    pub edit: bool,
    /// Run commands.
    pub run: bool,
    /// Use the network.
    pub network: bool,
}

/// Which tools a session has (behaviour 19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSet {
    /// Claude Code's built-in tools by the person's rights, and Ferris IDEA's through the bridge.
    ClaudeAndFerris,
    /// Ferris IDEA's tools only (`--tools ""`): chats and safe mode.
    FerrisOnly,
}

/// Which Claude Code configuration the person allowed (behaviour 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigUse {
    /// Nothing: `--restricted` (the default).
    Nothing,
    /// The person's own level: `--setting-sources user`.
    Mine,
    /// Both levels and the project's `.mcp.json`.
    MineAndProject,
}

/// Every built-in tool of Claude Code 2.1.334 that OBS-0131 listed. Tools the session does not
/// get are named in `--disallowedTools`, so none stays on by a later default (behaviour 19).
pub const BUILT_IN: [&str; 29] = [
    "Read",
    "Glob",
    "Grep",
    "Edit",
    "Write",
    "NotebookEdit",
    "Bash",
    "WebFetch",
    "WebSearch",
    "ExitPlanMode",
    "Task",
    "AskUserQuestion",
    "CronDelete",
    "CronList",
    "DesignSync",
    "EnterPlanMode",
    "EnterWorktree",
    "ExitWorktree",
    "ListAgents",
    "McpTaskCheck",
    "PushNotification",
    "ReportFindings",
    "ScheduleWakeup",
    "SendMessage",
    "SendToProject",
    "SendToProjectContext",
    "Skill",
    "TaskStop",
    "ToolSearch",
];

/// How a session starts (behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// A new session id (UUID v4), or `None` with [`Start::resume`].
    pub session_id: Option<String>,
    /// The id of a session continued in a new process.
    pub resume: Option<String>,
    /// The mode.
    pub mode: Mode,
    /// The tools.
    pub tools: ToolSet,
    /// The person's agent rights.
    pub rights: Rights,
    /// The configuration allowed.
    pub config: ConfigUse,
    /// The project is not trusted (SPEC-0278): Ferris IDEA tools only and `--restricted`
    /// whatever was allowed (behaviour 24).
    pub safe_mode: bool,
    /// The session's MCP configuration file.
    pub mcp_config: String,
    /// The project's `.mcp.json`, used only with [`ConfigUse::MineAndProject`].
    pub project_mcp: Option<String>,
    /// The model, when chosen.
    pub model: Option<String>,
    /// The effort, when chosen.
    pub effort: Option<String>,
    /// The window found nothing outside this start that could allow an edit without a question
    /// (`--ask-edits`, v2.10 behaviour 19a). False keeps the edit tools off without the edit right.
    pub ask_edits: bool,
}

/// How a session changes files with Claude Code's own tools (v2.10 behaviour 19a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edits {
    /// The person granted agents the edit right.
    Granted,
    /// Without the right: the person is asked about every single change.
    Asked,
    /// Not at all: a change could happen without a question, or the session has no such tools.
    Off,
}

/// Why Edits without asking is refused without the edit right (behaviour 19a).
pub const NO_UNASKED_EDITS: &str = "Claude can't edit without asking here, because agents don't have the right to change files in this project. It goes on asking you before each change.";

/// Whether a model or effort name is acceptable: letters, digits, `.`, `-`, `_`, `[`, `]`, at most
/// 64 characters (behaviour 15).
pub fn plain_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']'))
}

impl Start {
    /// How this session changes files (behaviour 19a): asked only where no permission rule, hook
    /// or mode can answer in the person's place.
    pub fn edits(&self) -> Edits {
        if self.tools != ToolSet::ClaudeAndFerris || self.safe_mode {
            Edits::Off
        } else if self.rights.edit {
            Edits::Granted
        } else if self.ask_edits && self.config == ConfigUse::Nothing {
            Edits::Asked
        } else {
            Edits::Off
        }
    }

    /// The tools the session gets, then the built-in tools it does not (behaviour 19).
    pub fn tools(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut allowed: Vec<&'static str> = Vec::new();
        if self.tools == ToolSet::ClaudeAndFerris && !self.safe_mode {
            allowed.extend(["Read", "Glob", "Grep"]);
            if self.edits() != Edits::Off {
                allowed.extend(["Edit", "Write", "NotebookEdit"]);
                // A command can change files too, and a rule could allow it (behaviour 19a).
                if self.rights.run {
                    allowed.push("Bash");
                }
            }
            if self.rights.network {
                allowed.extend(["WebFetch", "WebSearch"]);
            }
            if self.mode == Mode::Plan {
                allowed.push("ExitPlanMode");
            }
        }
        let disallowed = BUILT_IN
            .iter()
            .copied()
            .filter(|t| !allowed.contains(t))
            .collect();
        (allowed, disallowed)
    }

    /// The arguments, in the order of behaviour 15; refuses a model or effort of another form.
    /// Never `--bare`, a mode without questions, `--allowedTools`, `--add-dir`, `--plugin-dir`,
    /// `--settings` or a prompt.
    pub fn arguments(&self) -> Result<Vec<String>, String> {
        if self.mode == Mode::AcceptEdits && !self.rights.edit {
            return Err(NO_UNASKED_EDITS.into());
        }
        let mut a: Vec<String> = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
        ]
        .map(str::to_owned)
        .to_vec();
        match (&self.session_id, &self.resume) {
            (_, Some(id)) => a.extend(["--resume".into(), id.clone()]),
            (Some(id), None) => a.extend(["--session-id".into(), id.clone()]),
            (None, None) => return Err("a session needs an id".into()),
        }
        a.extend([
            "--permission-mode".into(),
            self.mode.id().into(),
            "--permission-prompts".into(),
            "host".into(),
            "--permission-prompt-tool".into(),
            APPROVE_TOOL.into(),
            "--mcp-config".into(),
            self.mcp_config.clone(),
        ]);
        let config = if self.safe_mode {
            ConfigUse::Nothing
        } else {
            self.config
        };
        if config == ConfigUse::MineAndProject
            && let Some(project) = &self.project_mcp
        {
            a.push(project.clone());
        }
        a.push("--strict-mcp-config".into());
        match config {
            ConfigUse::Nothing => a.push("--restricted".into()),
            ConfigUse::Mine => a.extend(["--setting-sources".into(), "user".into()]),
            ConfigUse::MineAndProject => {
                a.extend(["--setting-sources".into(), "user,project,local".into()])
            }
        }
        let (allowed, disallowed) = self.tools();
        a.extend([
            "--tools".into(),
            allowed.join(","),
            "--disallowedTools".into(),
            disallowed.join(","),
        ]);
        for (flag, value) in [("--model", &self.model), ("--effort", &self.effort)] {
            if let Some(v) = value {
                if !plain_name(v) {
                    return Err(format!("{flag} takes letters, digits, . - _ [ ] only"));
                }
                a.extend([flag.to_owned(), v.clone()]);
            }
        }
        Ok(a)
    }
}

/// One prompt as a line on standard input (behaviour 28); attachments follow as text.
pub fn prompt_line(text: &str, attachments: &[String]) -> String {
    let mut content = vec![json!({"type": "text", "text": text})];
    content.extend(
        attachments
            .iter()
            .map(|a| json!({"type": "text", "text": a})),
    );
    json!({"type": "user", "message": {"role": "user", "content": content}}).to_string()
}

/// A control request (behaviour 28): `initialize`, `interrupt`, `set_model` with `model`,
/// `set_permission_mode` with `mode`.
pub fn control_line(request_id: &str, subtype: &str, extra: Option<(&str, &str)>) -> String {
    let mut request = json!({"subtype": subtype});
    if let Some((k, v)) = extra {
        request[k] = json!(v);
    }
    json!({"type": "control_request", "request_id": request_id, "request": request}).to_string()
}

// ---------------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------------

/// An MCP server as `init` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct McpServer {
    /// Its name.
    pub name: String,
    /// `connected`, `failed`, …
    #[serde(default)]
    pub status: String,
}

/// The fields of `system` / `init` that are read (behaviour 26).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Init {
    /// The session id.
    #[serde(default)]
    pub session_id: String,
    /// The tools offered.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The MCP servers.
    #[serde(default)]
    pub mcp_servers: Vec<McpServer>,
    /// The model chosen (not necessarily the one used, behaviour 30).
    #[serde(default)]
    pub model: String,
    /// The mode as reported.
    #[serde(default, rename = "permissionMode")]
    pub permission_mode: String,
    /// Where the credentials came from: `none` for the stored sign-in.
    #[serde(default, rename = "apiKeySource")]
    pub api_key_source: String,
    /// The version.
    #[serde(default)]
    pub claude_code_version: String,
}

/// Tokens of a turn or a model; `None` for a count that was not reported.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Tokens {
    /// Input tokens.
    #[serde(default, alias = "inputTokens")]
    pub input_tokens: Option<u64>,
    /// Output tokens.
    #[serde(default, alias = "outputTokens")]
    pub output_tokens: Option<u64>,
    /// Tokens written to the cache.
    #[serde(default, alias = "cacheCreationInputTokens")]
    pub cache_creation_input_tokens: Option<u64>,
    /// Tokens read from the cache.
    #[serde(default, alias = "cacheReadInputTokens")]
    pub cache_read_input_tokens: Option<u64>,
}

/// One model's use as `result.modelUsage` counts it: since Claude Code's process started, until
/// [`TurnResult::keep_own_use`] leaves the turn's own.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ModelUse {
    /// Its tokens.
    #[serde(flatten)]
    pub tokens: Tokens,
    /// The API-price estimate.
    #[serde(default, rename = "costUSD")]
    pub cost_usd: Option<f64>,
}

impl ModelUse {
    /// What was used since `before`, the last count of the same process; `None` when nothing was.
    /// A figure unknown in either count stays unknown, and one that fell is a new count.
    fn since(&self, before: &ModelUse) -> Option<ModelUse> {
        if self == before {
            return None;
        }
        let (now, old) = (&self.tokens, &before.tokens);
        let tokens = [
            (now.input_tokens, old.input_tokens),
            (now.output_tokens, old.output_tokens),
            (
                now.cache_creation_input_tokens,
                old.cache_creation_input_tokens,
            ),
            (now.cache_read_input_tokens, old.cache_read_input_tokens),
        ];
        let fell = tokens
            .iter()
            .any(|(n, o)| n.zip(*o).is_some_and(|(n, o)| n < o))
            || self
                .cost_usd
                .zip(before.cost_usd)
                .is_some_and(|(n, o)| n < o);
        if fell {
            return Some(self.clone());
        }
        let [input, output, written, read] = tokens.map(|(n, o)| n.zip(o).map(|(n, o)| n - o));
        Some(ModelUse {
            tokens: Tokens {
                input_tokens: input,
                output_tokens: output,
                cache_creation_input_tokens: written,
                cache_read_input_tokens: read,
            },
            cost_usd: self.cost_usd.zip(before.cost_usd).map(|(n, o)| n - o),
        })
    }
}

/// How a turn ended (behaviour 26's table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// `success`, not an error, `completed`.
    Done,
    /// `error_during_execution` / `aborted_streaming`: stopped, not an error.
    Stopped,
    /// `success` with `is_error` and `api_error`: the reason of behaviour 33 decides.
    ApiError,
    /// Any other error, with its `terminal_reason`.
    Failed(String),
}

/// The fields of `result` that are read; `credential_expires_at` and the rest are skipped.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TurnResult {
    /// `success`, `error_during_execution`, …
    #[serde(default)]
    pub subtype: String,
    /// Whether it is an error.
    #[serde(default)]
    pub is_error: bool,
    /// Why the turn ended.
    #[serde(default)]
    pub terminal_reason: String,
    /// The turn's duration.
    #[serde(default)]
    pub duration_ms: u64,
    /// Turns of the agent loop.
    #[serde(default)]
    pub num_turns: u64,
    /// The API-price estimate.
    #[serde(default)]
    pub total_cost_usd: Option<f64>,
    /// The turn's tokens.
    #[serde(default)]
    pub usage: Tokens,
    /// Per model.
    #[serde(default, rename = "modelUsage")]
    pub model_usage: std::collections::BTreeMap<String, ModelUse>,
}

impl Tokens {
    /// All input tokens, with the cache's; `None` when none was reported.
    pub fn input(&self) -> Option<u64> {
        let parts = [
            self.input_tokens,
            self.cache_creation_input_tokens,
            self.cache_read_input_tokens,
        ];
        parts.into_iter().flatten().reduce(u64::saturating_add)
    }
}

impl TurnResult {
    /// Leaves in `modelUsage` only what this turn used (v2.14 behaviour 29): Claude Code's counts
    /// add up over its process. `counted` holds the process's last counts; a model the turn did
    /// not use goes.
    pub fn keep_own_use(&mut self, counted: &mut std::collections::BTreeMap<String, ModelUse>) {
        if self.model_usage.is_empty() {
            return;
        }
        let now = std::mem::take(&mut self.model_usage);
        for (model, total) in &now {
            let own = match counted.get(model) {
                Some(before) => total.since(before),
                None => Some(total.clone()),
            };
            self.model_usage.extend(own.map(|u| (model.clone(), u)));
        }
        if self.model_usage.is_empty() {
            // The turn ended before a model answered: the process's total is not its price.
            self.total_cost_usd = None;
        }
        *counted = now;
    }

    /// The outcome (behaviour 26).
    pub fn outcome(&self) -> Outcome {
        match (
            self.subtype.as_str(),
            self.is_error,
            self.terminal_reason.as_str(),
        ) {
            ("success", false, _) => Outcome::Done,
            ("error_during_execution", true, "aborted_streaming") => Outcome::Stopped,
            ("success", true, "api_error") => Outcome::ApiError,
            _ => Outcome::Failed(if self.terminal_reason.is_empty() {
                self.subtype.clone()
            } else {
                self.terminal_reason.clone()
            }),
        }
    }

    /// The models actually used, from `modelUsage`'s keys (behaviour 30).
    pub fn models(&self) -> Vec<String> {
        self.model_usage.keys().cloned().collect()
    }
}

/// One window of a limit report (behaviour 29).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LimitWindow {
    /// `allowed`, `allowed_warning`, `rejected`, …
    #[serde(default)]
    pub status: String,
    /// When it resets, Unix seconds.
    #[serde(default, rename = "resetsAt")]
    pub resets_at: Option<u64>,
    /// How much is used, 0 to 1.
    #[serde(default)]
    pub utilization: Option<f64>,
    /// The threshold passed.
    #[serde(default, rename = "surpassedThreshold")]
    pub surpassed_threshold: Option<f64>,
}

/// `rate_limit_event.rate_limit_info`, the fields that are read (behaviour 29).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Limit {
    /// The window's state.
    #[serde(flatten)]
    pub window: LimitWindow,
    /// `seven_day`, `five_hour`, …
    #[serde(default, rename = "rateLimitType")]
    pub kind: String,
    /// Every window.
    #[serde(default, rename = "unifiedWindows")]
    pub windows: std::collections::BTreeMap<String, LimitWindow>,
    /// Extra usage in use.
    #[serde(default, rename = "isUsingOverage")]
    pub using_overage: bool,
}

/// A window's name as shown.
pub fn window_name(kind: &str) -> String {
    match kind {
        "seven_day" => "weekly".into(),
        "five_hour" => "5-hour".into(),
        other => other.replace('_', " "),
    }
}

/// A limit state as shown.
pub fn limit_state(status: &str) -> String {
    match status {
        "allowed" => "within limits".into(),
        "allowed_warning" => "close to the limit".into(),
        "rejected" => "limit reached".into(),
        other => other.replace('_', " "),
    }
}

impl Limit {
    /// This report, with the windows only the report `before` it named (behaviour 29: the latest
    /// per window counts).
    pub fn after(mut self, before: Option<Limit>) -> Limit {
        if let Some(b) = before {
            for (kind, window) in b.windows.into_iter().chain([(b.kind, b.window)]) {
                if kind != self.kind {
                    self.windows.entry(kind).or_insert(window);
                }
            }
        }
        self
    }

    /// "close to the limit — 73 % of the weekly limit used", with the reset time given by the
    /// caller's clock format (behaviour 29).
    pub fn summary(&self, reset: impl Fn(u64) -> String) -> String {
        let mut s = limit_state(&self.window.status);
        if let Some(u) = self.window.utilization {
            s.push_str(&format!(
                " — {} % of the {} limit used",
                (u * 100.0).round() as i64,
                window_name(&self.kind)
            ));
        }
        if let Some(at) = self.window.resets_at {
            s.push_str(&format!(", resets {}", reset(at)));
        }
        if self.using_overage {
            s.push_str(", using extra usage");
        }
        s
    }

    /// `limit_reached` when the window is rejected (behaviour 33).
    pub fn reason(&self, reset: impl Fn(u64) -> String) -> Option<Reason> {
        (self.window.status == "rejected").then(|| Reason::LimitReached {
            window: window_name(&self.kind),
            until: self.window.resets_at.map(reset).unwrap_or_default(),
        })
    }
}

/// Who allowed a tool call (behaviour 22), from `tool_result_meta[].permission_decision.source`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowedBy {
    /// `user_temporary`: "allowed by you".
    Person,
    /// `config`: "allowed by Claude Code without asking" (warning style), with the reason type.
    ClaudeCode(Option<String>),
    /// `user_reject`: "not allowed".
    NotAllowed,
    /// Another source, by its name.
    Other(String),
}

impl AllowedBy {
    fn of(source: &str, reason: Option<&str>) -> AllowedBy {
        match source {
            "user_temporary" => AllowedBy::Person,
            "config" => AllowedBy::ClaudeCode(reason.map(str::to_owned)),
            "user_reject" => AllowedBy::NotAllowed,
            other => AllowedBy::Other(other.to_owned()),
        }
    }

    /// The words on the tool row.
    pub fn words(&self) -> String {
        match self {
            AllowedBy::Person => "allowed by you".into(),
            AllowedBy::ClaudeCode(None) => "allowed by Claude Code without asking".into(),
            AllowedBy::ClaudeCode(Some(r)) => {
                format!("allowed by Claude Code without asking ({r})")
            }
            AllowedBy::NotAllowed => "not allowed".into(),
            AllowedBy::Other(s) => s.clone(),
        }
    }

    /// Whether the row is drawn in the warning style.
    pub fn warns(&self) -> bool {
        matches!(self, AllowedBy::ClaudeCode(_))
    }
}

/// A tool call's kind, for its icon (behaviour 26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// Reading a file.
    Read,
    /// Changing a file.
    Edit,
    /// Searching.
    Search,
    /// Running a command.
    Execute,
    /// Fetching from the network.
    Fetch,
    /// Planning.
    Think,
    /// Anything else, Ferris IDEA's tools among them.
    Other,
}

/// The kind of a tool by its name.
pub fn tool_kind(name: &str) -> ToolKind {
    match name {
        "Read" => ToolKind::Read,
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => ToolKind::Edit,
        "Glob" | "Grep" | "WebSearch" => ToolKind::Search,
        "Bash" => ToolKind::Execute,
        "WebFetch" => ToolKind::Fetch,
        "ExitPlanMode" | "EnterPlanMode" => ToolKind::Think,
        _ => ToolKind::Other,
    }
}

/// One `assistant` message's block (behaviour 26).
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Text.
    Text(String),
    /// A tool call.
    ToolUse {
        /// The call's id.
        id: String,
        /// The tool.
        name: String,
        /// Its input.
        input: Value,
    },
    /// Thinking (2.1.334 sends it without text).
    Thinking(String),
}

/// What one line says (behaviour 26).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `system` / `init`.
    Init(Box<Init>),
    /// `system` / `status`: waiting for Claude; a mode change.
    Status {
        /// `requesting`.
        requesting: bool,
        /// The mode, when reported.
        mode: Option<String>,
    },
    /// `system` / `thinking_tokens`: the estimate so far.
    Thinking(u64),
    /// A streamed piece of text.
    Text(String),
    /// A piece of a tool call's input.
    ToolInput(String),
    /// A finished message: its model and blocks.
    Assistant {
        /// The model actually used.
        model: String,
        /// Its blocks.
        blocks: Vec<Block>,
    },
    /// An authentication failure without a model call (behaviour 33): `no_credential`, or the
    /// HTTP status of a displacing key.
    AuthFailed {
        /// `api_error`, when given.
        api_error: Option<String>,
        /// `api_error_status`, when given.
        status: Option<u16>,
    },
    /// Another error message from Claude Code (shown as untrusted text).
    ApiError(String),
    /// A tool's result, shortened by the caller, with who allowed the call.
    ToolResult {
        /// The call's id.
        tool_use_id: String,
        /// The result's text.
        text: String,
        /// Whether it is an error.
        is_error: bool,
        /// Who allowed it.
        allowed_by: Option<AllowedBy>,
    },
    /// `[Request interrupted by user]`: the stopped marker, not the person's words.
    Interrupted,
    /// The end of a turn.
    Result(Box<TurnResult>),
    /// A limit report.
    RateLimit(Box<Limit>),
    /// The answer to a control request.
    ControlResponse {
        /// The request's id.
        request_id: String,
        /// Whether it succeeded.
        ok: bool,
        /// Its answer.
        response: Value,
    },
    /// `hook_started` / `hook_response`: counted by event name, never shown (behaviour 26).
    Hook(String),
    /// A type or subtype Ferris IDEA does not know: counted, not shown.
    Unknown(String),
}

/// A line that is not what Ferris IDEA reads (`protocol_mismatch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch(pub &'static str);

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Reads one line of standard output (behaviour 26).
pub fn parse_line(line: &str) -> Result<Event, Mismatch> {
    if line.len() > MAX_LINE {
        return Err(Mismatch("a line longer than 16 MiB"));
    }
    let v: Value =
        serde_json::from_str(line.trim()).map_err(|_| Mismatch("a line that is not JSON"))?;
    let kind = v["type"]
        .as_str()
        .ok_or(Mismatch("a line without a type"))?;
    let sub = v["subtype"].as_str().unwrap_or_default();
    Ok(match (kind, sub) {
        ("system", "init") => Event::Init(Box::new(
            Init::deserialize(&v).map_err(|_| Mismatch("an init of another form"))?,
        )),
        ("system", "status") => Event::Status {
            requesting: v["status"] == "requesting",
            mode: v["permissionMode"].as_str().map(str::to_owned),
        },
        ("system", "thinking_tokens") => {
            Event::Thinking(v["estimated_tokens"].as_u64().unwrap_or_default())
        }
        ("system", "hook_started" | "hook_response") => {
            Event::Hook(v["hook_event"].as_str().unwrap_or(sub).to_owned())
        }
        ("stream_event", _) => {
            let delta = &v["event"]["delta"];
            match delta["type"].as_str() {
                Some("text_delta") => {
                    Event::Text(delta["text"].as_str().unwrap_or_default().into())
                }
                Some("input_json_delta") => {
                    Event::ToolInput(delta["partial_json"].as_str().unwrap_or_default().into())
                }
                _ => Event::Unknown(format!(
                    "stream_event/{}",
                    v["event"]["type"].as_str().unwrap_or_default()
                )),
            }
        }
        ("assistant", _) => {
            let m = &v["message"];
            if v["error"] == "authentication_failed" {
                Event::AuthFailed {
                    api_error: v["api_error"].as_str().map(str::to_owned),
                    status: v["api_error_status"].as_u64().map(|s| s as u16),
                }
            } else if v["is_api_error_message"] == true
                || v.get("error").is_some_and(|e| !e.is_null())
            {
                Event::ApiError(text_of(&m["content"]))
            } else {
                let blocks = m["content"]
                    .as_array()
                    .map(|all| {
                        all.iter()
                            .filter_map(|b| match b["type"].as_str()? {
                                "text" => Some(Block::Text(b["text"].as_str()?.to_owned())),
                                "tool_use" => Some(Block::ToolUse {
                                    id: b["id"].as_str().unwrap_or_default().into(),
                                    name: b["name"].as_str().unwrap_or_default().into(),
                                    input: b["input"].clone(),
                                }),
                                "thinking" => Some(Block::Thinking(
                                    b["thinking"].as_str().unwrap_or_default().into(),
                                )),
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Event::Assistant {
                    model: m["model"].as_str().unwrap_or_default().into(),
                    blocks,
                }
            }
        }
        ("user", _) => {
            let content = &v["message"]["content"];
            let first = content.as_array().and_then(|a| a.first());
            match first {
                Some(b) if b["type"] == "tool_result" => {
                    let decision = v["tool_result_meta"]
                        .as_array()
                        .and_then(|m| m.first())
                        .map(|m| &m["permission_decision"]);
                    Event::ToolResult {
                        tool_use_id: b["tool_use_id"].as_str().unwrap_or_default().into(),
                        text: text_of(&b["content"]),
                        is_error: b["is_error"] == true,
                        allowed_by: decision.and_then(|d| {
                            Some(AllowedBy::of(
                                d["source"].as_str()?,
                                d["reason_type"].as_str(),
                            ))
                        }),
                    }
                }
                _ if text_of(content).trim() == "[Request interrupted by user]" => {
                    Event::Interrupted
                }
                _ => Event::Unknown("user".into()),
            }
        }
        ("result", _) => Event::Result(Box::new(
            TurnResult::deserialize(&v).map_err(|_| Mismatch("a result of another form"))?,
        )),
        ("rate_limit_event", _) => Event::RateLimit(Box::new(
            Limit::deserialize(&v["rate_limit_info"])
                .map_err(|_| Mismatch("a limit report of another form"))?,
        )),
        ("control_response", _) => {
            let r = &v["response"];
            Event::ControlResponse {
                request_id: r["request_id"].as_str().unwrap_or_default().into(),
                ok: r["subtype"] == "success",
                response: r["response"].clone(),
            }
        }
        (k, "") => Event::Unknown(k.into()),
        (k, s) => Event::Unknown(format!("{k}/{s}")),
    })
}

// ---------------------------------------------------------------------------------------------
// Checks
// ---------------------------------------------------------------------------------------------

/// What every `init` is checked against (behaviour 27).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    /// The built-in tools in `--tools`.
    pub tools: Vec<&'static str>,
    /// The mode asked for.
    pub mode: Mode,
    /// The person chose Continue for this session under `not_a_plan`.
    pub not_a_plan_allowed: bool,
    /// The person granted agents the edit right: a mode that edits without asking may run.
    pub edits_granted: bool,
}

/// Whether Claude Code may run in the mode it reports (v2.10 behaviour 27): never one without
/// questions, and one that edits without asking only with the edit right.
pub fn mode_may_run(reported: &str, edits_granted: bool) -> bool {
    !MODES_WITHOUT_QUESTIONS.contains(&reported)
        && (edits_granted || Mode::from_reported(reported) != Some(Mode::AcceptEdits))
}

/// What a passed `init` asks of the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitCheck {
    /// Everything as asked.
    Passed,
    /// The mode differs, but asks: shown in the warning style.
    OtherMode(String),
}

/// Checks one `init` (behaviour 27); a failure stops the turn before any tool runs.
pub fn check_init(init: &Init, expected: &Expected) -> Result<InitCheck, Reason> {
    let version = Version::parse(&format!("{} (Claude Code)", init.claude_code_version));
    if !init
        .mcp_servers
        .iter()
        .any(|s| s.name == BRIDGE && s.status == "connected")
    {
        return Err(Reason::BridgeFailed);
    }
    let foreign = init
        .tools
        .iter()
        .any(|t| !t.starts_with("mcp__") && !expected.tools.contains(&t.as_str()));
    if foreign {
        return Err(Reason::ProtocolMismatch(version));
    }
    if init.api_key_source != "none" && !expected.not_a_plan_allowed {
        let source = crate::claude_plan::plain(&init.api_key_source);
        return Err(Reason::SignInNotUsed(source));
    }
    if MODES_WITHOUT_QUESTIONS.contains(&init.permission_mode.as_str()) {
        return Err(Reason::ProtocolMismatch(version));
    }
    if !mode_may_run(&init.permission_mode, expected.edits_granted) {
        return Err(Reason::UnaskedChange);
    }
    Ok(match Mode::from_reported(&init.permission_mode) {
        Some(m) if m == expected.mode => InitCheck::Passed,
        _ => InitCheck::OtherMode(init.permission_mode.clone()),
    })
}

/// The reason of an authentication failure, from `auth status` run at once (behaviour 33): still
/// signed in is `sign_in_not_used`, signed out `signed_out`.
pub fn auth_failure(still_signed_in: bool, source: Option<&str>) -> Reason {
    if still_signed_in {
        Reason::SignInNotUsed(source.and_then(crate::claude_plan::plain))
    } else {
        Reason::SignedOut
    }
}

/// The header's model (behaviour 30): the model used, and the one chosen when they differ
/// (`true`: drawn in the warning style).
pub fn model_line(chosen: &str, used: &str) -> (String, bool) {
    let short = |m: &str| m.trim_start_matches("claude-").to_owned();
    if used.is_empty() || chosen.is_empty() || used.contains(chosen) || chosen == used {
        let shown = if used.is_empty() { chosen } else { used };
        return (short(shown), false);
    }
    (format!("{} · chosen: {}", short(used), short(chosen)), true)
}

// ---------------------------------------------------------------------------------------------
// Approvals
// ---------------------------------------------------------------------------------------------

/// One approval request of the bridge's `approve` tool (behaviour 22).
#[derive(Debug, Clone, PartialEq)]
pub struct Approval {
    /// The tool asked for.
    pub tool_name: String,
    /// Its input, answered unchanged on allow.
    pub input: Value,
    /// The call's id.
    pub tool_use_id: String,
}

/// Reads `approve`'s arguments; `None` for another shape (denied and counted as
/// `protocol_mismatch`).
pub fn approval(arguments: &Value) -> Option<Approval> {
    let o = arguments.as_object()?;
    Some(Approval {
        tool_name: o.get("tool_name")?.as_str()?.to_owned(),
        input: o.get("input").filter(|i| i.is_object())?.clone(),
        tool_use_id: o.get("tool_use_id")?.as_str()?.to_owned(),
    })
}

impl Approval {
    /// A call of the bridge's own tools: allowed without a card, the bridge applies the rights.
    pub fn is_bridge_tool(&self) -> bool {
        self.tool_name.starts_with("mcp__ferris-idea__")
    }
}

/// The answer text for allow: the input as received.
pub fn allow(input: &Value) -> String {
    json!({"behavior": "allow", "updatedInput": input}).to_string()
}

/// The answer text for deny, with the person's reason or the default.
pub fn deny(reason: Option<&str>) -> String {
    let message = reason
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .unwrap_or("Not allowed in Ferris IDEA");
    json!({"behavior": "deny", "message": message}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> Start {
        Start {
            session_id: Some("11111111-2222-4333-8444-555555555555".into()),
            resume: None,
            mode: Mode::Manual,
            tools: ToolSet::ClaudeAndFerris,
            rights: Rights {
                edit: true,
                run: false,
                network: false,
            },
            config: ConfigUse::Nothing,
            safe_mode: false,
            mcp_config: "/s/mcp.json".into(),
            project_mcp: Some("/p/.mcp.json".into()),
            model: None,
            effort: None,
            ask_edits: false,
        }
    }

    fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    }

    /// AK-9 (arguments part): an agent session, a chat, a continued session, a trusted project
    /// with its configuration, safe mode; never `--bare` or a mode without questions; `--tools`
    /// never `default`, no `Bash` without the run right, the rest in `--disallowedTools`.
    #[test]
    fn arguments_follow_the_rights_and_the_configuration() {
        let a = start().arguments().unwrap();
        assert_eq!(
            &a[..7],
            [
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages"
            ]
        );
        assert_eq!(
            after(&a, "--session-id"),
            Some("11111111-2222-4333-8444-555555555555")
        );
        assert_eq!(after(&a, "--permission-mode"), Some("manual"));
        assert_eq!(after(&a, "--permission-prompt-tool"), Some(APPROVE_TOOL));
        assert_eq!(
            after(&a, "--tools"),
            Some("Read,Glob,Grep,Edit,Write,NotebookEdit")
        );
        let off = after(&a, "--disallowedTools").unwrap();
        for t in [
            "Bash",
            "WebFetch",
            "Task",
            "Skill",
            "ExitPlanMode",
            "ToolSearch",
        ] {
            assert!(off.split(',').any(|x| x == t), "{t} off: {off}");
        }
        assert!(a.contains(&"--restricted".to_owned()));
        assert!(!a.contains(&"--setting-sources".to_owned()));
        assert!(!a.contains(&"/p/.mcp.json".to_owned()), "not allowed");
        for never in [
            "--bare",
            "--dangerously-skip-permissions",
            "--allowedTools",
            "--add-dir",
            "--plugin-dir",
            "--settings",
            "default",
            "bypassPermissions",
            "dontAsk",
            "auto",
        ] {
            assert!(!a.iter().any(|x| x == never), "{never}");
        }
        // A chat: Ferris IDEA tools only.
        let mut chat = start();
        chat.tools = ToolSet::FerrisOnly;
        let a = chat.arguments().unwrap();
        assert_eq!(after(&a, "--tools"), Some(""));
        assert_eq!(
            after(&a, "--disallowedTools").unwrap().split(',').count(),
            BUILT_IN.len()
        );
        // Continued, with both configurations, run and network rights, plan mode, a model.
        let mut s = start();
        s.resume = Some("abc".into());
        s.config = ConfigUse::MineAndProject;
        s.rights = Rights {
            edit: true,
            run: true,
            network: true,
        };
        s.mode = Mode::Plan;
        s.model = Some("opus".into());
        s.effort = Some("low".into());
        let a = s.arguments().unwrap();
        assert_eq!(after(&a, "--resume"), Some("abc"));
        assert!(!a.contains(&"--session-id".to_owned()));
        assert_eq!(after(&a, "--mcp-config"), Some("/s/mcp.json"));
        assert_eq!(after(&a, "/s/mcp.json"), Some("/p/.mcp.json"));
        assert_eq!(after(&a, "--setting-sources"), Some("user,project,local"));
        assert!(!a.contains(&"--restricted".to_owned()));
        let tools = after(&a, "--tools").unwrap();
        for t in ["Bash", "WebFetch", "WebSearch", "ExitPlanMode"] {
            assert!(tools.contains(t), "{t}: {tools}");
        }
        assert_eq!(
            (after(&a, "--model"), after(&a, "--effort")),
            (Some("opus"), Some("low"))
        );
        // Safe mode: nothing of the configuration, Ferris IDEA tools only.
        s.safe_mode = true;
        let a = s.arguments().unwrap();
        assert_eq!(after(&a, "--tools"), Some(""));
        assert!(a.contains(&"--restricted".to_owned()));
        assert!(!a.contains(&"/p/.mcp.json".to_owned()));
        // Only plain model names.
        s.model = Some("opus; rm -rf /".into());
        assert!(s.arguments().is_err());
        s.model = Some("claude-opus-5-5[1m]".into());
        assert!(s.arguments().is_ok());
    }

    /// v2.10 AK-36: without the edit right the edit tools are there only when the window said
    /// nothing outside can allow an edit and no configuration is loaded; `Bash` goes with them;
    /// Edits without asking never starts; the reported modes follow the right.
    #[test]
    fn without_the_edit_right_edits_are_asked_or_off() {
        let mut s = start();
        s.rights = Rights {
            edit: false,
            run: true,
            network: false,
        };
        s.ask_edits = true;
        assert_eq!(s.edits(), Edits::Asked);
        assert_eq!(
            s.tools().0,
            [
                "Read",
                "Glob",
                "Grep",
                "Edit",
                "Write",
                "NotebookEdit",
                "Bash"
            ]
        );
        assert!(s.arguments().unwrap().contains(&"--restricted".to_owned()));
        let off = |s: &Start, why: &str| {
            assert_eq!(s.edits(), Edits::Off, "{why}");
            let (on, not) = s.tools();
            for t in ["Edit", "Write", "NotebookEdit", "Bash"] {
                assert!(!on.contains(&t) && not.contains(&t), "{t}, {why}");
            }
        };
        for config in [ConfigUse::Mine, ConfigUse::MineAndProject] {
            let mut c = s.clone();
            c.config = config;
            off(&c, "a configuration's rules could allow it");
            c.rights.edit = true;
            assert_eq!(c.edits(), Edits::Granted);
        }
        let mut c = s.clone();
        c.ask_edits = false;
        off(&c, "the window did not say so");
        let mut c = s.clone();
        c.safe_mode = true;
        off(&c, "safe mode");
        let mut c = s.clone();
        c.tools = ToolSet::FerrisOnly;
        off(&c, "a chat");
        s.mode = Mode::AcceptEdits;
        assert_eq!(s.arguments().unwrap_err(), NO_UNASKED_EDITS);
        s.rights.edit = true;
        assert!(s.arguments().is_ok());

        for (mode, granted, may) in [
            ("default", false, true),
            ("plan", false, true),
            ("acceptEdits", false, false),
            ("acceptEdits", true, true),
            ("bypassPermissions", true, false),
            ("dontAsk", true, false),
            ("auto", true, false),
        ] {
            assert_eq!(mode_may_run(mode, granted), may, "{mode} {granted}");
        }
        let expected = Expected {
            tools: vec!["Edit"],
            mode: Mode::Manual,
            not_a_plan_allowed: false,
            edits_granted: false,
        };
        assert_eq!(
            check_init(
                &init(&["Edit"], "acceptEdits", "none", "connected"),
                &expected
            ),
            Err(Reason::UnaskedChange)
        );
    }

    #[test]
    fn prompts_and_control_requests_are_single_lines() {
        let p = prompt_line("hi\nthere", &["src/a.rs:\n```\nfn a() {}\n```".into()]);
        assert!(!p.contains('\n'));
        let v: Value = serde_json::from_str(&p).unwrap();
        assert_eq!(v["type"], "user");
        assert_eq!(v["message"]["content"][0]["text"], "hi\nthere");
        assert_eq!(v["message"]["content"].as_array().unwrap().len(), 2);
        let c: Value =
            serde_json::from_str(&control_line("r1", "set_model", Some(("model", "haiku"))))
                .unwrap();
        assert_eq!(c["request"]["subtype"], "set_model");
        assert_eq!(c["request"]["model"], "haiku");
        assert_eq!(c["request_id"], "r1");
    }

    fn init(tools: &[&str], mode: &str, source: &str, bridge: &str) -> Init {
        Init {
            session_id: "s".into(),
            tools: tools.iter().map(|t| (*t).to_owned()).collect(),
            mcp_servers: vec![McpServer {
                name: BRIDGE.into(),
                status: bridge.into(),
            }],
            model: "claude-haiku-5-5".into(),
            permission_mode: mode.into(),
            api_key_source: source.into(),
            claude_code_version: "2.1.334".into(),
        }
    }

    /// AK-14: the bridge missing, a built-in tool under Ferris IDEA tools only, a mode without
    /// questions and a displacing key stop the turn; `default` for `manual` passes.
    #[test]
    fn every_init_is_checked() {
        let only_ferris = Expected {
            tools: vec![],
            mode: Mode::Manual,
            not_a_plan_allowed: false,
            edits_granted: true,
        };
        let ok = init(
            &["mcp__ferris-idea__read_file"],
            "default",
            "none",
            "connected",
        );
        assert_eq!(check_init(&ok, &only_ferris), Ok(InitCheck::Passed));
        let no_bridge = init(&[], "default", "none", "failed");
        assert_eq!(
            check_init(&no_bridge, &only_ferris).unwrap_err().code(),
            "bridge_failed"
        );
        let builtin = init(&["Read"], "default", "none", "connected");
        assert_eq!(
            check_init(&builtin, &only_ferris).unwrap_err().code(),
            "protocol_mismatch"
        );
        let wild = init(&[], "bypassPermissions", "none", "connected");
        assert_eq!(
            check_init(&wild, &only_ferris).unwrap_err().code(),
            "protocol_mismatch"
        );
        let key = init(&[], "default", "ANTHROPIC_API_KEY", "connected");
        let e = check_init(&key, &only_ferris).unwrap_err();
        assert_eq!(
            e.sentence(),
            "Claude Code did not use your sign-in for this run: it used ANTHROPIC_API_KEY."
        );
        let other = init(&[], "plan", "none", "connected");
        assert_eq!(
            check_init(&other, &only_ferris),
            Ok(InitCheck::OtherMode("plan".into()))
        );
        let with = Expected {
            tools: vec!["Read", "Edit"],
            ..only_ferris
        };
        assert_eq!(
            check_init(
                &init(
                    &["Read", "Edit", "mcp__x__y"],
                    "default",
                    "none",
                    "connected"
                ),
                &with
            ),
            Ok(InitCheck::Passed)
        );
        assert!(check_init(&init(&["Bash"], "default", "none", "connected"), &with).is_err());
    }

    /// AK-11, AK-24: a recorded stream in OBS-0131's form.
    #[test]
    fn a_recorded_stream_is_read() {
        let lines = [
            r#"{"type":"system","subtype":"hook_started","hook_event":"SessionStart","output":"secret hook output"}"#,
            r#"{"type":"system","subtype":"init","cwd":"/p","session_id":"s1","tools":["Read","mcp__ferris-idea__x"],"mcp_servers":[{"name":"ferris-idea","status":"connected","source":"dynamic"}],"model":"claude-haiku-5-5","permissionMode":"default","apiKeySource":"none","claude_code_version":"2.1.334","plugins":[{"name":"p","path":"/x"}],"skills":["s"]}"#,
            r#"{"type":"system","subtype":"status","status":"requesting"}"#,
            r#"{"type":"system","subtype":"thinking_tokens","estimated_tokens":42,"estimated_tokens_delta":3}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":""}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hel"}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"input_json_delta","partial_json":"{\"file"}}}"#,
            r#"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"tool_use","id":"t1","name":"Edit","input":{"file_path":"/p/a.rs"}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"ok","is_error":false}]},"tool_result_meta":[{"permission_decision":{"decision":"accept","source":"config","reason_type":"subcommandResults"}}]}"#,
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","resetsAt":1800000000,"rateLimitType":"seven_day","utilization":0.73,"overageStatus":"rejected","isUsingOverage":false,"surpassedThreshold":0.75,"unifiedWindows":{"seven_day":{"utilization":0.73,"resetsAt":1800000000,"status":"allowed_warning","surpassedThreshold":0.75}}}}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"terminal_reason":"completed","duration_ms":900,"num_turns":2,"total_cost_usd":0.012,"usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":3},"modelUsage":{"claude-haiku-5-5":{"inputTokens":4,"outputTokens":1,"costUSD":0.001},"claude-sonnet-5-5":{"inputTokens":6,"outputTokens":4,"costUSD":0.011}},"credential_expires_at":1799999999}"#,
            r#"{"type":"something_new","x":1}"#,
        ];
        let events: Vec<Event> = lines.iter().map(|l| parse_line(l).unwrap()).collect();
        assert_eq!(events[0], Event::Hook("SessionStart".into()));
        let Event::Init(i) = &events[1] else { panic!() };
        assert_eq!(
            (i.session_id.as_str(), i.api_key_source.as_str()),
            ("s1", "none")
        );
        assert_eq!(events[3], Event::Thinking(42));
        assert!(matches!(&events[4], Event::Unknown(_)), "no thinking text");
        assert_eq!(events[5], Event::Text("Hel".into()));
        let Event::Assistant { model, blocks } = &events[7] else {
            panic!()
        };
        assert_eq!(model, "claude-sonnet-5-5");
        let Block::ToolUse { name, .. } = &blocks[0] else {
            panic!()
        };
        assert_eq!(tool_kind(name), ToolKind::Edit);
        let Event::ToolResult { allowed_by, .. } = &events[8] else {
            panic!()
        };
        let by = allowed_by.clone().unwrap();
        assert!(by.warns());
        assert_eq!(
            by.words(),
            "allowed by Claude Code without asking (subcommandResults)"
        );
        let Event::RateLimit(l) = &events[9] else {
            panic!()
        };
        assert_eq!(
            l.summary(|_| "Mon 14:00".into()),
            "close to the limit — 73 % of the weekly limit used, resets Mon 14:00"
        );
        assert_eq!(l.windows.len(), 1);
        assert!(l.reason(|_| String::new()).is_none());
        // AK-15: a rejected window is `limit_reached` with its window, reset time and fix.
        let rejected = parse_line(&lines[9].replace("allowed_warning", "rejected")).unwrap();
        let Event::RateLimit(l) = &rejected else {
            panic!()
        };
        let r = l.reason(|_| "Mon 14:00".into()).unwrap();
        assert_eq!(
            (r.code(), r.sentence(), r.fix()),
            (
                "limit_reached",
                "Your plan's weekly limit is reached until Mon 14:00.".into(),
                "Use the API key instead"
            )
        );
        let Event::Result(r) = &events[10] else {
            panic!()
        };
        assert_eq!(r.outcome(), Outcome::Done);
        assert_eq!(r.models(), ["claude-haiku-5-5", "claude-sonnet-5-5"]);
        assert_eq!(r.usage.cache_read_input_tokens, Some(3));
        assert!(
            !format!("{r:?}").contains("1799999999"),
            "credential_expires_at is not kept"
        );
        assert!(!format!("{events:?}").contains("secret hook output"));
        assert!(!format!("{events:?}").contains("plugins"));
        assert_eq!(events[11], Event::Unknown("something_new".into()));
        assert_eq!(
            parse_line("not json"),
            Err(Mismatch("a line that is not JSON"))
        );
        assert_eq!(
            model_line("claude-haiku-5-5", "claude-sonnet-5-5"),
            ("sonnet-5-5 · chosen: haiku-5-5".into(), true)
        );
        assert_eq!(
            model_line("haiku", "claude-haiku-5-5"),
            ("haiku-5-5".into(), false)
        );
    }

    /// AK-24, AK-25: the four outcome rows; the two authentication failures of OBS-0131 R7.
    #[test]
    fn outcomes_and_authentication_failures() {
        let r = |sub: &str, err: bool, why: &str| TurnResult {
            subtype: sub.into(),
            is_error: err,
            terminal_reason: why.into(),
            duration_ms: 0,
            num_turns: 0,
            total_cost_usd: None,
            usage: Tokens::default(),
            model_usage: Default::default(),
        };
        assert_eq!(r("success", false, "completed").outcome(), Outcome::Done);
        assert_eq!(
            r("error_during_execution", true, "aborted_streaming").outcome(),
            Outcome::Stopped
        );
        assert_eq!(r("success", true, "api_error").outcome(), Outcome::ApiError);
        assert_eq!(
            r("error_max_turns", true, "max_turns").outcome(),
            Outcome::Failed("max_turns".into())
        );
        let bare = r#"{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"Not logged in"}]},"error":"authentication_failed","is_api_error_message":true,"api_error":"no_credential"}"#;
        assert_eq!(
            parse_line(bare).unwrap(),
            Event::AuthFailed {
                api_error: Some("no_credential".into()),
                status: None
            }
        );
        let key = r#"{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"Invalid API key"}]},"error":"authentication_failed","is_api_error_message":true,"api_error_status":401}"#;
        assert_eq!(
            parse_line(key).unwrap(),
            Event::AuthFailed {
                api_error: None,
                status: Some(401)
            }
        );
        assert_eq!(auth_failure(true, None).code(), "sign_in_not_used");
        assert_eq!(auth_failure(false, None).code(), "signed_out");
        let stopped = r#"{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#;
        assert_eq!(parse_line(stopped).unwrap(), Event::Interrupted);
        let answer = r#"{"type":"control_response","response":{"subtype":"success","request_id":"r9","response":{"still_queued":[]}}}"#;
        assert!(matches!(
            parse_line(answer).unwrap(),
            Event::ControlResponse { ok: true, .. }
        ));
    }

    /// AK-12 (shapes): approve's arguments and answers; another shape is refused.
    #[test]
    fn approvals_have_their_shapes() {
        let args = json!({"tool_name": "Edit", "input": {"file_path": "/p/a.rs", "old_string": "a"}, "tool_use_id": "toolu_1"});
        let a = approval(&args).unwrap();
        assert_eq!(a.tool_name, "Edit");
        assert!(!a.is_bridge_tool());
        let v: Value = serde_json::from_str(&allow(&a.input)).unwrap();
        assert_eq!(
            v,
            json!({"behavior": "allow", "updatedInput": args["input"]})
        );
        let d: Value = serde_json::from_str(&deny(Some(" not now "))).unwrap();
        assert_eq!(d, json!({"behavior": "deny", "message": "not now"}));
        let d: Value = serde_json::from_str(&deny(None)).unwrap();
        assert_eq!(d["message"], "Not allowed in Ferris IDEA");
        for bad in [
            json!({"tool_name": "Edit", "input": "x", "tool_use_id": "t"}),
            json!({"tool": "Edit", "input": {}, "tool_use_id": "t"}),
            json!([]),
        ] {
            assert!(approval(&bad).is_none(), "{bad}");
        }
        let bridge = approval(
            &json!({"tool_name": "mcp__ferris-idea__read_file", "input": {}, "tool_use_id": "t"}),
        )
        .unwrap();
        assert!(bridge.is_bridge_tool());
    }
}
