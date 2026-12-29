//! The sessions of the AI Chat window (`SPEC-0363` behaviours 6–12): one registry per workspace
//! and process, shared by the window and its in-process MCP server, of every conversation — chats
//! with the configured endpoint, hosted ACP agents of [`crate::agent_host`], Claude Code sessions of
//! [`crate::terminal_agents`] and earlier Claude Code sessions that can be continued. Each has one
//! status of a fixed vocabulary with the time it began, a sentence with the session's name as its
//! subject, No sign of life after a silence, and an Error that stays until it is resolved or the
//! person dismisses it.
//!
//! Toolkit-free: the window polls the registry (the terminal agents' events are read here, so they
//! are read whether or not a view of them is open) and draws what it answers; masking secrets is
//! the caller's (`Say::mask`), since the masking rules live in `ferris-idea-ai`.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;

use crate::agent_host::claude_adapter::{PLAN_AGENT, PLAN_NAME};
use crate::agent_host::{self as host, AgentHost, AgentSnapshot, AgentState};
use crate::terminal_agents::{self as terms, Resumable, SessionSnapshot};

pub mod command_warnings;
pub mod errors;
pub mod modes;
pub mod tool_rows;

// The prompt queue of a session (SPEC-0363).
pub mod queue;

/// Seconds without an event before a working session shows No sign of life (behaviour 11).
pub const SILENCE_DEFAULT: u64 = 30;
/// The range of that setting.
pub const SILENCE_RANGE: (u64, u64) = (15, 600);
/// Most earlier Claude Code sessions listed (behaviour 13).
pub const EARLIER_MAX: usize = 20;
/// The longest title (behaviour 6).
const TITLE_CHARS: usize = 60;
/// How often the earlier sessions are read again from their file, in seconds.
const EARLIER_EVERY: u64 = 5;

/// The status of a session (behaviour 7): the same word in the window, in announcements and over
/// MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Status {
    /// Working on a turn, starting, signing in, or a chat answering.
    Working,
    /// Working, but nothing came from the agent for a while.
    NoSignOfLife,
    /// A permission request waits.
    NeedsApproval,
    /// The agent asks the person something.
    NeedsInput,
    /// The agent can open no session before the person signs in.
    SignInNeeded,
    /// The agent ended unexpectedly, or its turn ended with an error, a refusal or a limit.
    Error,
    /// Waiting for the next message.
    Ready,
    /// The program ended normally.
    Done,
    /// Ended or interrupted by the person.
    Stopped,
}

/// The groups of the switcher (behaviour 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Group {
    /// Sessions that need the person, oldest wait first.
    NeedsYou,
    /// Working sessions.
    Running,
    /// Chats and idle or ended sessions, newest first.
    ChatsAndIdle,
    /// Claude Code sessions of earlier runs.
    Earlier,
}

impl Group {
    /// The group's heading.
    pub fn title(self) -> &'static str {
        match self {
            Group::NeedsYou => "Needs you",
            Group::Running => "Running",
            Group::ChatsAndIdle => "Chats and idle",
            Group::Earlier => "Earlier Claude Code sessions",
        }
    }
}

impl Status {
    /// Every status, in the order of behaviour 7.
    pub const ALL: [Status; 9] = [
        Status::Working,
        Status::NoSignOfLife,
        Status::NeedsApproval,
        Status::NeedsInput,
        Status::SignInNeeded,
        Status::Error,
        Status::Ready,
        Status::Done,
        Status::Stopped,
    ];

    /// The status word.
    pub fn word(self) -> &'static str {
        match self {
            Status::Working => "Working",
            Status::NoSignOfLife => "No sign of life",
            Status::NeedsApproval => "Needs approval",
            Status::NeedsInput => "Needs input",
            Status::SignInNeeded => "Sign-in needed",
            Status::Error => "Error",
            Status::Ready => "Ready",
            Status::Done => "Done",
            Status::Stopped => "Stopped",
        }
    }

    /// The name of its own icon (behaviour 7): every status has its own shape.
    pub fn icon(self) -> &'static str {
        match self {
            Status::Working => "ferris-idea/ai-working",
            Status::NoSignOfLife => "ferris-idea/ai-no-sign-of-life",
            Status::NeedsApproval => "ferris-idea/ai-needs-approval",
            Status::NeedsInput => "ferris-idea/ai-needs-input",
            Status::SignInNeeded => "ferris-idea/ai-sign-in",
            Status::Error => "ferris-idea/ai-error",
            Status::Ready => "ferris-idea/ai-ready",
            Status::Done => "ferris-idea/ai-done",
            Status::Stopped => "ferris-idea/ai-stopped",
        }
    }

    /// Whether the status needs the person (behaviour 7).
    pub fn needs_you(self) -> bool {
        matches!(
            self,
            Status::NeedsApproval | Status::NeedsInput | Status::SignInNeeded | Status::Error
        )
    }

    /// Whether the session works.
    pub fn running(self) -> bool {
        matches!(self, Status::Working | Status::NoSignOfLife)
    }
}

/// What a session is (behaviour 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A chat with the configured endpoint.
    Chat,
    /// A hosted ACP agent.
    Agent,
    /// Claude Code in a terminal tab.
    ClaudeCode,
    /// A Claude Code session of an earlier run that can be continued.
    ClaudeCodeEarlier,
    /// A session on the person's own Claude plan (`SPEC-0368`), hosted like an agent.
    ClaudePlan,
}

impl Kind {
    /// The name over MCP.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Chat => "chat",
            Kind::Agent => "agent",
            Kind::ClaudeCode => "claude_code",
            Kind::ClaudeCodeEarlier => "claude_code_earlier",
            Kind::ClaudePlan => "claude_plan",
        }
    }
}

/// Why a session is in Error (behaviour 8), the agent's words not yet masked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The program ended on its own with this exit code (`None`: by a signal).
    Exited(Option<i32>),
    /// The turn ended with an error.
    Turn(String),
    /// The turn stopped at a limit, in words ("the token limit").
    Limit(String),
    /// The agent refused to go on.
    Refusal,
    /// The protocol failed.
    Protocol(String),
}

/// An error as `ai_sessions` answers it (behaviour 73).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorInfo {
    /// The kind of [`errors::Explained`].
    pub kind: &'static str,
    /// The error's sentence.
    pub sentence: String,
    /// The id of its one fix ([`errors::Fix::id`]).
    pub fix: &'static str,
}

/// How agent words are put into a sentence: the time and the masking of the caller.
pub struct Say<'a> {
    /// Unix seconds now.
    pub now: u64,
    /// Seconds east of UTC, for the time of day.
    pub offset: i64,
    /// Masks secrets in agent words (control codes are taken out before).
    pub mask: &'a dyn Fn(&str) -> String,
}

impl Say<'_> {
    /// Agent words as they may stand in a sentence: one line, control codes out, masked.
    pub fn words(&self, text: &str) -> String {
        (self.mask)(&one_line(&clean(text), 120))
    }
}

/// One session as the window and MCP see it.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    /// `chat-<n>`, the hosted agent's id, `claude-code-<n>` or `earlier-<Claude Code's id>`.
    pub id: String,
    /// What it is.
    pub kind: Kind,
    /// The agent's name, "Chat · <model>" or "Claude Code" (raw words).
    pub name: String,
    /// The subject of its sentences: the name, or a chat's model.
    pub subject: String,
    /// The first line of the first prompt (raw words).
    pub title: Option<String>,
    /// The status.
    pub status: Status,
    /// When the status began (Unix seconds).
    pub since: u64,
    /// What it does now ("thinking", "using a tool: …"), while working.
    pub step: Option<String>,
    /// When the step began.
    pub step_since: Option<u64>,
    /// It needs the person (an Error the person dismissed does not).
    pub needs_you: bool,
    /// A turn ended that the person has not seen.
    pub unseen: bool,
    /// Why it is in Error.
    pub problem: Option<Problem>,
    /// What a waiting approval asks for: " to run a command", " to change a file", or "".
    pub approval: String,
    /// Turns so far.
    pub turns: u64,
    /// The mode in force, as the agent reports it.
    pub mode: Option<String>,
    /// The model in force, as the agent reports it.
    pub model: Option<String>,
    /// Where the model is chosen: `agent_list`, `agent_settings` or `endpoint`.
    pub model_source: &'static str,
    /// Prompts in its queue (behaviour 73).
    pub queue_length: usize,
    /// Its queue is paused (behaviour 52).
    pub queue_paused: bool,
}

impl Session {
    /// Leaves out what the agent says and asks, for a caller that may only know that it runs
    /// (`SPEC-0349` v4 behaviour 6d): nothing of it waits for that caller either.
    pub fn withhold(&mut self) {
        self.title = None;
        self.step = None;
        self.step_since = None;
        self.problem = None;
        self.approval = String::new();
        self.needs_you = false;
        self.unseen = false;
    }

    /// The group of the switcher.
    pub fn group(&self) -> Group {
        if self.kind == Kind::ClaudeCodeEarlier {
            Group::Earlier
        } else if self.needs_you {
            Group::NeedsYou
        } else if self.status.running() {
            Group::Running
        } else {
            Group::ChatsAndIdle
        }
    }

    /// The status sentence (behaviour 9): the session's name as subject and a verb.
    pub fn sentence(&self, say: &Say) -> String {
        let n = say.words(&self.subject);
        let terminal = self.kind == Kind::ClaudeCode;
        match self.status {
            Status::Working => match &self.step {
                Some(step) => format!("{n} is {}", say.words(step)),
                None => format!("{n} is working"),
            },
            Status::NoSignOfLife => format!(
                "{n} has sent nothing {}",
                match age(self.since, say.now, say.offset) {
                    a if a.contains(':') => format!("since {a}"),
                    a => format!("for {a}"),
                }
            ),
            Status::NeedsApproval if terminal => {
                format!("{n} is waiting for your answer in its terminal")
            }
            Status::NeedsApproval => format!("{n} is waiting for your approval{}", self.approval),
            Status::NeedsInput if terminal => format!("{n} is waiting for you in its terminal"),
            Status::NeedsInput => format!("{n} asks you a question"),
            Status::SignInNeeded => format!("{n} needs you to sign in"),
            Status::Error => match &self.problem {
                Some(Problem::Exited(Some(code))) => {
                    format!("{n} stopped unexpectedly (exit code {code})")
                }
                Some(Problem::Exited(None)) => format!("{n} was ended by a signal"),
                Some(p @ (Problem::Turn(_) | Problem::Protocol(_))) => {
                    let e = errors::explain(&n, p, None, false);
                    say.words(e.sentence.trim_end_matches('.'))
                }
                Some(Problem::Limit(l)) => format!("{n} stopped at {}", say.words(l)),
                Some(Problem::Refusal) => format!("{n} refused to go on"),
                None => format!("{n} has an error"),
            },
            Status::Ready if self.kind == Kind::Chat => {
                format!("{n} is ready for your next question")
            }
            Status::Ready if self.turns == 0 => format!("{n} is ready for your first message"),
            Status::Ready => format!("{n} is ready for your next message"),
            Status::Done if self.kind == Kind::ClaudeCodeEarlier => {
                format!("{n} finished this session in an earlier run")
            }
            Status::Done if self.turns > 0 => format!("{n} finished turn {}", self.turns),
            Status::Done => format!("{n} ended"),
            Status::Stopped => format!("You stopped {n}"),
        }
    }

    /// The error with its sentence and its fix (behaviours 33, 73).
    pub fn error(&self, say: &Say) -> Option<ErrorInfo> {
        if self.status != Status::Error {
            return None;
        }
        let e = errors::explain(
            &say.words(&self.subject),
            self.problem.as_ref()?,
            None,
            false,
        );
        Some(ErrorInfo {
            kind: e.kind,
            sentence: e.sentence,
            fix: e.fix.id(),
        })
    }
}

/// An age (behaviour 10): "12 s", "3 min" up to an hour, then the time of day ("10:15").
pub fn age(since: u64, now: u64, offset: i64) -> String {
    let secs = now.saturating_sub(since);
    if secs < 60 {
        format!("{secs} s")
    } else if secs < 3600 {
        format!("{} min", secs / 60)
    } else {
        let local = (since as i64 + offset).rem_euclid(86_400);
        format!("{:02}:{:02}", local / 3600, (local % 3600) / 60)
    }
}

/// The status of a hosted agent's snapshot (behaviour 8), with why it is in Error.
pub fn host_status(s: &AgentSnapshot) -> (Status, Option<Problem>) {
    let after = |prefix: &str| s.detail.strip_prefix(prefix).map(str::to_owned);
    match s.state {
        // Stopped by the person: until the agent confirms (behaviour 56).
        AgentState::Working if s.detail.starts_with("stopping") => (Status::Stopped, None),
        AgentState::Working => (Status::Working, None),
        AgentState::WaitingForApproval => (Status::NeedsApproval, None),
        AgentState::WaitingForInput if s.needs_sign_in || s.sign_in_retry => {
            (Status::SignInNeeded, None)
        }
        AgentState::WaitingForInput => {
            if let Some(e) = after("the agent answered the prompt with an error: ") {
                (Status::Error, Some(Problem::Turn(e)))
            } else if let Some(l) = after("the turn stopped at ") {
                (Status::Error, Some(Problem::Limit(l)))
            } else if s.detail == "the agent refused to go on" {
                (Status::Error, Some(Problem::Refusal))
            } else if s.session_ready && s.turns == 0 {
                (Status::Ready, None)
            } else {
                (Status::NeedsInput, None)
            }
        }
        // The turn the person stopped stays Stopped until the next prompt (behaviour 56).
        AgentState::Idle if s.detail.starts_with("you stopped") => (Status::Stopped, None),
        AgentState::Idle => (Status::Ready, None),
        AgentState::Done if s.detail.starts_with("stopped") => (Status::Stopped, None),
        AgentState::Done => (Status::Done, None),
        AgentState::Failed if s.exited && s.detail.starts_with("the agent ended:") => {
            (Status::Error, Some(Problem::Exited(s.exit_code)))
        }
        AgentState::Failed => (Status::Error, Some(Problem::Protocol(s.detail.clone()))),
        AgentState::Unknown => (Status::NoSignOfLife, None),
    }
}

/// The status of a Claude Code session (behaviour 8).
pub fn terminal_status(s: &SessionSnapshot) -> Status {
    match s.state {
        AgentState::Working => Status::Working,
        AgentState::WaitingForApproval => Status::NeedsApproval,
        AgentState::WaitingForInput if s.detail.starts_with("interrupted") => Status::Stopped,
        AgentState::WaitingForInput if s.turns == 0 && !s.detail.contains("starting") => {
            Status::Ready
        }
        AgentState::WaitingForInput => Status::NeedsInput,
        AgentState::Idle => Status::Ready,
        AgentState::Done => Status::Done,
        AgentState::Failed => Status::Error,
        AgentState::Unknown => Status::NoSignOfLife,
    }
}

/// What one look at a session shows, for [`Track::observe`].
#[derive(Debug, Clone, Default)]
pub struct Observed {
    /// The status from the host's state alone.
    pub base: Option<Status>,
    /// When the host says its state began (Unix seconds; the first look takes it).
    pub since: Option<u64>,
    /// Grows with every event of the agent.
    pub counter: u64,
    /// The agent reports a tool call running (the silence may be four times as long).
    pub tool_running: bool,
    /// Seconds since the newest event, when the source knows it better than the counter.
    pub quiet: Option<u64>,
    /// What it does now.
    pub step: Option<String>,
    /// Turns so far.
    pub turns: u64,
}

/// What the registry remembers of a session between looks: the clocks of behaviours 10 and 11,
/// the Error of behaviour 12 and the unseen turn.
#[derive(Debug, Clone, Default)]
pub struct Track {
    counter: Option<u64>,
    last_event: u64,
    status: Option<Status>,
    since: u64,
    step: Option<String>,
    step_since: u64,
    turns: u64,
    /// The person dismissed the Error.
    pub dismissed: bool,
    /// A turn ended that the person has not seen.
    pub unseen: bool,
}

impl Track {
    /// Takes one look at the session at `now` with the silence limit `silence` in seconds; answers
    /// the status and when it began.
    pub fn observe(&mut self, o: &Observed, now: u64, silence: u64) -> (Status, u64) {
        let first = self.status.is_none();
        if self.counter != Some(o.counter) {
            self.counter = Some(o.counter);
            self.last_event = now;
        }
        if let Some(q) = o.quiet {
            self.last_event = now.saturating_sub(q);
        }
        let mut status = o.base.unwrap_or(Status::Ready);
        if status == Status::Working {
            let limit = if o.tool_running { silence * 4 } else { silence };
            if now.saturating_sub(self.last_event) >= limit {
                status = Status::NoSignOfLife;
            }
        }
        // An Error stays until a new turn runs (a retry, a prompt the agent accepts) — seeing it
        // does not clear it (behaviour 12).
        if self.status == Some(Status::Error) && !status.running() {
            status = Status::Error;
        }
        if status != Status::Error {
            self.dismissed = false;
        }
        if self.status != Some(status) {
            self.since = match status {
                Status::NoSignOfLife => self.last_event,
                _ if first => o.since.unwrap_or(now),
                _ => now,
            };
            self.status = Some(status);
        }
        if self.step != o.step {
            self.step.clone_from(&o.step);
            self.step_since = now;
        }
        if o.turns > self.turns && !first {
            self.unseen = true;
        }
        self.turns = o.turns;
        (status, self.since)
    }

    /// When the current step began.
    pub fn step_since(&self) -> Option<u64> {
        self.step.as_ref().map(|_| self.step_since)
    }
}

/// A chat session (behaviour 6): its conversation stays with the window.
#[derive(Debug, Clone)]
struct Chat {
    id: String,
    model: String,
    title: Option<String>,
    busy: bool,
}

/// What the window shows, for `ai_sessions` (behaviour 73).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ViewState {
    /// The session shown.
    pub shown: Option<String>,
    /// The open popup: `switcher`, `new` or `find_agents`.
    pub popup: Option<String>,
    /// The needs-you count of the header.
    pub needs_you: usize,
}

/// A change of the view asked for over MCP (`ai_session_focus`, behaviour 74).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusRequest {
    /// Show this session.
    Show(String),
    /// Show the next session that needs the person.
    NextNeedsYou,
    /// Show the previous one.
    PreviousNeedsYou,
    /// Open the switcher.
    OpenSwitcher,
    /// Close the open popup.
    ClosePopup,
}

#[derive(Debug, Default)]
struct Inner {
    tracks: HashMap<String, Track>,
    chats: Vec<Chat>,
    next_chat: u64,
    names: HashMap<String, String>,
    silence: u64,
    view: ViewState,
    requests: VecDeque<FocusRequest>,
    earlier: Option<(u64, Vec<Resumable>)>,
    queues: HashMap<String, queue::Queue>,
    chat_due: Vec<(String, queue::Item)>,
}

/// The sessions of one workspace (behaviour 6).
pub struct Registry {
    host: Arc<AgentHost>,
    terminals: Arc<terms::Registry>,
    root: PathBuf,
    inner: Mutex<Inner>,
    composer: Mutex<Option<queue::Compose>>,
    pumping: Mutex<()>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("root", &self.root)
            .finish()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Unix seconds now.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The first line of `text`, at most `max` characters.
fn one_line(text: &str, max: usize) -> String {
    let line = text.trim().lines().next().unwrap_or("").trim();
    if line.chars().count() > max {
        line.chars().take(max).collect::<String>() + "…"
    } else {
        line.to_owned()
    }
}

/// The newest step of a hosted agent and whether a tool call runs: the newest output entry.
fn host_step(host: &AgentHost, s: &AgentSnapshot) -> (Option<String>, bool) {
    if !s.session_ready {
        let what = if s.detail.starts_with("signing in") {
            "signing in"
        } else {
            "starting"
        };
        return (Some(what.into()), false);
    }
    let newest = host
        .read(&s.id, s.output_seq.saturating_sub(1), 1)
        .ok()
        .and_then(|(_, e, _)| e.into_iter().next());
    match newest {
        // The step is the running tool row's label (behaviours 9, 41).
        Some(e) if e.kind == "tool_call" => {
            let call = e.tool.unwrap_or_else(|| {
                let (title, status) = e.text.rsplit_once(" [").unwrap_or((&e.text, ""));
                host::ToolCall {
                    target: title.to_owned(),
                    status: status.trim_end_matches(']').to_owned(),
                    ..host::ToolCall::default()
                }
            });
            let running = tool_rows::running(&call);
            (running.then(|| tool_rows::step(&call)), running)
        }
        Some(e) if e.kind == "thought" => (Some("thinking".into()), false),
        Some(e) if e.kind == "message" => (Some("writing".into()), false),
        _ => (None, false),
    }
}

impl Registry {
    /// The registry of the workspace at `root`, on the shared agent host and terminal agents.
    pub fn new(root: &Path) -> Self {
        Self {
            host: host::shared(root),
            terminals: terms::shared(root),
            root: root.to_path_buf(),
            inner: Mutex::new(Inner {
                silence: SILENCE_DEFAULT,
                ..Inner::default()
            }),
            composer: Mutex::new(None),
            pumping: Mutex::new(()),
        }
    }

    /// The agent host.
    pub fn host(&self) -> &Arc<AgentHost> {
        &self.host
    }

    /// The Claude Code sessions.
    pub fn terminals(&self) -> &Arc<terms::Registry> {
        &self.terminals
    }

    /// Reads the new events of the Claude Code sessions (`SPEC-0357` behaviour 16); the window
    /// calls it four times a second whether or not a session is shown. `pending_diffs`: proposals
    /// of Claude Code waiting in the diff viewer.
    pub fn poll(&self, pending_diffs: usize) {
        self.terminals.poll(pending_diffs);
        self.pump();
    }

    /// The names of the configured agents by their id in `agent-host.toml`.
    pub fn set_names(&self, names: HashMap<String, String>) {
        lock(&self.inner).names = names;
    }

    /// The seconds of No sign of life, within [`SILENCE_RANGE`].
    pub fn set_silence(&self, seconds: u64) {
        lock(&self.inner).silence = seconds.clamp(SILENCE_RANGE.0, SILENCE_RANGE.1);
    }

    /// A new chat session with `model`; answers its id.
    pub fn new_chat(&self, model: &str) -> String {
        let mut inner = lock(&self.inner);
        inner.next_chat += 1;
        let id = format!("chat-{}", inner.next_chat);
        inner.chats.push(Chat {
            id: id.clone(),
            model: model.to_owned(),
            title: None,
            busy: false,
        });
        id
    }

    /// What chat `id` is now: its model, the first line of its first question, answering or not.
    pub fn update_chat(&self, id: &str, model: &str, title: Option<&str>, busy: bool) {
        if let Some(c) = lock(&self.inner).chats.iter_mut().find(|c| c.id == id) {
            c.model = model.to_owned();
            c.title = title
                .map(|t| one_line(t, TITLE_CHARS))
                .filter(|t| !t.is_empty());
            c.busy = busy;
        }
    }

    /// Removes chat session `id`.
    pub fn close_chat(&self, id: &str) {
        let mut inner = lock(&self.inner);
        inner.chats.retain(|c| c.id != id);
        inner.tracks.remove(id);
        inner.queues.remove(id);
    }

    /// The person saw session `id`: its finished turn is no longer unseen.
    pub fn seen(&self, id: &str) {
        if let Some(t) = lock(&self.inner).tracks.get_mut(id) {
            t.unseen = false;
        }
    }

    /// The person dismisses the Error of session `id` (behaviour 12).
    pub fn dismiss(&self, id: &str) -> Result<(), String> {
        let sessions = self.sessions();
        match sessions.iter().find(|s| s.id == id) {
            Some(s) if s.status == Status::Error => {
                if let Some(t) = lock(&self.inner).tracks.get_mut(id) {
                    t.dismissed = true;
                }
                Ok(())
            }
            Some(_) => Err(format!("{id} is not in Error")),
            None => Err(format!("no session {id}")),
        }
    }

    /// The window publishes what it shows.
    pub fn set_view(&self, view: ViewState) {
        lock(&self.inner).view = view;
    }

    /// What the window shows.
    pub fn view(&self) -> ViewState {
        lock(&self.inner).view.clone()
    }

    /// Asks the window to change its view (behaviour 74); an unknown session is refused.
    pub fn request(&self, r: FocusRequest) -> Result<(), String> {
        if let FocusRequest::Show(id) = &r
            && !self.sessions().iter().any(|s| s.id == *id)
        {
            return Err(format!("no session {id}"));
        }
        lock(&self.inner).requests.push_back(r);
        Ok(())
    }

    /// The view changes asked for since the last call, oldest first.
    pub fn take_requests(&self) -> Vec<FocusRequest> {
        lock(&self.inner).requests.drain(..).collect()
    }

    /// Every session now.
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions_at(unix_now())
    }

    /// Every session at `now`: chats, hosted agents, Claude Code sessions, earlier sessions.
    pub fn sessions_at(&self, now: u64) -> Vec<Session> {
        let hosted = self.host.list();
        let steps: Vec<(Option<String>, bool)> = hosted
            .iter()
            .map(|s| {
                if s.state == AgentState::Working {
                    host_step(&self.host, s)
                } else {
                    (None, false)
                }
            })
            .collect();
        let terminal = self.terminals.list();
        let mut inner = lock(&self.inner);
        let earlier = match &inner.earlier {
            Some((at, list)) if now.saturating_sub(*at) < EARLIER_EVERY => list.clone(),
            _ => {
                let list = self.terminals.resumable();
                inner.earlier = Some((now, list.clone()));
                list
            }
        };
        let silence = inner.silence;
        let mut out = Vec::new();
        let Inner {
            tracks,
            chats,
            names,
            ..
        } = &mut *inner;
        for c in chats.iter() {
            let t = tracks.entry(c.id.clone()).or_default();
            let o = Observed {
                base: Some(if c.busy {
                    Status::Working
                } else {
                    Status::Ready
                }),
                step: c.busy.then(|| "answering".to_owned()),
                // A chat streams its own answer; it has no silence clock.
                quiet: Some(0),
                ..Observed::default()
            };
            let (status, since) = t.observe(&o, now, silence);
            out.push(Session {
                id: c.id.clone(),
                kind: Kind::Chat,
                name: format!("Chat · {}", c.model),
                subject: c.model.clone(),
                title: c.title.clone(),
                status,
                since,
                step: o.step.clone(),
                step_since: t.step_since(),
                needs_you: false,
                unseen: false,
                problem: None,
                approval: String::new(),
                turns: 0,
                mode: None,
                model: Some(c.model.clone()),
                model_source: "endpoint",
                queue_length: 0,
                queue_paused: false,
            });
        }
        for (s, (step, tool_running)) in hosted.iter().zip(steps) {
            let (base, problem) = host_status(s);
            let t = tracks.entry(s.id.clone()).or_default();
            let o = Observed {
                base: Some(base),
                since: Some(s.state_since),
                counter: s.progress + s.output_seq,
                tool_running,
                quiet: None,
                step: step.clone(),
                turns: s.turns,
            };
            let (status, since) = t.observe(&o, now, silence);
            // The window's own plan agent is in no `agent-host.toml` (`SPEC-0368` behaviour 31).
            let known = if s.agent == PLAN_AGENT {
                Some(PLAN_NAME.to_owned())
            } else {
                names.get(&s.agent).cloned()
            };
            let numbered = known.is_some();
            let mut name = known.unwrap_or_else(|| s.id.clone());
            // The second session of the same agent is "Name-2" (behaviour 9).
            let n = hosted
                .iter()
                .take_while(|o| o.id != s.id)
                .filter(|o| o.agent == s.agent)
                .count()
                + 1;
            if n > 1 && numbered {
                name = format!("{name}-{n}");
            }
            let approval = match s.pending_approvals.first().map(|p| p.kind.as_str()) {
                Some("execute") => " to run a command",
                Some("edit" | "delete" | "move") => " to change a file",
                _ => "",
            };
            out.push(Session {
                id: s.id.clone(),
                // The host's id of plan sessions (`SPEC-0368` behaviour 36).
                kind: if s.agent == PLAN_AGENT {
                    Kind::ClaudePlan
                } else {
                    Kind::Agent
                },
                subject: name.clone(),
                name,
                title: s.title.clone(),
                status,
                since,
                step: status.running().then_some(step).flatten(),
                step_since: t.step_since(),
                needs_you: status.needs_you() && !t.dismissed,
                unseen: t.unseen,
                problem: if status == Status::Error {
                    problem.or_else(|| Some(Problem::Protocol(s.detail.clone())))
                } else {
                    None
                },
                approval: approval.into(),
                turns: s.turns,
                mode: s.current_mode.clone(),
                model: s.current_model.clone(),
                model_source: if s.models.is_empty() {
                    "agent_settings"
                } else {
                    "agent_list"
                },
                queue_length: 0,
                queue_paused: false,
            });
        }
        for s in &terminal {
            let t = tracks.entry(s.id.clone()).or_default();
            let o = Observed {
                base: Some(terminal_status(s)),
                counter: s.output_seq,
                // Claude Code's hooks report no streaming: the longer limit always applies.
                tool_running: true,
                quiet: Some(s.quiet),
                turns: s.turns,
                ..Observed::default()
            };
            let (status, since) = t.observe(&o, now, silence);
            out.push(Session {
                id: s.id.clone(),
                kind: Kind::ClaudeCode,
                name: terms::PROGRAM.into(),
                subject: terms::PROGRAM.into(),
                title: (s.title != terms::PROGRAM).then(|| s.title.clone()),
                status,
                since,
                step: None,
                step_since: None,
                needs_you: status.needs_you() && !t.dismissed,
                unseen: t.unseen,
                problem: (status == Status::Error).then(|| Problem::Protocol(s.detail.clone())),
                approval: String::new(),
                turns: s.turns,
                mode: s.reported_mode.clone(),
                model: s.model.clone(),
                model_source: "agent_settings",
                queue_length: 0,
                queue_paused: false,
            });
        }
        for r in earlier.iter().take(EARLIER_MAX) {
            out.push(Session {
                id: format!("earlier-{}", r.session),
                kind: Kind::ClaudeCodeEarlier,
                name: terms::PROGRAM.into(),
                subject: terms::PROGRAM.into(),
                title: Some(r.title.clone()),
                status: Status::Done,
                since: 0,
                step: None,
                step_since: None,
                needs_you: false,
                unseen: false,
                problem: None,
                approval: String::new(),
                turns: 0,
                mode: Some(r.mode.clone()),
                model: r.model.clone(),
                model_source: "agent_settings",
                queue_length: 0,
                queue_paused: false,
            });
        }
        let live: Vec<String> = out.iter().map(|s| s.id.clone()).collect();
        tracks.retain(|id, _| live.contains(id));
        // A queue lives as long as its session (behaviour 53).
        inner.queues.retain(|id, _| live.contains(id));
        for s in &mut out {
            if let Some(q) = inner.queues.get(&s.id) {
                s.queue_length = q.len();
                s.queue_paused = q.paused().is_some();
            }
        }
        out
    }
}

/// The sessions in the switcher's groups and order (behaviour 13): Needs you oldest wait first,
/// Running in start order, Chats and idle newest first, Earlier as saved.
pub fn grouped(sessions: &[Session]) -> Vec<(Group, Vec<&Session>)> {
    let mut out: Vec<(Group, Vec<&Session>)> = Vec::new();
    for g in [
        Group::NeedsYou,
        Group::Running,
        Group::ChatsAndIdle,
        Group::Earlier,
    ] {
        let mut rows: Vec<&Session> = sessions.iter().filter(|s| s.group() == g).collect();
        match g {
            Group::NeedsYou => rows.sort_by_key(|s| s.since),
            Group::ChatsAndIdle => rows.sort_by_key(|s| std::cmp::Reverse(s.since)),
            _ => {}
        }
        if !rows.is_empty() {
            out.push((g, rows));
        }
    }
    out
}

/// The session that needs the person after (`forward`) or before `current`, oldest wait first,
/// wrapping (behaviour 18).
pub fn next_needs_you(
    sessions: &[Session],
    current: Option<&str>,
    forward: bool,
) -> Option<String> {
    let mut needing: Vec<&Session> = sessions.iter().filter(|s| s.needs_you).collect();
    needing.sort_by_key(|s| s.since);
    if needing.is_empty() {
        return None;
    }
    let at = current.and_then(|c| needing.iter().position(|s| s.id == c));
    let n = needing.len();
    let i = match (at, forward) {
        (None, true) => 0,
        (None, false) => n - 1,
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
    };
    Some(needing[i].id.clone())
}

type All = Mutex<Vec<(PathBuf, Arc<Registry>)>>;
static ALL: std::sync::LazyLock<All> = std::sync::LazyLock::new(All::default);

/// One registry per workspace and process, shared by the window and its MCP server. It stays for
/// the process: its queues live as long as their sessions, also between MCP calls without a
/// window (behaviour 53).
pub fn shared(root: &Path) -> Arc<Registry> {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut all = lock(&ALL);
    if let Some((_, r)) = all.iter().find(|(r, _)| *r == root) {
        return r.clone();
    }
    let r = Arc::new(Registry::new(&root));
    all.push((root, r.clone()));
    queue::start_pump(&r);
    r
}

/// The projects with sessions in this process, by their canonical roots. Nothing is started
/// (`SPEC-0392` behaviour 3): where agents run whose sessions nobody looked at yet, the registry
/// is one for this look only, so that it holds no agent host longer than the caller does.
pub fn known() -> Vec<(PathBuf, Arc<Registry>)> {
    let mut all = lock(&ALL).clone();
    for root in host::known_roots() {
        if !all.iter().any(|(r, _)| *r == root) {
            let registry = Arc::new(Registry::new(&root));
            all.push((root, registry));
        }
    }
    all
}

/// `text` without terminal control codes (`SPEC-0357` v4.1 behaviour 29): escape sequences (CSI
/// such as colours, OSC such as titles and links, and the other ESC sequences) and control
/// characters other than line feed and tab are taken out; a carriage return becomes a line break,
/// and the bidirectional overrides that could reorder what is read are dropped.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let csi = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
        while let Some(&c) = chars.peek() {
            match c {
                ' '..='?' => {
                    chars.next();
                }
                '@'..='~' => {
                    chars.next();
                    break;
                }
                _ => break,
            }
        }
    };
    while let Some(ch) = chars.next() {
        match ch {
            '\u{1b}' => match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    csi(&mut chars);
                }
                // OSC, DCS, SOS, PM, APC: a string up to BEL or the string terminator.
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' || c == '\u{9c}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            if chars.peek() == Some(&'\\') {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                // Other sequences: intermediate bytes, then one final byte.
                Some(' '..='~') => {
                    while let Some(&c) = chars.peek() {
                        chars.next();
                        if !(' '..='/').contains(&c) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\u{9b}' => csi(&mut chars),
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            '\n' | '\t' => out.push(ch),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(state: AgentState, detail: &str) -> AgentSnapshot {
        AgentSnapshot {
            id: "codex-1".into(),
            agent: "codex".into(),
            state,
            detail: detail.into(),
            state_since: 100,
            started_at: 90,
            pid: 1,
            session_ready: true,
            protocol_version: Some(1),
            turns: 1,
            progress: 0,
            last_stop_reason: None,
            pending_approvals: Vec::new(),
            exit_code: None,
            exited: false,
            output_seq: 0,
            notices: Vec::new(),
            title: None,
            modes: Vec::new(),
            current_mode: None,
            models: Vec::new(),
            current_model: None,
            model_header: None,
            reported: Default::default(),
            start_entries: Vec::new(),
            auth_methods: Vec::new(),
            needs_sign_in: false,
            sign_in_retry: false,
            ide_tools: false,
            shared_config: None,
            signing: None,
            sign_in_failure: None,
            pending_reason: None,
            open_request: None,
            cwd: PathBuf::new(),
            worktree: None,
            sandbox: None,
        }
    }

    fn session(status: Status) -> Session {
        Session {
            id: "codex-1".into(),
            kind: Kind::Agent,
            name: "Codex".into(),
            subject: "Codex".into(),
            title: None,
            status,
            since: 1000,
            step: None,
            step_since: None,
            needs_you: status.needs_you(),
            unseen: false,
            problem: None,
            approval: String::new(),
            turns: 3,
            mode: None,
            model: None,
            model_source: "agent_list",
            queue_length: 0,
            queue_paused: false,
        }
    }

    /// `SPEC-0363` AK-3: every host state maps to the status of behaviour 8; each status has its
    /// own icon; a fresh session before its first prompt is Ready and needs nobody; an error turn
    /// is Error.
    #[test]
    fn host_states_map_to_the_vocabulary() {
        let st = |state, detail: &str| host_status(&snapshot(state, detail)).0;
        assert_eq!(
            st(AgentState::Working, "a prompt is running"),
            Status::Working
        );
        assert_eq!(
            st(
                AgentState::WaitingForApproval,
                "1 permission request(s) wait"
            ),
            Status::NeedsApproval
        );
        let mut sign_in = snapshot(AgentState::WaitingForInput, "sign in through the agent");
        sign_in.needs_sign_in = true;
        assert_eq!(host_status(&sign_in).0, Status::SignInNeeded);
        let (s, p) = host_status(&snapshot(
            AgentState::WaitingForInput,
            "the agent answered the prompt with an error: model not found",
        ));
        assert_eq!(
            (s, p),
            (Status::Error, Some(Problem::Turn("model not found".into())))
        );
        assert_eq!(
            st(
                AgentState::WaitingForInput,
                "the turn stopped at the token limit"
            ),
            Status::Error
        );
        assert_eq!(
            st(AgentState::WaitingForInput, "the agent refused to go on"),
            Status::Error
        );
        let mut fresh = snapshot(
            AgentState::WaitingForInput,
            "the session is open and waits for the first prompt",
        );
        fresh.turns = 0;
        assert_eq!(host_status(&fresh).0, Status::Ready);
        assert!(!Status::Ready.needs_you());
        assert_eq!(
            st(AgentState::WaitingForInput, "the agent asks"),
            Status::NeedsInput
        );
        assert_eq!(st(AgentState::Idle, "the last turn ended"), Status::Ready);
        assert_eq!(
            st(AgentState::Done, "stopped (exit code 0)"),
            Status::Stopped
        );
        assert_eq!(
            st(AgentState::Done, "the agent ended (exit code 0)"),
            Status::Done
        );
        let mut failed = snapshot(AgentState::Failed, "the agent ended: exit code 1");
        failed.exited = true;
        failed.exit_code = Some(1);
        assert_eq!(
            host_status(&failed),
            (Status::Error, Some(Problem::Exited(Some(1))))
        );
        assert_eq!(st(AgentState::Failed, "protocol broke"), Status::Error);
        assert_eq!(st(AgentState::Unknown, "confused"), Status::NoSignOfLife);
        let icons: std::collections::HashSet<&str> = Status::ALL.iter().map(|s| s.icon()).collect();
        assert_eq!(icons.len(), 9, "each status has its own icon");
        let words: std::collections::HashSet<&str> = Status::ALL.iter().map(|s| s.word()).collect();
        assert_eq!(words.len(), 9);
    }

    /// `SPEC-0363` AK-4: every status is a sentence with the name as subject and a verb; agent
    /// words are masked and their control codes taken out.
    #[test]
    fn every_status_is_a_sentence() {
        let mask = |t: &str| t.replace("sk-secret", "••••");
        let say = Say {
            now: 1045,
            offset: 0,
            mask: &mask,
        };
        for st in Status::ALL {
            let s = session(st);
            let line = s.sentence(&say);
            assert!(
                line.starts_with("Codex ") || line == "You stopped Codex",
                "{line}"
            );
            assert!(line.split(' ').count() >= 3, "a subject and a verb: {line}");
            assert_ne!(line, st.word());
        }
        let mut s = session(Status::Working);
        s.step = Some("using a tool: \u{1b}[31mcargo test\u{1b}[0m".into());
        assert_eq!(s.sentence(&say), "Codex is using a tool: cargo test");
        s.status = Status::NeedsApproval;
        s.approval = " to run a command".into();
        assert_eq!(
            s.sentence(&say),
            "Codex is waiting for your approval to run a command"
        );
        s.status = Status::Error;
        s.problem = Some(Problem::Turn("bad key sk-secret\nmore".into()));
        assert_eq!(s.sentence(&say), "Codex stopped this turn with an error");
        assert_eq!(s.error(&say).unwrap().kind, "other");
        s.problem = Some(Problem::Exited(Some(1)));
        assert_eq!(s.sentence(&say), "Codex stopped unexpectedly (exit code 1)");
        s.status = Status::NoSignOfLife;
        assert_eq!(s.sentence(&say), "Codex has sent nothing for 45 s");
        s.status = Status::Ready;
        assert_eq!(s.sentence(&say), "Codex is ready for your next message");
        s.status = Status::Done;
        assert_eq!(s.sentence(&say), "Codex finished turn 3");
        let mut chat = session(Status::Working);
        chat.kind = Kind::Chat;
        chat.subject = "llama3.1".into();
        chat.step = Some("answering".into());
        assert_eq!(chat.sentence(&say), "llama3.1 is answering");
        let mut cc = session(Status::NeedsApproval);
        cc.kind = Kind::ClaudeCode;
        cc.subject = "Claude Code".into();
        assert_eq!(
            cc.sentence(&say),
            "Claude Code is waiting for your answer in its terminal"
        );
    }

    /// `SPEC-0363` AK-5: ages read "12 s", "3 min" and the time of day after an hour; a working
    /// session without an event for 30 s shows No sign of life, the next event makes it Working;
    /// while a tool call runs it comes only after 120 s.
    #[test]
    fn ages_and_no_sign_of_life() {
        assert_eq!(age(988, 1000, 0), "12 s");
        assert_eq!(age(820, 1000, 0), "3 min");
        assert_eq!(age(36_900, 40_600, 0), "10:15");
        assert_eq!(age(36_900, 40_600, 3600), "11:15");
        let mut t = Track::default();
        let working = |counter, tool| Observed {
            base: Some(Status::Working),
            counter,
            tool_running: tool,
            ..Observed::default()
        };
        assert_eq!(t.observe(&working(1, false), 1000, 30).0, Status::Working);
        assert_eq!(t.observe(&working(1, false), 1029, 30).0, Status::Working);
        let (st, since) = t.observe(&working(1, false), 1030, 30);
        assert_eq!((st, since), (Status::NoSignOfLife, 1000));
        let mut s = session(st);
        s.since = since;
        let mask = |t: &str| t.to_owned();
        let say = Say {
            now: 1030,
            offset: 0,
            mask: &mask,
        };
        assert_eq!(s.sentence(&say), "Codex has sent nothing for 30 s");
        assert_eq!(t.observe(&working(2, false), 1031, 30).0, Status::Working);
        assert_eq!(t.observe(&working(2, true), 1120, 30).0, Status::Working);
        assert_eq!(
            t.observe(&working(2, true), 1151, 30).0,
            Status::NoSignOfLife
        );
        // It never turns Ready by itself.
        assert_eq!(
            t.observe(&working(2, true), 5000, 30).0,
            Status::NoSignOfLife
        );
    }

    /// `SPEC-0363` AK-6: an Error stays needs-you after it was seen and leaves only with a new
    /// turn or the person's Dismiss.
    #[test]
    fn an_error_stays_until_resolved_or_dismissed() {
        let look = |base| Observed {
            base: Some(base),
            ..Observed::default()
        };
        let mut t = Track::default();
        assert_eq!(t.observe(&look(Status::Error), 10, 30).0, Status::Error);
        t.unseen = false;
        assert_eq!(
            t.observe(&look(Status::Stopped), 11, 30).0,
            Status::Error,
            "seeing it or stopping does not clear it"
        );
        assert_eq!(t.observe(&look(Status::Ready), 12, 30).0, Status::Error);
        assert_eq!(t.observe(&look(Status::Working), 13, 30).0, Status::Working);
        assert_eq!(t.observe(&look(Status::Ready), 14, 30).0, Status::Ready);
        assert_eq!(t.observe(&look(Status::Error), 15, 30).0, Status::Error);
        t.dismissed = true;
        assert_eq!(t.observe(&look(Status::Error), 16, 30).0, Status::Error);
        assert!(t.dismissed, "dismissed stays while the error stays");
        let mut a = session(Status::Error);
        a.since = 5;
        let mut b = session(Status::NeedsApproval);
        b.id = "gemini-1".into();
        b.since = 3;
        let mut c = session(Status::Ready);
        c.id = "chat-1".into();
        let all = vec![a.clone(), b, c];
        assert_eq!(
            next_needs_you(&all, None, true).as_deref(),
            Some("gemini-1")
        );
        assert_eq!(
            next_needs_you(&all, Some("gemini-1"), true).as_deref(),
            Some("codex-1")
        );
        assert_eq!(
            next_needs_you(&all, Some("gemini-1"), false).as_deref(),
            Some("codex-1")
        );
        let groups = grouped(&all);
        assert_eq!(groups[0].0, Group::NeedsYou);
        assert_eq!(groups[0].1[0].id, "gemini-1", "oldest wait first");
        a.needs_you = false;
        assert_eq!(
            a.group(),
            Group::ChatsAndIdle,
            "a dismissed error leaves Needs you"
        );
    }
}
