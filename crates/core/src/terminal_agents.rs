//! Terminal agents (`SPEC-0357` v2 behaviours 13–24, OBS-0121 gaps A17–A19): Claude Code run by
//! the person in a terminal tab of the project, followed through hooks that Claude Code runs
//! itself. Each hook appends the JSON object Claude Code hands it to the session's event file;
//! the registry reads those events and derives the session's state, the mode Claude Code reports
//! (IMP-0550), the turns with what they changed in the workspace and their undo (IMP-0552), and
//! whether the session counts as running work (IMP-0551).
//!
//! Toolkit-free: the window types the command into a terminal, sends Escape to stop a turn, and
//! tells the registry when the terminal is gone ([`TerminalGuard`]).

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent_host::AgentState;
use crate::agent_turns::{self, Snapshot, TurnChanges};

/// The program's name in rows and questions.
pub const PROGRAM: &str = "Claude Code";
/// The folder of the session files inside the settings folder (behaviour 15).
pub const SESSIONS_DIR: &str = "agent-sessions";
/// The hook events each session listens to (behaviour 15).
pub const HOOK_EVENTS: [&str; 7] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "Notification",
    "Stop",
    "SessionEnd",
];
/// The most bytes of one event that are read (behaviour 15).
pub const MAX_EVENT: usize = 64 * 1024;
/// How long a session may go without an event before its state is unknown (behaviour 16).
pub const SILENT: Duration = Duration::from_secs(30);
/// The most bytes of Claude Code's transcript read for one answer, from its end back to the
/// request (behaviour 16, v5.3).
const TRANSCRIPT_READ: u64 = 8 * 1024 * 1024;
/// The longest transcript line that is parsed; a longer one is skipped unread (behaviour 16,
/// v5.3).
const TRANSCRIPT_LINE: usize = 1024 * 1024;
/// The bytes read from the transcript at a time, from its end backwards.
const TRANSCRIPT_CHUNK: u64 = 64 * 1024;
/// Claude Code's note in its transcript that the person refused a tool use.
const REFUSED: &str = "[Request interrupted by user for tool use]";
/// The longest title (behaviour 16).
const TITLE_CHARS: usize = 60;
/// Output entries kept per session.
const MAX_OUTPUT: usize = 500;
/// The project's file of sessions to continue after a restart, in `.ferris-idea/`
/// (behaviour 25).
pub const RESUMABLE_FILE: &str = "claude-code-sessions.json";
/// The most sessions kept to continue (behaviour 25).
pub const MAX_RESUMABLE: usize = 20;

/// The modes offered at the start (behaviour 13); the modes without questions are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Mode {
    /// Claude Code asks before every edit and command it has no rule for (the default).
    Manual,
    /// Edits go through without a question; commands still ask.
    AcceptEdits,
    /// Claude Code only plans and changes nothing.
    Plan,
}

impl Mode {
    /// Every offered mode, the default first.
    pub const ALL: [Mode; 3] = [Mode::Manual, Mode::AcceptEdits, Mode::Plan];

    /// The value of `--permission-mode`, as Claude Code also reports it.
    pub fn arg(self) -> &'static str {
        match self {
            Mode::Manual => "manual",
            Mode::AcceptEdits => "acceptEdits",
            Mode::Plan => "plan",
        }
    }

    /// The words in the tab.
    pub fn words(self) -> &'static str {
        match self {
            Mode::Manual => "Manual",
            Mode::AcceptEdits => "Accept edits",
            Mode::Plan => "Plan",
        }
    }

    /// The mode of a `--permission-mode` value; `None` for one that is not offered.
    pub fn from_arg(arg: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| same_mode(*m, arg))
    }

    /// The next mode, for a button that cycles through them.
    pub fn next(self) -> Mode {
        match self {
            Mode::Manual => Mode::AcceptEdits,
            Mode::AcceptEdits => Mode::Plan,
            Mode::Plan => Mode::Manual,
        }
    }
}

/// Words for a mode name Claude Code reports; unknown names as they are.
pub fn mode_words(reported: &str) -> String {
    match reported {
        "manual" | "default" => "Manual".into(),
        "acceptEdits" => "Accept edits".into(),
        "plan" => "Plan".into(),
        "auto" => "Auto (no questions)".into(),
        "dontAsk" => "Don't ask".into(),
        "bypassPermissions" => "Bypass permissions".into(),
        other => other.chars().take(40).collect(),
    }
}

/// Whether a reported mode is the chosen one (`default` is the older name of `manual`).
fn same_mode(chosen: Mode, reported: &str) -> bool {
    reported == chosen.arg() || (chosen == Mode::Manual && reported == "default")
}

/// A model name that can be typed into the command (behaviour 14).
pub fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 100
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']'))
}

/// A session id of Claude Code that can be typed into `--resume` (behaviour 25).
pub fn valid_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A session of an earlier run that can be continued (behaviour 25).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resumable {
    /// Claude Code's own session id.
    pub session: String,
    /// The title (masked when shown).
    pub title: String,
    /// The `--permission-mode` value it was started with.
    pub mode: String,
    /// The model it was started with, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Quotes `s` for a POSIX shell: in single quotes, a quote inside as `'\''`.
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The settings Claude Code loads with `--settings` (behaviour 15): one hook per event that
/// appends its input and a line break to `events`.
pub fn settings_json(events: &Path) -> String {
    let file = shell_quote(&events.to_string_lossy());
    let command = format!("cat >> {file}; printf '\\n' >> {file}");
    let mut hooks = serde_json::Map::new();
    for e in HOOK_EVENTS {
        hooks.insert(
            e.to_owned(),
            json!([{"hooks": [{"type": "command", "command": command}]}]),
        );
    }
    serde_json::to_string_pretty(&json!({ "hooks": hooks })).unwrap_or_default()
}

/// Tells the registry when the session's terminal is gone: dropped with the terminal.
#[derive(Debug)]
pub struct TerminalGuard(Arc<AtomicBool>);

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// What a start hands the window: the session and the command to type.
#[derive(Debug)]
pub struct Started {
    /// The session's id.
    pub id: String,
    /// The arguments after the program, unquoted.
    pub args: Vec<String>,
    /// To be kept by the terminal (behaviour 16: a closed terminal ends the session).
    pub guard: TerminalGuard,
}

impl Started {
    /// The command line: `program` (already quoted for the shell) and the quoted arguments.
    pub fn command_line(&self, program: &str) -> String {
        let mut line = program.to_owned();
        for a in &self.args {
            line.push(' ');
            line.push_str(&shell_quote(a));
        }
        line
    }
}

/// One output entry of a session (behaviour 20).
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// `prompt`, `mode`, `notification`, `turn`, `host`.
    pub kind: String,
    /// The text, secrets not yet masked.
    pub text: String,
}

/// A session as shown (behaviours 16, 17, 24).
#[derive(Debug, Clone, Serialize)]
pub struct SessionSnapshot {
    /// The session's id, `claude-code-<n>`.
    pub id: String,
    /// The first line of the first prompt, or `Claude Code`.
    pub title: String,
    /// The state.
    #[serde(serialize_with = "state_name")]
    pub state: AgentState,
    /// Why, in words.
    pub detail: String,
    /// The mode asked for.
    pub chosen_mode: Mode,
    /// The mode Claude Code reports in force, once it reported one.
    pub reported_mode: Option<String>,
    /// The model asked for, if any.
    pub model: Option<String>,
    /// Prompts sent so far.
    pub turns: u64,
    /// The session ended (Claude Code ended or its terminal closed).
    pub ended: bool,
    /// Counter of output entries, for redrawing.
    pub output_seq: u64,
    /// Seconds since Claude Code's newest event, or since the start before the first one
    /// (`SPEC-0363` behaviour 11).
    pub quiet: u64,
}

fn state_name<S: serde::Serializer>(s: &AgentState, ser: S) -> Result<S::Ok, S::Error> {
    ser.serialize_str(s.name())
}

impl SessionSnapshot {
    /// The mode line of the row (behaviour 17) and whether it is a warning.
    pub fn mode_line(&self) -> (String, bool) {
        match &self.reported_mode {
            None => (
                format!("asked for: {}, not yet confirmed", self.chosen_mode.words()),
                false,
            ),
            Some(r) if same_mode(self.chosen_mode, r) => {
                (format!("Mode: {}", mode_words(r)), false)
            }
            Some(r) => (
                format!(
                    "Mode in force: {} (you chose {})",
                    mode_words(r),
                    self.chosen_mode.words()
                ),
                true,
            ),
        }
    }

    /// Whether the session works on a turn (behaviour 22).
    pub fn running(&self) -> bool {
        !self.ended
            && matches!(
                self.state,
                AgentState::Working | AgentState::WaitingForApproval
            )
    }

    /// Whether it needs the person (behaviour 21).
    pub fn needs_person(&self) -> bool {
        !self.ended
            && matches!(
                self.state,
                AgentState::WaitingForApproval | AgentState::WaitingForInput
            )
    }
}

struct Session {
    id: String,
    events: PathBuf,
    settings: PathBuf,
    offset: u64,
    partial: Vec<u8>,
    alive: Arc<AtomicBool>,
    title: Option<String>,
    state: AgentState,
    detail: String,
    chosen: Mode,
    reported: Option<String>,
    model: Option<String>,
    /// Claude Code's own session id, as its events report it (behaviour 25).
    claude_session: Option<String>,
    /// The session of an earlier run this one continues.
    resumes: Option<String>,
    started: Instant,
    last_event: Option<Instant>,
    turns: u64,
    /// The main turn runs: from `UserPromptSubmit` to `Stop` or Stop (behaviour 16, v3.1).
    turn_open: bool,
    prompt: String,
    before: Option<Snapshot>,
    changes: Vec<TurnChanges>,
    output: Vec<Entry>,
    output_seq: u64,
    ended: bool,
    /// Claude Code's transcript, from `transcript_path` of its events (behaviour 16, v5.2).
    transcript: Option<PathBuf>,
    /// The `tool_use_id` of the main agent's newest `PreToolUse`, while its request may wait.
    asking: Option<String>,
    /// The transcript's length when it was last read; it is read again only when it changed.
    transcript_len: Option<u64>,
}

impl Session {
    fn push(&mut self, kind: &str, text: impl Into<String>) {
        self.output.push(Entry {
            kind: kind.into(),
            text: text.into(),
        });
        self.output_seq += 1;
        if self.output.len() > MAX_OUTPUT {
            self.output.remove(0);
        }
    }

    fn end(&mut self, why: &str) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.state = AgentState::Done;
        self.detail = why.into();
        self.push("host", why);
    }
}

/// The terminal sessions of one workspace.
pub struct Registry {
    root: PathBuf,
    /// The `projects` folder of Claude Code's settings folder: transcripts are read only there.
    transcripts: PathBuf,
    sessions: Mutex<Vec<Session>>,
    started: Mutex<u64>,
    /// Proposals waiting in the diff viewer, as last told.
    pending: Mutex<usize>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn first_line(text: &str) -> String {
    let line = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut out: String = line.chars().take(TITLE_CHARS).collect();
    if line.chars().count() > TITLE_CHARS {
        out.push('…');
    }
    out
}

fn private_file(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    crate::private_fs::create_new(path)?.write_all(text.as_bytes())
}

impl Registry {
    /// A registry for the workspace `root` with no sessions.
    pub fn new(root: &Path) -> Self {
        Registry {
            root: std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()),
            transcripts: std::env::var_os("CLAUDE_CONFIG_DIR")
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")))
                .unwrap_or_default()
                .join("projects"),
            sessions: Mutex::new(Vec::new()),
            started: Mutex::new(0),
            pending: Mutex::new(0),
        }
    }

    /// The workspace.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Prepares a session (behaviours 14, 15): its event file and settings file in
    /// `<settings folder>/agent-sessions`, private, and the arguments for Claude Code.
    pub fn start(
        &self,
        settings_dir: &Path,
        mode: Mode,
        model: Option<&str>,
    ) -> Result<Started, String> {
        self.start_resuming(settings_dir, mode, model, None)
    }

    /// As [`Registry::start`], continuing Claude Code's session `resume` of an earlier run with
    /// `--resume` (behaviour 25).
    pub fn start_resuming(
        &self,
        settings_dir: &Path,
        mode: Mode,
        model: Option<&str>,
        resume: Option<&str>,
    ) -> Result<Started, String> {
        if let Some(r) = resume
            && !valid_session_id(r)
        {
            return Err("that is no session id of Claude Code".into());
        }
        let model = model.map(str::trim).filter(|m| !m.is_empty());
        if let Some(m) = model
            && !valid_model(m)
        {
            return Err(format!(
                "the model name `{}` has characters a model name does not have",
                m.chars().take(40).collect::<String>()
            ));
        }
        let dir = settings_dir.join(SESSIONS_DIR);
        crate::private_fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let n = {
            let mut s = lock(&self.started);
            *s += 1;
            *s
        };
        let id = format!("claude-code-{n}");
        let stem = format!("{}-{}-{n}", std::process::id(), unique());
        let events = dir.join(format!("{stem}.events"));
        let settings = dir.join(format!("{stem}.settings.json"));
        private_file(&events, "").map_err(|e| format!("{}: {e}", events.display()))?;
        private_file(&settings, &settings_json(&events))
            .map_err(|e| format!("{}: {e}", settings.display()))?;
        let mut args = vec![
            "--settings".to_owned(),
            settings.to_string_lossy().into_owned(),
            "--permission-mode".to_owned(),
            mode.arg().to_owned(),
        ];
        if let Some(m) = model {
            args.push("--model".into());
            args.push(m.into());
        }
        if let Some(r) = resume {
            args.push("--resume".into());
            args.push(r.into());
        }
        let alive = Arc::new(AtomicBool::new(true));
        let mut session = Session {
            id: id.clone(),
            events,
            settings,
            offset: 0,
            partial: Vec::new(),
            alive: alive.clone(),
            title: None,
            state: AgentState::WaitingForInput,
            detail: "Claude Code is starting; answer it in its terminal if it asks".into(),
            chosen: mode,
            reported: None,
            model: model.map(str::to_owned),
            claude_session: None,
            resumes: resume.map(str::to_owned),
            started: Instant::now(),
            last_event: None,
            turns: 0,
            turn_open: false,
            prompt: String::new(),
            before: None,
            changes: Vec::new(),
            output: Vec::new(),
            output_seq: 0,
            ended: false,
            transcript: None,
            asking: None,
            transcript_len: None,
        };
        session.push(
            "host",
            match resume {
                Some(_) => format!(
                    "Claude Code continues an earlier session in the terminal, asked for mode {}",
                    mode.words()
                ),
                None => format!(
                    "Claude Code started in the terminal, asked for mode {}",
                    mode.words()
                ),
            },
        );
        lock(&self.sessions).push(session);
        Ok(Started {
            id,
            args,
            guard: TerminalGuard(alive),
        })
    }

    /// Reads new events of every session and updates their states (behaviours 16, 17, 19).
    /// `pending_diffs`: proposals of Claude Code waiting in the diff viewer (SPEC-0358).
    pub fn poll(&self, pending_diffs: usize) {
        let now = Instant::now();
        let mut sessions = lock(&self.sessions);
        let mut remember = false;
        for s in sessions.iter_mut().filter(|s| !s.ended) {
            for event in read_events(s) {
                let before = (s.claude_session.clone(), s.title.clone());
                self.apply(s, &event);
                remember |= s.claude_session.is_some()
                    && (s.claude_session.clone(), s.title.clone()) != before;
            }
            if !s.ended && !s.alive.load(Ordering::SeqCst) {
                s.end("the terminal of Claude Code was closed");
            }
            self.read_answer(s);
            if !s.ended
                && s.last_event.is_none()
                && now.saturating_duration_since(s.started) >= SILENT
                && s.state != AgentState::Unknown
            {
                s.state = AgentState::Unknown;
                s.detail = "Claude Code reports no state; are its hooks switched off?".into();
            }
        }
        *lock(&self.pending) = pending_diffs;
        if remember {
            self.remember(&sessions);
        }
    }

    /// Writes the sessions to continue after a restart (behaviour 25): this run's sessions with
    /// a session id first, newest first, then the earlier ones not continued, at most
    /// [`MAX_RESUMABLE`].
    fn remember(&self, sessions: &[Session]) {
        let mut list: Vec<Resumable> = sessions
            .iter()
            .rev()
            .filter_map(|s| {
                Some(Resumable {
                    session: s.claude_session.clone()?,
                    title: s.title.clone().unwrap_or_else(|| PROGRAM.into()),
                    mode: s.chosen.arg().into(),
                    model: s.model.clone(),
                })
            })
            .collect();
        let gone: Vec<&str> = sessions
            .iter()
            .filter_map(|s| s.resumes.as_deref())
            .collect();
        for r in load_resumable(&self.root) {
            if !gone.contains(&r.session.as_str()) && !list.iter().any(|l| l.session == r.session) {
                list.push(r);
            }
        }
        list.truncate(MAX_RESUMABLE);
        crate::local_state::refresh_local_state_ignore(&self.root);
        if let Ok(text) = serde_json::to_string_pretty(&list) {
            let _ = std::fs::write(self.root.join(".ferris-idea").join(RESUMABLE_FILE), text);
        }
    }

    /// The sessions of earlier runs that can be continued (behaviour 25): the saved ones that no
    /// session of this run continues or is.
    pub fn resumable(&self) -> Vec<Resumable> {
        let sessions = lock(&self.sessions);
        load_resumable(&self.root)
            .into_iter()
            .filter(|r| {
                !sessions.iter().any(|s| {
                    s.resumes.as_deref() == Some(r.session.as_str())
                        || s.claude_session.as_deref() == Some(r.session.as_str())
                })
            })
            .collect()
    }

    fn apply(&self, s: &mut Session, e: &Value) {
        s.last_event = Some(Instant::now());
        if let Some(id) = e["session_id"].as_str().filter(|id| valid_session_id(id)) {
            s.claude_session = Some(id.to_owned());
        }
        if s.transcript.is_none() {
            s.transcript = e["transcript_path"]
                .as_str()
                .and_then(|p| self.transcript_file(Path::new(p)));
        }
        if let Some(m) = e["permission_mode"].as_str().filter(|m| !m.is_empty()) {
            if s.reported.as_deref() != Some(m) {
                s.push("mode", format!("Mode in force: {}", mode_words(m)));
            }
            s.reported = Some(m.chars().take(40).collect());
        }
        // An event of a subagent or a background agent of Claude Code (behaviour 16, v3.1).
        let background = e["agent_id"].as_str().is_some_and(|a| !a.is_empty());
        let name = e["hook_event_name"].as_str().unwrap_or("");
        if !background && name != "Notification" {
            s.asking = (name == "PreToolUse")
                .then(|| e["tool_use_id"].as_str().map(str::to_owned))
                .flatten();
        }
        match name {
            "SessionStart" => {
                s.state = AgentState::WaitingForInput;
                s.detail = "waits for your first prompt".into();
            }
            "UserPromptSubmit" => {
                let prompt = e["prompt"].as_str().unwrap_or("").to_owned();
                if s.title.is_none() && !first_line(&prompt).is_empty() {
                    s.title = Some(first_line(&prompt));
                }
                s.turns += 1;
                s.prompt = prompt.chars().take(80).collect();
                s.before = Some(agent_turns::snapshot(&self.root));
                s.push("prompt", prompt.chars().take(2000).collect::<String>());
                s.turn_open = true;
                s.state = AgentState::Working;
                s.detail = "works on your prompt".into();
            }
            // A background agent going on after the turn ended keeps it ended (v3.1).
            "PreToolUse" | "PostToolUse" if background && !s.turn_open => {
                s.state = AgentState::Idle;
                s.detail = "the turn ended; a background agent of Claude Code still works".into();
            }
            // A `PostToolUse` read after `Stop` reports a tool of the ended turn; it starts no
            // work (v4.1).
            "PostToolUse" if !s.turn_open && s.turns > 0 => {}
            "PreToolUse" | "PostToolUse" => {
                // Work of the main agent outside a turn (Claude Code went on after Stop of
                // behaviour 18) is a turn until its `Stop` (v4.1).
                if !background {
                    s.turn_open = true;
                }
                s.state = AgentState::Working;
                s.detail = "works on your prompt".into();
            }
            "Notification" => {
                let message: String = e["message"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(300)
                    .collect();
                if e["notification_type"].as_str() == Some("permission_prompt")
                    || (e["notification_type"].is_null()
                        && message.to_lowercase().contains("permission"))
                {
                    s.state = AgentState::WaitingForApproval;
                    s.detail = "answer Claude Code in its terminal".into();
                } else {
                    // Claude Code waits for the person: a turn whose `Stop` is missing or late
                    // has ended (v4.1).
                    let idle = e["notification_type"].as_str() == Some("idle_prompt")
                        || (e["notification_type"].is_null()
                            && message.to_lowercase().contains("waiting for your input"));
                    if idle && s.turn_open && !background {
                        self.close_turn(s, "ended");
                        s.turn_open = false;
                    }
                    s.state = AgentState::WaitingForInput;
                    s.detail = if message.is_empty() {
                        "waits for you in its terminal".into()
                    } else {
                        message.clone()
                    };
                }
                if !message.is_empty() {
                    s.push("notification", message);
                }
            }
            "Stop" => {
                // Claude Code's last answer of the turn, when it hands it to the hook.
                if let Some(m) = e["last_assistant_message"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                {
                    s.push("message", m.chars().take(4000).collect::<String>());
                }
                self.close_turn(s, "ended");
                s.turn_open = false;
                s.state = AgentState::Idle;
                s.detail = "the turn ended; waits for your next prompt".into();
            }
            "SessionEnd" => s.end("Claude Code ended"),
            _ => {}
        }
    }

    /// `path` when it is a regular `.jsonl` file inside Claude Code's `projects` folder after
    /// links are resolved (behaviour 16, v5.2).
    fn transcript_file(&self, path: &Path) -> Option<PathBuf> {
        let base = std::fs::canonicalize(&self.transcripts).ok()?;
        let file = std::fs::canonicalize(path).ok()?;
        (file.starts_with(&base)
            && file.extension().is_some_and(|x| x == "jsonl")
            && file.metadata().is_ok_and(|m| m.is_file()))
        .then_some(file)
    }

    /// Whether the person answered the waiting request of `s` in the terminal (behaviour 16,
    /// v5.2): Claude Code runs no hook for a refusal, its transcript records it.
    fn read_answer(&self, s: &mut Session) {
        // The person may answer before Claude Code's `permission_prompt` arrives: Working too.
        if s.ended
            || !matches!(
                s.state,
                AgentState::WaitingForApproval | AgentState::Working
            )
        {
            return;
        }
        let (Some(tool), Some(file)) = (s.asking.clone(), s.transcript.clone()) else {
            return;
        };
        let len = std::fs::metadata(&file).map_or(0, |m| m.len());
        if s.transcript_len.replace(len) == Some(len) {
            return;
        }
        match answer(&since_request(&file, &tool), &tool) {
            Some(Answer::Refused) => {
                s.asking = None;
                self.close_turn(s, "declined");
                s.turn_open = false;
                s.state = AgentState::Idle;
                s.detail = "you declined Claude Code's request; waits for your next prompt".into();
            }
            Some(Answer::Ran) => {
                s.asking = None;
                if s.state == AgentState::WaitingForApproval {
                    s.state = AgentState::Working;
                    s.detail = "works on your prompt".into();
                }
            }
            None => {}
        }
    }

    /// Closes the open turn of `s`: lists what it changed for Undo turn (behaviour 19).
    fn close_turn(&self, s: &mut Session, how: &str) {
        if let Some(before) = s.before.take() {
            let t = agent_turns::compare(&self.root, &before, s.turns, &s.prompt);
            s.push(
                "turn",
                format!("Turn {} {how}, {} file(s) changed", s.turns, t.files.len()),
            );
            s.changes.push(t);
        } else {
            s.push("turn", format!("The turn {how}"));
        }
    }

    /// Stop was sent to session `id` (behaviour 18, v2.1): Claude Code runs no `Stop` hook for
    /// an interrupted turn, so the session would stay Working and be named as running work on
    /// closing and quitting. A Working or Needs approval session waits for input from now on and
    /// its turn is closed as interrupted, with what it changed; Claude Code's next event sets the
    /// state again.
    pub fn interrupted(&self, id: &str) {
        let mut sessions = lock(&self.sessions);
        let Some(s) = sessions.iter_mut().find(|s| s.id == id && !s.ended) else {
            return;
        };
        if !matches!(
            s.state,
            AgentState::Working | AgentState::WaitingForApproval
        ) {
            return;
        }
        self.close_turn(s, "interrupted");
        s.turn_open = false;
        s.state = AgentState::WaitingForInput;
        s.detail = "interrupted; waits for your next prompt".into();
    }

    /// Session `id` ended, and `why`; nothing for one that has ended.
    pub(crate) fn end_session(&self, id: &str, why: &str) {
        let mut sessions = lock(&self.sessions);
        if let Some(s) = sessions.iter_mut().find(|s| s.id == id) {
            s.end(why);
        }
    }

    /// Adds `text` of Ferris IDEA to the output of session `id`.
    pub(crate) fn say(&self, id: &str, text: &str) {
        let mut sessions = lock(&self.sessions);
        if let Some(s) = sessions.iter_mut().find(|s| s.id == id) {
            s.push("host", text);
        }
    }

    /// How long ago session `id` started, without the time the computer slept.
    pub(crate) fn age(&self, id: &str) -> Option<Duration> {
        let sessions = lock(&self.sessions);
        let s = sessions.iter().find(|s| s.id == id)?;
        Some(s.started.elapsed())
    }

    /// The sessions, oldest first.
    pub fn list(&self) -> Vec<SessionSnapshot> {
        let pending = *lock(&self.pending);
        lock(&self.sessions)
            .iter()
            .map(|s| {
                let mut snap = SessionSnapshot {
                    id: s.id.clone(),
                    title: s.title.clone().unwrap_or_else(|| PROGRAM.into()),
                    state: s.state,
                    detail: s.detail.clone(),
                    chosen_mode: s.chosen,
                    reported_mode: s.reported.clone(),
                    model: s.model.clone(),
                    turns: s.turns,
                    ended: s.ended,
                    output_seq: s.output_seq,
                    quiet: s.last_event.unwrap_or(s.started).elapsed().as_secs(),
                };
                if pending > 0 && !s.ended && snap.state == AgentState::Working {
                    snap.state = AgentState::WaitingForApproval;
                    snap.detail = "review the proposed change in the diff viewer".into();
                }
                snap
            })
            .collect()
    }

    /// One session.
    pub fn snapshot(&self, id: &str) -> Option<SessionSnapshot> {
        self.list().into_iter().find(|s| s.id == id)
    }

    /// Whether `id` is a session of this registry.
    pub fn has(&self, id: &str) -> bool {
        lock(&self.sessions).iter().any(|s| s.id == id)
    }

    /// The output of session `id`.
    pub fn output(&self, id: &str) -> Vec<Entry> {
        lock(&self.sessions)
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.output.clone())
            .unwrap_or_default()
    }

    /// What each turn of session `id` changed.
    pub fn changes(&self, id: &str) -> Vec<TurnChanges> {
        lock(&self.sessions)
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.changes.clone())
            .unwrap_or_default()
    }

    /// Undoes turn `turn` of session `id` (behaviour 19): all or nothing, refused while a file
    /// changed after the turn. Answers the files put back.
    pub fn undo_turn(&self, id: &str, turn: u64) -> Result<Vec<String>, String> {
        let mut sessions = lock(&self.sessions);
        let s = sessions
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("there is no terminal session `{id}`"))?;
        if s.before.is_some() {
            return Err("Claude Code is working on a turn; stop it first".into());
        }
        let t = s
            .changes
            .iter_mut()
            .find(|t| t.turn == turn)
            .ok_or_else(|| format!("turn {turn} changed nothing that can be undone"))?;
        let back = t.undo(&self.root)?;
        s.push(
            "host",
            format!("Turn {turn} undone: {} file(s) put back", back.len()),
        );
        Ok(back)
    }

    /// The sessions at work, or whose state nobody can tell (`SPEC-0393` behaviour 34), as the
    /// questions on closing and quitting name them; only those whose id `which` takes.
    pub fn at_work_names(&self, which: impl Fn(&str) -> bool) -> Vec<String> {
        self.list()
            .into_iter()
            .filter(|s| s.running() || (!s.ended && s.state == AgentState::Unknown))
            .filter(|s| which(&s.id))
            .map(|s| {
                let state = match s.state {
                    AgentState::Working => "working",
                    AgentState::Unknown => "unknown",
                    _ => "needs approval",
                };
                format!("agent \"{PROGRAM}: {}\" ({state})", s.title)
            })
            .collect()
    }

    /// Running work for the questions on closing and quitting (behaviour 22).
    pub fn running_names(&self) -> Vec<String> {
        self.list()
            .into_iter()
            .filter(SessionSnapshot::running)
            .map(|s| {
                let state = if s.state == AgentState::Working {
                    "working"
                } else {
                    "needs approval"
                };
                format!("agent \"{PROGRAM}: {}\" ({state})", s.title)
            })
            .collect()
    }

    /// Removes the session files of every session (Ferris IDEA quits or the window closes).
    pub fn remove_files(&self) {
        for s in lock(&self.sessions).iter() {
            let _ = std::fs::remove_file(&s.events);
            let _ = std::fs::remove_file(&s.settings);
        }
    }

    /// The sessions as MCP answers them (behaviour 24).
    pub fn to_json(&self) -> Value {
        let list = self.list();
        let sessions = lock(&self.sessions);
        Value::Array(
            list.iter()
                .map(|snap| {
                    let mut v = serde_json::to_value(snap).unwrap_or(Value::Null);
                    let turns: Vec<Value> = sessions
                        .iter()
                        .find(|s| s.id == snap.id)
                        .map(|s| {
                            s.changes
                                .iter()
                                .map(|t| {
                                    json!({"turn": t.turn, "files": t.files, "undone": t.undone})
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    v["changes"] = Value::Array(turns);
                    v["program"] = json!(PROGRAM);
                    v
                })
                .collect(),
        )
    }
}

impl Drop for Registry {
    /// The session files go with the window (behaviour 15).
    fn drop(&mut self) {
        self.remove_files();
    }
}

fn unique() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// New complete events of `s`'s file; a line over [`MAX_EVENT`] bytes or that is no JSON
/// object is skipped.
/// The saved sessions of the project `root` (behaviour 25); invalid entries are left out.
pub fn load_resumable(root: &Path) -> Vec<Resumable> {
    std::fs::read_to_string(root.join(".ferris-idea").join(RESUMABLE_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Resumable>>(&t).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|r| {
            valid_session_id(&r.session)
                && Mode::from_arg(&r.mode).is_some()
                && r.model.as_deref().is_none_or(valid_model)
        })
        .map(|mut r| {
            r.title = r.title.chars().take(TITLE_CHARS + 1).collect();
            r
        })
        .take(MAX_RESUMABLE)
        .collect()
}

/// How the person answered a request, as Claude Code's transcript records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// The tool ran (allowed, or allowed by a rule).
    Ran,
    /// The person refused it.
    Refused,
}

/// The lines of `file` from Claude Code's request `tool` (its `tool_use`) to the end, oldest
/// first (behaviour 16, v5.3). The file is read line by line from its end backwards until that
/// request, at most [`TRANSCRIPT_READ`] bytes; a line longer than [`TRANSCRIPT_LINE`] (an
/// attachment, a request blob) is skipped without being kept or parsed, and so is a line
/// that is no JSON.
fn since_request(file: &Path, tool: &str) -> String {
    let Ok(mut f) = std::fs::File::open(file) else {
        return String::new();
    };
    let mut pos = f.metadata().map_or(0, |m| m.len());
    let floor = pos.saturating_sub(TRANSCRIPT_READ);
    // The start of a line whose beginning lies before `pos`, and whether it is too long.
    let mut carry: Vec<u8> = Vec::new();
    let mut long = false;
    let mut lines: Vec<String> = Vec::new();
    let is_request = |v: &Value| {
        v["type"] == "assistant"
            && v["message"]["content"]
                .as_array()
                .is_some_and(|c| c.iter().any(|p| p["type"] == "tool_use" && p["id"] == tool))
    };
    let keep = |line: &[u8], lines: &mut Vec<String>| -> bool {
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            return false;
        };
        lines.push(String::from_utf8_lossy(line).trim_end().to_owned());
        is_request(&v)
    };
    while pos > floor {
        let n = TRANSCRIPT_CHUNK.min(pos - floor);
        pos -= n;
        let mut chunk = vec![0; n as usize];
        if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut chunk).is_err() {
            return String::new();
        }
        let mut end = chunk.len();
        while let Some(i) = chunk[..end].iter().rposition(|b| *b == b'\n') {
            // `chunk[i + 1..end]` and `carry` form one whole line.
            let part = &chunk[i + 1..end];
            if !long && part.len() + carry.len() <= TRANSCRIPT_LINE {
                let mut line = part.to_vec();
                line.extend_from_slice(&carry);
                if keep(&line, &mut lines) {
                    lines.reverse();
                    return lines.join("\n");
                }
            }
            carry.clear();
            long = false;
            end = i;
        }
        if !long && end + carry.len() <= TRANSCRIPT_LINE {
            let mut start = chunk[..end].to_vec();
            start.extend_from_slice(&carry);
            carry = start;
        } else {
            carry.clear();
            long = true;
        }
    }
    // The file's first line, when it was reached.
    if pos == 0 && !long && !carry.is_empty() {
        keep(&carry, &mut lines);
    }
    lines.reverse();
    lines.join("\n")
}

/// The answer to the tool use `tool` in `transcript`: its `tool_result`, and whether Claude
/// Code's note of a refusal follows it. A failed result with nothing after it yet waits, since
/// the note may still be on its way.
fn answer(transcript: &str, tool: &str) -> Option<Answer> {
    let mut entries = transcript
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["type"] == "user" || v["type"] == "assistant");
    let result = entries.find_map(|v| {
        v["message"]["content"].as_array().and_then(|c| {
            c.iter()
                .find(|p| p["type"] == "tool_result" && p["tool_use_id"] == tool)
                .cloned()
        })
    })?;
    let refused = |v: &Value| {
        let content = &v["message"]["content"];
        v["type"] == "user"
            && (content.as_str() == Some(REFUSED)
                || content
                    .as_array()
                    .is_some_and(|c| c.iter().any(|p| p["text"].as_str() == Some(REFUSED))))
    };
    match entries.next() {
        Some(next) if refused(&next) => Some(Answer::Refused),
        Some(_) => Some(Answer::Ran),
        None if result["is_error"] == true => None,
        None => Some(Answer::Ran),
    }
}

fn read_events(s: &mut Session) -> Vec<Value> {
    let Ok(mut f) = std::fs::File::open(&s.events) else {
        return Vec::new();
    };
    let len = f.metadata().map_or(0, |m| m.len());
    if len < s.offset {
        s.offset = 0;
        s.partial.clear();
    }
    if len == s.offset || f.seek(SeekFrom::Start(s.offset)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    let read = f.take(4 * 1024 * 1024).read_to_end(&mut buf).unwrap_or(0);
    s.offset += read as u64;
    s.partial.extend_from_slice(&buf);
    let mut out = Vec::new();
    while let Some(pos) = s.partial.iter().position(|b| *b == b'\n') {
        let line: Vec<u8> = s.partial.drain(..=pos).collect();
        if line.len() > MAX_EVENT {
            continue;
        }
        if let Ok(v) = serde_json::from_slice::<Value>(&line)
            && v.is_object()
        {
            out.push(v);
        }
    }
    if s.partial.len() > MAX_EVENT {
        // An event without its end that is too long: dropped up to the next line break.
        s.partial.clear();
    }
    out
}

/// One registry per workspace and process, shared by the window and its MCP server.
pub fn shared(root: &Path) -> Arc<Registry> {
    type All = Mutex<Vec<(PathBuf, std::sync::Weak<Registry>)>>;
    static ALL: std::sync::LazyLock<All> = std::sync::LazyLock::new(All::default);
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut all = lock(&ALL);
    all.retain(|(_, w)| w.strong_count() > 0);
    if let Some(r) = all
        .iter()
        .find(|(r, _)| *r == root)
        .and_then(|(_, w)| w.upgrade())
    {
        return r;
    }
    let r = Arc::new(Registry::new(&root));
    all.push((root, Arc::downgrade(&r)));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ferris-idea-terminal-agents-{name}-{}-{}",
            std::process::id(),
            unique()
        ));
        std::fs::create_dir_all(d.join("project/src")).unwrap();
        std::fs::create_dir_all(d.join("settings")).unwrap();
        d
    }

    fn event(s: &Started, reg: &Registry, v: Value) {
        let file = lock(&reg.sessions)
            .iter()
            .find(|x| x.id == s.id)
            .unwrap()
            .events
            .clone();
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str(&v.to_string());
        text.push('\n');
        std::fs::write(&file, text).unwrap();
        reg.poll(0);
    }

    /// Behaviour 25: a session's id and title are kept for the next run; continuing types
    /// `--resume`, takes the session off the list, and a bad id is refused.
    #[test]
    fn sessions_are_kept_and_continued_after_a_restart() {
        let d = dir("resume");
        let project = d.join("project");
        {
            let reg = Registry::new(&project);
            assert!(reg.resumable().is_empty());
            let s = reg
                .start(&d.join("settings"), Mode::Plan, Some("sonnet"))
                .unwrap();
            event(
                &s,
                &reg,
                json!({"hook_event_name": "SessionStart", "session_id": "abc-123"}),
            );
            event(
                &s,
                &reg,
                json!({"hook_event_name": "UserPromptSubmit", "session_id": "abc-123",
                       "prompt": "Rename the parser"}),
            );
            // A session of this run is not offered to continue.
            assert!(reg.resumable().is_empty());
            let bad = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
            event(
                &bad,
                &reg,
                json!({"hook_event_name": "SessionStart", "session_id": "x; y"}),
            );
        }
        let ignore = std::fs::read_to_string(project.join(".ferris-idea/.gitignore")).unwrap();
        assert!(ignore.lines().any(|l| l == RESUMABLE_FILE), "{ignore}");
        let reg = Registry::new(&project);
        assert_eq!(
            reg.resumable(),
            vec![Resumable {
                session: "abc-123".into(),
                title: "Rename the parser".into(),
                mode: "plan".into(),
                model: Some("sonnet".into()),
            }]
        );
        assert!(
            reg.start_resuming(&d.join("settings"), Mode::Plan, None, Some("x y"))
                .is_err()
        );
        let s = reg
            .start_resuming(
                &d.join("settings"),
                Mode::Plan,
                Some("sonnet"),
                Some("abc-123"),
            )
            .unwrap();
        assert_eq!(&s.args[s.args.len() - 2..], ["--resume", "abc-123"]);
        assert!(reg.resumable().is_empty());
        // Claude Code may give the continued session a new id: the old one is dropped.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "SessionStart", "session_id": "def-456"}),
        );
        let saved = load_resumable(&project);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].session, "def-456");
        drop(reg);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_start_makes_private_files_with_the_seven_hooks_and_the_arguments() {
        let d = dir("start");
        let reg = Registry::new(&d.join("project"));
        let s = reg
            .start(&d.join("settings"), Mode::AcceptEdits, Some("sonnet"))
            .unwrap();
        assert_eq!(s.id, "claude-code-1");
        assert_eq!(s.args[0], "--settings");
        assert_eq!(
            &s.args[2..],
            ["--permission-mode", "acceptEdits", "--model", "sonnet"]
        );
        let settings: Value =
            serde_json::from_str(&std::fs::read_to_string(&s.args[1]).unwrap()).unwrap();
        for e in HOOK_EVENTS {
            let cmd = settings["hooks"][e][0]["hooks"][0]["command"]
                .as_str()
                .unwrap();
            assert!(
                cmd.starts_with("cat >> '") && cmd.contains(".events'"),
                "{cmd}"
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(Path::new(&s.args[1])), 0o600);
            assert_eq!(mode(&d.join("settings").join(SESSIONS_DIR)), 0o700);
        }
        let line = s.command_line("'/opt/my bin/claude'");
        assert!(
            line.starts_with("'/opt/my bin/claude' '--settings' '"),
            "{line}"
        );
        assert!(line.ends_with("'--model' 'sonnet'"), "{line}");
        assert!(
            reg.start(&d.join("settings"), Mode::Manual, Some("x; rm -rf /"))
                .is_err()
        );
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
        reg.remove_files();
        assert!(!Path::new(&s.args[1]).exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn events_move_the_state_and_the_reported_mode_is_shown_honestly() {
        let d = dir("state");
        let reg = Registry::new(&d.join("project"));
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::WaitingForInput);
        assert_eq!(
            snap.mode_line(),
            ("asked for: Manual, not yet confirmed".into(), false)
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "SessionStart", "permission_mode": "auto"}),
        );
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.detail, "waits for your first prompt");
        assert_eq!(
            snap.mode_line(),
            (
                "Mode in force: Auto (no questions) (you chose Manual)".into(),
                true
            )
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "permission_mode": "manual",
                   "prompt": "Add a test for parse\nwith details"}),
        );
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::Working);
        assert_eq!(snap.title, "Add a test for parse");
        assert_eq!(snap.mode_line(), ("Mode: Manual".into(), false));
        assert!(snap.running());
        assert_eq!(
            reg.running_names(),
            vec!["agent \"Claude Code: Add a test for parse\" (working)".to_owned()]
        );
        // A proposal waiting in the diff viewer is an approval.
        reg.poll(1);
        assert_eq!(
            reg.snapshot(&s.id).unwrap().state,
            AgentState::WaitingForApproval
        );
        reg.poll(0);
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "permission_prompt",
                   "message": "Claude needs your permission to use Bash"}),
        );
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::WaitingForApproval);
        assert_eq!(snap.detail, "answer Claude Code in its terminal");
        assert!(snap.needs_person());
        event(&s, &reg, json!({"hook_event_name": "PostToolUse"}));
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Working);
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Stop", "last_assistant_message": "Added the test."}),
        );
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::Idle);
        assert!(!snap.running());
        assert!(reg.running_names().is_empty());
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "idle_prompt",
                   "message": "Claude is waiting for your input"}),
        );
        assert_eq!(
            reg.snapshot(&s.id).unwrap().detail,
            "Claude is waiting for your input"
        );
        // Lines that are no JSON object are skipped.
        event(&s, &reg, json!("not an object"));
        event(&s, &reg, json!({"hook_event_name": "SessionEnd"}));
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::Done);
        assert!(snap.ended);
        let kinds: Vec<String> = reg.output(&s.id).into_iter().map(|e| e.kind).collect();
        assert!(kinds.contains(&"prompt".to_owned()) && kinds.contains(&"turn".to_owned()));
        assert!(
            reg.output(&s.id)
                .iter()
                .any(|e| e.kind == "message" && e.text == "Added the test.")
        );
        let json = reg.to_json();
        assert_eq!(json[0]["state"], "done");
        assert_eq!(json[0]["program"], PROGRAM);
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_closed_terminal_ends_the_session() {
        let d = dir("closed");
        let reg = Registry::new(&d.join("project"));
        let s = reg.start(&d.join("settings"), Mode::Plan, None).unwrap();
        let id = s.id.clone();
        drop(s.guard);
        reg.poll(0);
        let snap = reg.snapshot(&id).unwrap();
        assert_eq!(snap.state, AgentState::Done);
        assert_eq!(snap.detail, "the terminal of Claude Code was closed");
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_turn_lists_its_files_and_undo_refuses_a_later_change() {
        let d = dir("undo");
        let root = d.join("project");
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        let reg = Registry::new(&root);
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "prompt": "double"}),
        );
        std::fs::write(root.join("src/main.rs"), "fn main() {}\nfn double() {}\n").unwrap();
        std::fs::write(root.join("notes.txt"), "made by a command\n").unwrap();
        assert!(
            reg.undo_turn(&s.id, 1).is_err(),
            "no undo while the turn runs"
        );
        event(&s, &reg, json!({"hook_event_name": "Stop"}));
        let t = &reg.changes(&s.id)[0];
        let mut files: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
        files.sort_unstable();
        assert_eq!(files, ["notes.txt", "src/main.rs"]);
        // Someone changed a file after the turn: undo names it and changes nothing.
        std::fs::write(root.join("notes.txt"), "edited later\n").unwrap();
        let e = reg.undo_turn(&s.id, 1).unwrap_err();
        assert!(e.contains("notes.txt: changed again after the turn"), "{e}");
        assert_eq!(
            std::fs::read_to_string(root.join("notes.txt")).unwrap(),
            "edited later\n"
        );
        std::fs::write(root.join("notes.txt"), "made by a command\n").unwrap();
        let back = reg.undo_turn(&s.id, 1).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(
            std::fs::read_to_string(root.join("src/main.rs")).unwrap(),
            "fn main() {}\n"
        );
        assert!(!root.join("notes.txt").exists());
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_silent_session_is_unknown_never_idle() {
        let d = dir("silent");
        let reg = Registry::new(&d.join("project"));
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        if let Some(x) = lock(&reg.sessions).iter_mut().find(|x| x.id == s.id) {
            x.started = Instant::now().checked_sub(SILENT).unwrap();
        }
        reg.poll(0);
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Unknown);
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Behaviour 16 (v3.1, hand test 220): Claude Code's background agents report tool events
    /// with an `agent_id` after the main turn's `Stop` (seen with Claude Code 2.1.332); they no
    /// longer put the finished turn back to Working, nor name it on quitting.
    #[test]
    fn background_agent_events_after_the_turn_keep_it_idle() {
        let d = dir("background");
        let reg = Registry::new(&d.join("project"));
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        let sub = |name: &str| {
            json!({"hook_event_name": name, "tool_name": "Write",
                   "agent_id": "a972f8137176c0033", "agent_type": "general-purpose"})
        };
        event(&s, &reg, json!({"hook_event_name": "SessionStart"}));
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "prompt": "write hello.txt"}),
        );
        // Inside the open turn a subagent's work is the turn's work.
        event(&s, &reg, sub("PreToolUse"));
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Working);
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PostToolUse", "tool_name": "Write"}),
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Stop", "last_assistant_message": "Created hello.txt."}),
        );
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Idle);
        // After Stop: the background agent goes on.
        event(&s, &reg, sub("PreToolUse"));
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::Idle);
        assert_eq!(
            snap.detail,
            "the turn ended; a background agent of Claude Code still works"
        );
        assert!(!snap.running());
        assert!(reg.running_names().is_empty(), "quitting names no agent");
        // Its question needs the person; the answer leads back to Idle.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "permission_prompt",
                   "message": "Claude needs your permission to use Write"}),
        );
        assert_eq!(
            reg.snapshot(&s.id).unwrap().state,
            AgentState::WaitingForApproval
        );
        event(&s, &reg, sub("PostToolUse"));
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Idle);
        assert!(reg.running_names().is_empty());
        // The next prompt opens a turn again.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "prompt": "and now a test"}),
        );
        event(&s, &reg, sub("PostToolUse"));
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Working);
        assert_eq!(reg.running_names().len(), 1);
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Behaviour 18 (v2.1): after Stop the session is no running work any more, its turn is
    /// closed with what it changed, and Claude Code's next event sets the state again.
    #[test]
    fn stop_ends_the_working_state_and_closes_the_turn() {
        let d = dir("interrupt");
        let root = d.join("project");
        let reg = Registry::new(&root);
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        // Stop before any prompt changes nothing.
        event(&s, &reg, json!({"hook_event_name": "SessionStart"}));
        reg.interrupted(&s.id);
        assert_eq!(
            reg.snapshot(&s.id).unwrap().detail,
            "waits for your first prompt"
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "prompt": "write notes"}),
        );
        std::fs::write(root.join("notes.txt"), "half done\n").unwrap();
        assert_eq!(reg.running_names().len(), 1);
        reg.interrupted(&s.id);
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::WaitingForInput);
        assert_eq!(snap.detail, "interrupted; waits for your next prompt");
        assert!(!snap.running());
        assert!(reg.running_names().is_empty(), "quitting names no agent");
        assert!(
            reg.output(&s.id)
                .iter()
                .any(|e| e.kind == "turn" && e.text == "Turn 1 interrupted, 1 file(s) changed")
        );
        // The interrupted turn can be undone.
        assert_eq!(reg.undo_turn(&s.id, 1).unwrap(), ["notes.txt"]);
        assert!(!root.join("notes.txt").exists());
        // Claude Code goes on (Stop did not reach it): its next event counts.
        event(&s, &reg, json!({"hook_event_name": "PreToolUse"}));
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Working);
        // A waiting approval is interrupted the same way.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "permission_prompt",
                   "message": "Claude needs your permission to use Bash"}),
        );
        reg.interrupted(&s.id);
        assert_eq!(
            reg.snapshot(&s.id).unwrap().state,
            AgentState::WaitingForInput
        );
        // An ended session stays ended.
        event(&s, &reg, json!({"hook_event_name": "SessionEnd"}));
        reg.interrupted(&s.id);
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Done);
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// `SPEC-0357` v4.1 AK-19 (hand test 220, IMP-0588): `Stop` always ends Working, also
    /// without any `agent_id` field; a `PostToolUse` read after `Stop` does not bring Working
    /// back; a missing `Stop` is ended by Claude Code's `idle_prompt`, after which a background
    /// agent's events no longer count as the turn's work.
    #[test]
    fn stop_and_idle_prompt_always_end_working() {
        let d = dir("stop-always");
        let reg = Registry::new(&d.join("project"));
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        let state = |reg: &Registry| reg.snapshot(&s.id).unwrap().state;
        event(&s, &reg, json!({"hook_event_name": "SessionStart"}));
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "prompt": "write hello.txt"}),
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PreToolUse", "tool_name": "Write"}),
        );
        assert_eq!(state(&reg), AgentState::Working);
        // Stop without agent_id, last message or any other field.
        event(&s, &reg, json!({"hook_event_name": "Stop"}));
        assert_eq!(state(&reg), AgentState::Idle);
        assert!(reg.running_names().is_empty());
        // A late PostToolUse of the ended turn.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PostToolUse", "tool_name": "Write"}),
        );
        assert_eq!(state(&reg), AgentState::Idle);
        assert!(reg.running_names().is_empty(), "quitting names no agent");
        // The next turn, whose Stop never arrives: idle_prompt ends it.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "UserPromptSubmit", "prompt": "and a test"}),
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PostToolUse", "tool_name": "Write"}),
        );
        assert_eq!(state(&reg), AgentState::Working);
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "idle_prompt",
                   "message": "Claude is waiting for your input"}),
        );
        let snap = reg.snapshot(&s.id).unwrap();
        assert_eq!(snap.state, AgentState::WaitingForInput);
        assert!(!snap.running());
        assert!(
            reg.output(&s.id)
                .iter()
                .any(|e| e.kind == "turn" && e.text.starts_with("Turn 2 ended")),
            "the turn is closed with what it changed"
        );
        // A background agent going on afterwards keeps it out of Working.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PostToolUse", "agent_id": "a1", "agent_type": "general-purpose"}),
        );
        assert_eq!(state(&reg), AgentState::Idle);
        assert!(reg.running_names().is_empty());
        // The late Stop changes nothing more than Idle.
        event(&s, &reg, json!({"hook_event_name": "Stop"}));
        assert_eq!(state(&reg), AgentState::Idle);
        // An idle_prompt after the turn makes it Needs input, never Working.
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "idle_prompt",
                   "message": "Claude is waiting for your input"}),
        );
        assert_eq!(state(&reg), AgentState::WaitingForInput);
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A transcript line of Claude Code: `kind` with `content`.
    fn line(kind: &str, content: Value) -> String {
        json!({"type": kind, "message": {"role": kind, "content": content}}).to_string()
    }

    fn result(tool: &str, error: bool) -> String {
        line(
            "user",
            json!([{"type": "tool_result", "tool_use_id": tool, "is_error": error,
                    "content": "The user doesn't want to proceed with this tool use."}]),
        )
    }

    fn refused_note() -> String {
        line("user", json!([{"type": "text", "text": REFUSED}]))
    }

    /// v5.2 (hand test 221 finding e): the transcript tells a refusal from a tool that ran, and
    /// a failed result without what follows it waits.
    #[test]
    fn the_transcript_tells_a_refusal_from_a_tool_that_ran() {
        let asked = line(
            "assistant",
            json!([{"type": "tool_use", "id": "toolu_1", "name": "Bash"}]),
        );
        let refused = [asked.clone(), result("toolu_1", true), refused_note()].join("\n");
        assert_eq!(answer(&refused, "toolu_1"), Some(Answer::Refused));
        assert_eq!(answer(&refused, "toolu_2"), None, "another request");
        let ran = [asked.clone(), result("toolu_1", false)].join("\n");
        assert_eq!(answer(&ran, "toolu_1"), Some(Answer::Ran));
        let failed = [asked.clone(), result("toolu_1", true)].join("\n");
        assert_eq!(answer(&failed, "toolu_1"), None, "the note may follow");
        let went_on = [
            failed,
            line("assistant", json!([{"type": "text", "text": "It failed."}])),
        ]
        .join("\n");
        assert_eq!(answer(&went_on, "toolu_1"), Some(Answer::Ran));
        assert_eq!(answer(&format!("not json\n{asked}"), "toolu_1"), None);
    }

    /// v5.3 (hand test 221 recheck): Claude Code writes an attachment of more than 64 KiB, and
    /// more lines, between the request's result and its note of a refusal; the answer is still
    /// read, a line too long to parse is skipped, and nothing before the request is read.
    #[test]
    fn a_refusal_is_read_past_a_large_attachment() {
        let d = dir("large-attachment");
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("s.jsonl");
        let asked = line(
            "assistant",
            json!([{"type": "tool_use", "id": "toolu_1", "name": "Bash"}]),
        );
        let attachment =
            json!({"type": "attachment", "attachment": "a".repeat(133 * 1024)}).to_string();
        let blob = json!({"type": "api-request-blob", "blob": "b".repeat(TRANSCRIPT_LINE + 10)})
            .to_string();
        let small = |kind: &str| json!({"type": kind}).to_string();
        // An older result of the same id before the request must not be read.
        let mut lines = vec![result("toolu_1", false), asked, result("toolu_1", true)];
        lines.extend([attachment, blob.clone(), refused_note()]);
        for kind in ["last-prompt", "mode", "permission-mode", "tools-used"] {
            lines.push(small(kind));
        }
        lines.push(blob);
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        assert!(std::fs::metadata(&file).unwrap().len() > 2 * TRANSCRIPT_LINE as u64);
        let read = since_request(&file, "toolu_1");
        assert_eq!(answer(&read, "toolu_1"), Some(Answer::Refused));
        assert_eq!(
            read.lines().next(),
            Some(lines[1].as_str()),
            "starts at the request"
        );
        assert!(
            !read.contains("api-request-blob"),
            "a line too long is skipped"
        );
        assert_eq!(read.lines().count(), 8, "{read:.300}");
        // A line without its end yet, at the end of the file, is no entry.
        std::fs::write(&file, format!("{}\n{}\n{{\"type\":", lines[1], lines[2])).unwrap();
        let read = since_request(&file, "toolu_1");
        assert_eq!(answer(&read, "toolu_1"), None, "the note may follow");
        assert_eq!(since_request(&d.join("missing.jsonl"), "toolu_1"), "");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// v5.2 (hand test 221 finding e): a request refused in the terminal leaves Needs approval,
    /// and the turn is closed as declined; a transcript outside Claude Code's folder is never
    /// read.
    #[test]
    fn a_request_refused_in_the_terminal_leaves_needs_approval() {
        let d = dir("refused");
        let mut reg = Registry::new(&d.join("project"));
        reg.transcripts = d.join("claude/projects");
        std::fs::create_dir_all(reg.transcripts.join("p")).unwrap();
        let transcript = reg.transcripts.join("p/s.jsonl");
        let outside = d.join("s.jsonl");
        for (file, expected) in [
            (&outside, AgentState::WaitingForApproval),
            (&transcript, AgentState::Idle),
        ] {
            std::fs::write(file, "").unwrap();
            let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
            let path = file.display().to_string();
            event(
                &s,
                &reg,
                json!({"hook_event_name": "UserPromptSubmit", "prompt": "mkdir x",
                       "transcript_path": path}),
            );
            event(
                &s,
                &reg,
                json!({"hook_event_name": "PreToolUse", "tool_use_id": "toolu_1"}),
            );
            event(
                &s,
                &reg,
                json!({"hook_event_name": "Notification", "notification_type": "permission_prompt",
                       "message": "Claude needs your permission"}),
            );
            assert_eq!(
                reg.snapshot(&s.id).unwrap().state,
                AgentState::WaitingForApproval
            );
            // v5.3: an attachment of more than 64 KiB between the result and the note.
            let attachment =
                json!({"type": "attachment", "attachment": "a".repeat(133 * 1024)}).to_string();
            std::fs::write(
                file,
                format!(
                    "{}\n{}\n{attachment}\n{}\n",
                    line(
                        "assistant",
                        json!([{"type": "tool_use", "id": "toolu_1", "name": "Bash"}])
                    ),
                    result("toolu_1", true),
                    refused_note()
                ),
            )
            .unwrap();
            reg.poll(0);
            let snap = reg.snapshot(&s.id).unwrap();
            assert_eq!(snap.state, expected, "{}: {snap:?}", file.display());
            if expected == AgentState::Idle {
                assert_eq!(
                    snap.detail,
                    "you declined Claude Code's request; waits for your next prompt"
                );
                let entries = reg.output(&s.id);
                assert!(
                    entries
                        .iter()
                        .any(|e| e.text.starts_with("Turn 1 declined")),
                    "{entries:?}"
                );
            }
        }
        // Refused before Claude Code's `permission_prompt` came: the same.
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        let path = transcript.display().to_string();
        std::fs::write(&transcript, "").unwrap();
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PreToolUse", "tool_use_id": "toolu_5",
                   "transcript_path": path}),
        );
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Working);
        std::fs::write(
            &transcript,
            format!("{}\n{}\n", result("toolu_5", true), refused_note()),
        )
        .unwrap();
        reg.poll(0);
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Idle);
        // Allowed: the result without the note makes it Working until the next event.
        let s = reg.start(&d.join("settings"), Mode::Manual, None).unwrap();
        let path = transcript.display().to_string();
        event(
            &s,
            &reg,
            json!({"hook_event_name": "PreToolUse", "tool_use_id": "toolu_9",
                   "transcript_path": path}),
        );
        event(
            &s,
            &reg,
            json!({"hook_event_name": "Notification", "notification_type": "permission_prompt"}),
        );
        std::fs::write(&transcript, format!("{}\n", result("toolu_9", false))).unwrap();
        reg.poll(0);
        assert_eq!(reg.snapshot(&s.id).unwrap().state, AgentState::Working);
        reg.remove_files();
        std::fs::remove_dir_all(&d).unwrap();
    }
}
