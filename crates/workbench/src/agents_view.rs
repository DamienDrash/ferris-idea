//! The Agents tab of the AI Chat tool window (`SPEC-0357`, OBS-0121 gaps A7–A11): the agents of
//! `agent-host.toml` with Start, ACP programs found on this computer with Add, the hosted agents
//! with their state and Stop, the selected agent's output, a card for each waiting permission
//! request with the command or the diff of the edit, the files the newest turn changed with Undo,
//! and the prompt field. v2: Claude Code as a terminal agent — started in a terminal tab, followed
//! through its hooks, with the mode it reports, Stop and Undo turn (behaviours 13–24). v4
//! (hand test 220, IMP-0589, IMP-0590): an agent list on top, a collapsed "Add or start an agent"
//! area, the selected agent's card only with a framed block where the person's input is needed,
//! agent text in words instead of raw JSON, and a new session in the agent's mode that asks.
//!
//! Approving is the person's decision (`SPEC-0349` behaviour 7): the Allow buttons carry the
//! effect reserved for the user, so neither the UI driver nor an agent operating the window can
//! press them; there is never an "always allow". Adding a program to the configuration is
//! reserved for the user too.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_core::agent_detect::{self, Found};
use ferris_idea_core::agent_host::{
    self as host, AgentHost, AgentSnapshot, AgentState, Choice, LoadedHostConfig, OutputEntry,
};
use ferris_idea_core::terminal_agents::{self as terms, Mode, Registry};
use gpui::{Context, Div, Entity, EventEmitter, Stateful, Window, div, prelude::*, px};

use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

pub mod agents_text;
mod pickers;
pub use pickers::agent_settings_file;
mod sections;

pub use agents_text::{Readable, clean, full_text, plan_model_error, readable, safe_start_mode};

/// Most diff lines a card shows (behaviour 8).
pub const CARD_LINES: usize = 400;
/// Output entries shown of the selected agent.
const SHOWN_ENTRIES: usize = 200;

/// What the Agents tab asks of the workbench.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsEvent {
    /// Open this workspace file in the editor (behaviour 11).
    OpenFile(PathBuf),
    /// Attach the active file or the selection to the next prompt (`SPEC-0348` v3 behaviour 37).
    AttachContext(ContextKind),
    /// Start Claude Code as a terminal agent (v2 behaviours 13, 14).
    StartClaudeCode {
        /// The mode asked for.
        mode: Mode,
        /// The model asked for, if any.
        model: Option<String>,
    },
    /// Continue this Claude Code session of an earlier run (v3 behaviour 25).
    ResumeClaudeCode(String),
    /// Send Escape to the terminal of this Claude Code session (v2 behaviour 18).
    StopTerminal(String),
    /// Bring the terminal of this Claude Code session to the front (v2 behaviour 18).
    ShowTerminal(String),
    /// A session was started here: the window shows it (`SPEC-0363` behaviour 3).
    Started(String),
}

/// What runs and would end with the window, for the questions on closing and quitting
/// (`SPEC-0357` v2 behaviour 22): hosted agents that are Working or Need approval, and Claude
/// Code sessions working on a turn.
pub fn running_agents(root: &Path, terminals: &Registry) -> Vec<String> {
    let mut out: Vec<String> = host::shared(root)
        .list()
        .into_iter()
        .filter(|s| {
            !s.exited
                && matches!(
                    s.state,
                    AgentState::Working | AgentState::WaitingForApproval
                )
        })
        .map(|s| {
            format!(
                "agent \"{}\" ({})",
                s.id,
                state_words(s.state).to_lowercase()
            )
        })
        .collect();
    out.extend(terminals.running_names());
    out
}

/// The label of the Claude Code ACP adapter by the Claude plan mode (v2 behaviour 23).
pub fn claude_acp_label(plan: ferris_idea_core::ClaudePlanMode) -> &'static str {
    match plan {
        ferris_idea_core::ClaudePlanMode::Chat => "may use your Claude plan, as the chat does",
        ferris_idea_core::ClaudePlanMode::Terminal => {
            "needs your own Anthropic API key — with the plan, use Claude Code (Terminal)"
        }
    }
}

/// Whether a found or configured agent is the Claude Code ACP adapter.
fn is_claude_acp(command: &Path) -> bool {
    command
        .file_name()
        .is_some_and(|n| n.to_string_lossy() == "claude-code-acp")
}

/// What the person attaches to a prompt (`SPEC-0348` v3 behaviour 37).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextKind {
    /// The active editor's file.
    File,
    /// The active editor's selection.
    Selection,
}

/// What an agent needs of the person, and so where its input goes (v4 behaviour 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needed {
    /// Permission requests wait: the cards with their diff.
    Approval,
    /// The session waits for a sign-in: the sign-in choices.
    SignIn,
    /// The agent waits for an answer or a task: the task field.
    Answer,
    /// Claude Code waits in its terminal.
    Terminal,
}

impl Needed {
    /// The name of the needs-you block.
    pub fn heading(self) -> &'static str {
        match self {
            Self::Approval => "Needs your approval",
            Self::SignIn => "Sign in to continue",
            Self::Answer => "The agent waits for your answer",
            Self::Terminal => "Answer Claude Code in its terminal",
        }
    }

    /// Where the badge goes, in words.
    pub fn target(self) -> &'static str {
        match self {
            Self::Approval => "the approval",
            Self::SignIn => "the sign-in",
            Self::Answer => "the task field",
            Self::Terminal => "the terminal",
        }
    }
}

/// Most characters one attachment adds to a prompt (behaviour 37).
pub const CONTEXT_CHARS: usize = 8000;

/// The Agents tab (`SPEC-0357`).
pub struct AgentsView {
    root: PathBuf,
    host: Arc<AgentHost>,
    /// The Claude Code sessions of the window (v2).
    terminals: Arc<Registry>,
    /// Claude Code is installed (v2 behaviour 13).
    claude_found: bool,
    /// The mode for the next Claude Code session.
    mode: Mode,
    /// The model field for the next Claude Code session.
    model: Entity<EditorView>,
    /// The configuration as last read.
    config: LoadedHostConfig,
    /// The configuration file, in the user's settings folder.
    file: Option<PathBuf>,
    /// ACP programs found on this computer.
    found: Vec<Found>,
    /// Where programs are looked for (tests set their own).
    folders: Option<Vec<PathBuf>>,
    /// The hosted agent shown.
    selected: Option<String>,
    /// A note for the person: why something was refused, or what was done.
    note: Option<String>,
    /// What was drawn last, to redraw only when the agents changed.
    seen: Vec<(String, u64, u64, AgentState)>,
    /// Attachments for the next prompt: label and text (behaviour 37).
    context: Vec<(String, String)>,
    /// Hosted agents whose start mode was checked (v4 behaviour 30).
    mode_checked: HashSet<String>,
    /// The explanation why the agent chooses its model is open (v4.1 behaviour 32).
    model_help: bool,
    /// The open Mode or Model list, and the mode without questions waiting for Switch
    /// (`SPEC-0363` behaviours 36–38).
    picker: Option<pickers::Picker>,
    confirm_mode: Option<String>,
    _poll: gpui::Task<()>,
}

impl EventEmitter<AgentsEvent> for AgentsView {}

fn state_words(s: AgentState) -> &'static str {
    match s {
        AgentState::Working => "Working",
        AgentState::WaitingForApproval => "Needs approval",
        AgentState::WaitingForInput => "Needs input",
        AgentState::Idle => "Idle",
        AgentState::Done => "Done",
        AgentState::Failed => "Failed",
        AgentState::Unknown => "Unknown",
    }
}

/// Agent text as it may be shown: terminal control codes taken out, then secrets masked
/// (behaviour 6, v4.1 behaviour 29).
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(&clean(text)).0
}

/// A block of text that wraps within the width it is given and never draws outside its own box
/// (v4.1 behaviour 34).
fn text_block(text: impl Into<gpui::SharedString>) -> Div {
    div()
        .flex_none()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .child(text.into())
}

fn button(id: impl Into<gpui::ElementId>, label: impl Into<gpui::SharedString>) -> Stateful<Div> {
    let p = Palette::current();
    div()
        .id(id)
        .flex_none()
        // A long label wraps inside the button instead of running over its neighbours
        // (v4.1 behaviour 34).
        .min_h(px(20.))
        .max_w_full()
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(c(p.separator))
        .bg(c(p.island))
        .text_xs()
        .text_color(c(p.ui_text))
        .cursor_pointer()
        .hover(|s| s.bg(c(p.tree_hover)))
        .child(label.into())
}

fn button_node(name: &str, test_id: String, effect: Effect) -> Semantics {
    Semantics::new(Role::Button)
        .name(name)
        .test_id(test_id)
        .action(AxAction::Click)
        .effects(&[effect])
}

/// The lines of a proposed edit as a diff: `-` removed, `+` added, ` ` unchanged.
pub fn diff_lines(old: Option<&str>, new: &str) -> Vec<String> {
    let before = old.unwrap_or("");
    let unified = ferris_idea_core::agent_turns::unified_diff("", before, new);
    unified
        .lines()
        .skip(2)
        .filter(|l| !l.starts_with("@@"))
        .map(str::to_owned)
        .collect()
}

impl AgentsView {
    /// The tab of the workspace at `root`, on the host shared with the window's MCP server.
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let host = host::shared(&root);
        let terminals = terms::shared(&root);
        let file = crate::appearance::ide_settings_file(cx)
            .and_then(|f| f.parent().map(|d| d.join(host::HOST_FILE)));
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if this.update(cx, |v, cx| v.poll(cx)).is_err() {
                    break;
                }
            }
        });
        let mut v = Self {
            root,
            host,
            terminals,
            claude_found: false,
            mode: Mode::Manual,
            model: cx.new(EditorView::field),
            config: LoadedHostConfig::default(),
            file,
            found: Vec::new(),
            folders: None,
            selected: None,
            note: None,
            seen: Vec::new(),
            context: Vec::new(),
            mode_checked: HashSet::new(),
            model_help: false,
            picker: None,
            confirm_mode: None,
            _poll: poll,
        };
        v.reload();
        v
    }

    /// Looks for programs in `folders` instead of `PATH` and the usual folders (tests).
    pub fn with_folders(&mut self, folders: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.folders = Some(folders);
        self.reload();
        cx.notify();
    }

    /// Reads the configuration and looks for programs again.
    pub fn reload(&mut self) {
        self.config = match &self.file {
            Some(f) => host::load_host_config(f, &self.root),
            None => LoadedHostConfig {
                problem: Some("no settings folder is known, so no agent is configured".into()),
                ..LoadedHostConfig::default()
            },
        };
        self.found = match &self.folders {
            Some(f) => agent_detect::detect(f, &self.config.config),
            None => agent_detect::detect_here(&self.config.config),
        };
        self.claude_found = ferris_idea_ai::subscription::claude_code_command().is_some();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        self.check_start_modes(cx);
        // The Claude Code events are read by the session registry's poll (`SPEC-0363`).
        let mut now: Vec<(String, u64, u64, AgentState)> = self
            .host
            .list()
            .into_iter()
            .map(|s| (s.id, s.output_seq, s.progress, s.state))
            .collect();
        now.extend(
            self.terminals
                .list()
                .into_iter()
                .map(|s| (s.id, s.output_seq, s.turns, s.state)),
        );
        if now != self.seen {
            self.seen = now;
            if self.selected.is_none() {
                self.selected = self.seen.last().map(|s| s.0.clone());
            }
            cx.notify();
        }
    }

    /// Switches each newly opened session to the agent's mode that asks, once (v4 behaviour 30,
    /// IMP-0590). A mode the person chooses later is never changed back.
    fn check_start_modes(&mut self, cx: &mut Context<Self>) {
        for s in self.host.list() {
            if s.exited || !s.session_ready || self.mode_checked.contains(&s.id) {
                continue;
            }
            self.mode_checked.insert(s.id.clone());
            let Some(mode) = safe_start_mode(&s.modes, s.current_mode.as_deref()) else {
                continue;
            };
            let name = s
                .modes
                .iter()
                .find(|o| o.id == mode)
                .map_or_else(|| mode.clone(), |o| masked(&o.name));
            self.note = Some(match self.host.set_mode(&s.id, &mode) {
                Ok(()) => format!(
                    "{} started in {name}, which asks before changes; choose another under Mode",
                    s.id
                ),
                Err(e) => format!("{} could not be switched to {name}: {e}", s.id),
            });
            cx.notify();
        }
    }

    /// The number of agents that need the person: an approval or input (behaviour 10).
    pub fn needing(&self) -> usize {
        self.host
            .list()
            .iter()
            .filter(|s| {
                matches!(
                    s.state,
                    AgentState::WaitingForApproval | AgentState::WaitingForInput
                ) && !s.exited
            })
            .count()
            + self
                .terminals
                .list()
                .iter()
                .filter(|s| s.needs_person())
                .count()
    }

    /// Whether `id` is a Claude Code session (v2).
    fn is_terminal(&self, id: &str) -> bool {
        self.terminals.has(id)
    }

    /// Cycles the mode for the next Claude Code session (v2 behaviour 13).
    pub fn next_mode(&mut self, cx: &mut Context<Self>) {
        self.mode = self.mode.next();
        cx.notify();
    }

    /// The mode for the next Claude Code session.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Asks the window to start Claude Code as a terminal agent (v2 behaviour 14).
    pub fn start_claude_code(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx).state.buffer.text().trim().to_owned();
        if !model.is_empty() && !terms::valid_model(&model) {
            self.note = Some(format!("`{model}` is no model name"));
            cx.notify();
            return;
        }
        self.note = None;
        cx.emit(AgentsEvent::StartClaudeCode {
            mode: self.mode,
            model: (!model.is_empty()).then_some(model),
        });
        cx.notify();
    }

    /// The window started session `id` (or could not: `Err`).
    pub fn started_claude_code(&mut self, result: Result<String, String>, cx: &mut Context<Self>) {
        match result {
            Ok(id) => {
                self.select(&id, cx);
                cx.emit(AgentsEvent::Started(id));
            }
            Err(e) => self.note = Some(format!("Starting Claude Code failed: {e}")),
        }
        cx.notify();
    }

    /// The sessions of earlier runs offered to continue: Claude Code's id and the title (v3
    /// behaviour 25).
    pub fn resumable_rows(&self) -> Vec<(String, String)> {
        self.terminals
            .resumable()
            .into_iter()
            .map(|r| (r.session, masked(&r.title)))
            .collect()
    }

    /// The Claude Code sessions as rows: id, title, state in words and the mode line (tests).
    pub fn terminal_rows(&self) -> Vec<(String, String, String, String)> {
        self.terminals
            .list()
            .into_iter()
            .map(|s| {
                let (mode, _) = s.mode_line();
                (
                    s.id.clone(),
                    s.title.clone(),
                    state_words(s.state).to_owned(),
                    mode,
                )
            })
            .collect()
    }

    fn selected_snapshot(&self) -> Option<AgentSnapshot> {
        self.selected
            .as_ref()
            .and_then(|id| self.host.snapshot(id).ok())
    }

    /// Starts configured agent `agent` (behaviour 2).
    pub fn start(&mut self, agent: &str, cx: &mut Context<Self>) {
        self.reload();
        if let Some(p) = &self.config.problem {
            self.note = Some(format!("Nothing can be started: {p}"));
            cx.notify();
            return;
        }
        let Some(def) = self.config.config.get(agent).cloned() else {
            self.note = Some(format!("`{agent}` is not in agent-host.toml"));
            cx.notify();
            return;
        };
        let started = host::plan(&def, &self.root, |n| std::env::var_os(n))
            .and_then(|plan| host::with_ide_tools(plan, &def, &self.config.config))
            .and_then(|plan| self.host.start(&def, plan, self.config.config.max_agents));
        match started {
            Ok(id) => {
                self.note = None;
                self.select(&id, cx);
                cx.emit(AgentsEvent::Started(id.clone()));
            }
            Err(e) => self.note = Some(format!("Starting {} failed: {e}", def.id)),
        }
        cx.notify();
    }

    /// Adds a found program to `agent-host.toml` (behaviour 3).
    pub fn add(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(file), Some(found)) = (self.file.clone(), self.found.get(index).cloned()) else {
            return;
        };
        self.note = Some(match agent_detect::add(&file, &found) {
            Ok(id) => format!("Added {} as `{id}` to {}", found.name, file.display()),
            Err(e) => format!("Adding {} failed: {e}", found.name),
        });
        self.reload();
        cx.notify();
    }

    /// Sends `text` from the window's composer to the selected agent with the attachments
    /// (behaviour 7); whether it went.
    pub fn send_text(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.selected.clone().filter(|id| !self.is_terminal(id)) else {
            return false;
        };
        if text.trim().is_empty() {
            return false;
        }
        let mut prompt = text.trim_end().to_owned();
        for (label, body) in &self.context {
            prompt.push_str(&format!("\n\nContext — {label}:\n```\n{body}\n```"));
        }
        let sent = match self.host.prompt(&id, &prompt) {
            Ok(()) => {
                self.note = None;
                self.context.clear();
                true
            }
            Err(e) => {
                self.note = Some(e);
                false
            }
        };
        cx.notify();
        sent
    }

    /// Answers request `request` of the selected agent with `option` (behaviours 8, 9).
    pub fn answer(&mut self, request: u64, option: &str, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if let Err(e) = self
            .host
            .respond(&id, request, Choice::Option(option.to_owned()))
        {
            self.note = Some(e);
        }
        cx.notify();
    }

    /// Ends session `id` (Close session, `SPEC-0363` behaviour 4): the hosted agent's program
    /// ends, the host waits for it in the background; Claude Code gets Escape.
    pub fn stop(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.is_terminal(id) {
            cx.emit(AgentsEvent::StopTerminal(id.to_owned()));
            return;
        }
        let host = self.host.clone();
        let id = id.to_owned();
        cx.background_executor()
            .spawn(async move {
                let _ = host.stop(&id);
            })
            .detach();
        cx.notify();
    }

    /// Undoes turn `turn` of the selected agent (behaviour 11).
    pub fn undo(&mut self, turn: u64, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let undone = if self.is_terminal(&id) {
            self.terminals.undo_turn(&id, turn)
        } else {
            self.host.undo_turn(&id, turn)
        };
        self.note = Some(match undone {
            Ok(back) => format!("Turn {turn} undone: {} file(s) put back", back.len()),
            Err(e) => format!("Undo refused: {e}"),
        });
        cx.notify();
    }

    /// The configured command of agent definition `agent` (`SPEC-0363` behaviour 33).
    pub fn command_of(&self, agent: &str) -> Option<String> {
        self.config
            .config
            .get(agent)
            .map(|d| d.command.display().to_string())
    }

    /// The agent configuration file (`agent-host.toml`), if there is one.
    pub fn config_file(&self) -> Option<PathBuf> {
        self.file.clone()
    }

    /// Shows `note` to the person.
    pub fn set_note(&mut self, note: String, cx: &mut Context<Self>) {
        self.note = Some(note);
        cx.notify();
    }

    /// Adds an attachment for the next prompt (behaviour 37): masked, cut at [`CONTEXT_CHARS`].
    pub fn add_context(&mut self, label: String, text: String, cx: &mut Context<Self>) {
        let mut body = masked(&text);
        if body.chars().count() > CONTEXT_CHARS {
            body = body.chars().take(CONTEXT_CHARS).collect::<String>() + "\n… (cut)";
        }
        self.context.retain(|(l, _)| *l != label);
        self.context.push((label, body));
        cx.notify();
    }

    /// Removes attachment `i`.
    pub fn remove_context(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.context.len() {
            self.context.remove(i);
        }
        cx.notify();
    }

    /// Takes the attachments for a queued message (`SPEC-0363` behaviour 49).
    pub fn take_context(&mut self, cx: &mut Context<Self>) -> Vec<(String, String)> {
        cx.notify();
        std::mem::take(&mut self.context)
    }

    /// The attachments' labels (tests).
    pub fn context_labels(&self) -> Vec<String> {
        self.context.iter().map(|(l, _)| l.clone()).collect()
    }

    /// Signs the selected agent in through its method `method` (behaviour 34).
    pub fn sign_in(&mut self, method: &str, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone()
            && let Err(e) = self.host.sign_in(&id, method)
        {
            self.note = Some(e);
        }
        cx.notify();
    }

    /// The name of the agent `s` was started from, as configured (v4.1 behaviour 32).
    fn agent_name(&self, s: &AgentSnapshot) -> String {
        self.config
            .config
            .agent
            .iter()
            .find(|a| a.id == s.agent)
            .and_then(|a| a.name.clone())
            .map_or_else(|| s.agent.clone(), |n| masked(&n))
    }

    /// The model the agent said the person's plan does not include, from its state or its
    /// newest output (v4.1 behaviour 33).
    fn plan_model_problem(&self, s: &AgentSnapshot) -> Option<String> {
        let since = s.output_seq.saturating_sub(SHOWN_ENTRIES as u64);
        let entries = self
            .host
            .read(&s.id, since, SHOWN_ENTRIES)
            .map(|(_, e, _)| e)
            .unwrap_or_default();
        std::iter::once(s.detail.as_str())
            .chain(entries.iter().rev().map(|e| e.text.as_str()))
            .find_map(plan_model_error)
            .map(|m| masked(&m))
    }

    /// Selects hosted agent `id`.
    pub fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected = Some(id.to_owned());
        cx.notify();
    }

    /// What agent `id` needs of the person, if anything (v4 behaviour 27).
    pub fn needed_of(&self, id: &str) -> Option<Needed> {
        if self.is_terminal(id) {
            return self
                .terminals
                .snapshot(id)
                .filter(|s| s.needs_person())
                .map(|_| Needed::Terminal);
        }
        let s = self.host.snapshot(id).ok()?;
        if s.exited {
            None
        } else if !s.pending_approvals.is_empty() {
            Some(Needed::Approval)
        } else if s.needs_sign_in && !s.auth_methods.is_empty() {
            Some(Needed::SignIn)
        } else if s.state == AgentState::WaitingForInput {
            Some(Needed::Answer)
        } else {
            None
        }
    }

    /// What the selected agent needs of the person (tests).
    pub fn needed(&self) -> Option<Needed> {
        self.selected.as_deref().and_then(|id| self.needed_of(id))
    }

    /// The selected agent's id.
    pub fn selected(&self) -> Option<String> {
        self.selected.clone()
    }

    /// The selected agent's output as drawn, `kind: text` (tests, MCP state).
    pub fn texts(&self) -> Vec<String> {
        self.entries()
            .iter()
            .map(|e| format!("{}: {}", e.kind, masked(&e.text)))
            .collect()
    }

    /// The hosted agents as rows: id and state in words.
    pub fn rows(&self) -> Vec<(String, String)> {
        self.host
            .list()
            .into_iter()
            .map(|s| (s.id, state_words(s.state).to_owned()))
            .collect()
    }

    /// The names of the programs offered under Found on this computer.
    pub fn found(&self) -> Vec<(String, bool)> {
        self.found
            .iter()
            .map(|f| (f.name.clone(), f.configured))
            .collect()
    }

    /// The configured agents for the + menu: id and name (`SPEC-0363` behaviour 3).
    pub fn configured(&self, plan: ferris_idea_core::ClaudePlanMode) -> Vec<(String, String)> {
        self.config
            .config
            .agent
            .iter()
            .map(|a| {
                let name = a.name.clone().unwrap_or_else(|| a.id.clone());
                // The Claude ACP adapter and the Claude plan (v2 behaviour 23).
                let name = if is_claude_acp(&a.command) {
                    format!("{name} — {}", claude_acp_label(plan))
                } else {
                    name
                };
                (a.id.clone(), name)
            })
            .collect()
    }

    /// The names of the configured agents by id, for the session registry.
    pub fn names(&self) -> std::collections::HashMap<String, String> {
        self.config
            .config
            .agent
            .iter()
            .map(|a| (a.id.clone(), a.name.clone().unwrap_or_else(|| a.id.clone())))
            .collect()
    }

    /// Why nothing can be started, if so.
    pub fn config_problem(&self) -> Option<String> {
        self.config.problem.clone()
    }

    /// Whether Claude Code is installed (v2 behaviour 13).
    pub fn claude_found(&self) -> bool {
        self.claude_found
    }

    /// The programs found and not configured yet.
    pub fn found_new(&self) -> usize {
        self.found.iter().filter(|f| !f.configured).count()
    }

    /// The note shown to the person.
    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn entries(&self) -> Vec<OutputEntry> {
        self.selected
            .as_deref()
            .map_or_else(Vec::new, |id| self.entries_of(id))
    }

    /// The newest output entries of session `id`, oldest first (`SPEC-0363` behaviour 40).
    pub fn entries_of(&self, id: &str) -> Vec<OutputEntry> {
        if self.is_terminal(id) {
            return self
                .terminals
                .output(id)
                .into_iter()
                .enumerate()
                .map(|(i, e)| OutputEntry {
                    seq: i as u64,
                    time: 0,
                    kind: e.kind,
                    text: e.text,
                    tool: None,
                })
                .collect();
        }
        let Ok((s, _, _)) = self.host.read(id, 0, 0) else {
            return Vec::new();
        };
        let since = s.output_seq.saturating_sub(SHOWN_ENTRIES as u64);
        self.host
            .read(id, since, SHOWN_ENTRIES)
            .map(|(_, e, _)| e)
            .unwrap_or_default()
    }

    /// Mode, Model and Start in terminal of the Claude Code start card (`SPEC-0363` behaviour
    /// 57, `SPEC-0357` v2 behaviours 13, 14).
    pub fn claude_code_row(&self, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let mode = self.mode;
        let words = match mode {
            Mode::Manual => "Asks before changes",
            Mode::AcceptEdits => "Edits without asking",
            Mode::Plan => "Plans only",
        };
        let warn = mode == Mode::AcceptEdits;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().flex().child(
                    button(
                        "agents-claude-mode",
                        format!(
                            "Mode: {words} ({}){}",
                            mode.words(),
                            if warn { " ⚠" } else { "" }
                        ),
                    )
                    .when(warn, |b| {
                        b.text_color(c(pal.status_text(crate::palette::Status::Warning)))
                    })
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name("Mode for Claude Code")
                            .value(mode.words())
                            .test_id("agents-claude-mode")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.next_mode(cx))),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child("Model")
                    .child(
                        div()
                            .id("agents-claude-model")
                            .relative()
                            .semantics(
                                Semantics::new(Role::TextInput)
                                    .name("Model for Claude Code (empty: its default)")
                                    .test_id("agents-claude-model"),
                            )
                            .w(px(140.))
                            .h(px(20.))
                            .px_1()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(c(pal.separator))
                            .child(self.model.clone()),
                    )
                    .child(
                        div()
                            .text_color(c(pal.ui_dim))
                            .child("empty: Claude Code's default"),
                    ),
            )
            .child(
                div().flex().child(
                    crate::metrics::button("agents-start-claude-code", "Start in terminal", true)
                        .relative()
                        .semantics(button_node(
                            "Start Claude Code in a terminal",
                            "agents-start-claude-code".into(),
                            Effect::Run,
                        ))
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.start_claude_code(cx)
                        })),
                ),
            )
            .when_some(self.note.clone(), |d, n| {
                d.child(text_block(masked(&n)).text_xs().text_color(c(pal.ui_muted)))
            })
    }
}

impl Render for AgentsView {
    /// What the shown agent session asks of the person, between the transcript and the status
    /// line of the conversation (`SPEC-0363` behaviour 1; the request dock of r2 replaces it):
    /// the note, the needs-you block with the approval cards, the options and the newest turn's
    /// changes.
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::current();
        let snapshot = self.selected_snapshot();
        // The options keep their height above the status line; what the session asks of the
        // person and the newest changes scroll above them, the needs-you block inside itself.
        let asks = div()
            .id("agents-asks")
            .w_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .when_some(self.note.clone(), |d, n| {
                // Agent words in a note are summarised like all agent text (v4.1 behaviour 34).
                let n = readable(&masked(&n)).summary;
                d.child(
                    div().flex_none().w_full().min_w_0().px_3().child(
                        text_block(n.clone())
                            .relative()
                            .semantics(Semantics::new(Role::Status).name(n).test_id("agents-note"))
                            .text_xs()
                            .text_color(c(pal.ui_muted)),
                    ),
                )
            });
        div()
            .id("agents")
            .key_context("Agents")
            .flex_none()
            .w_full()
            .min_w_0()
            .max_h(px(420.))
            .flex()
            .flex_col()
            .gap_1()
            .child(asks)
            .when_some(snapshot, |d, s| {
                d.child(
                    div()
                        .id("agents-options")
                        .flex_none()
                        .w_full()
                        .min_w_0()
                        .px_3()
                        .relative()
                        .semantics(Semantics::new(Role::Group).test_id("agents-options"))
                        .child(self.options_row(&s, cx)),
                )
            })
    }
}

/// Whether `path` lies in `root` (for opening a changed file).
pub fn inside(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0357` v2 AK-9: the Claude ACP adapter's label follows the Claude plan mode.
    #[test]
    fn the_claude_acp_adapter_is_labelled_by_the_claude_plan_mode() {
        assert!(is_claude_acp(Path::new(
            "/opt/homebrew/bin/claude-code-acp"
        )));
        assert!(!is_claude_acp(Path::new("/usr/local/bin/codex-acp")));
        assert!(claude_acp_label(ferris_idea_core::ClaudePlanMode::Chat).contains("Claude plan"));
        let terminal = claude_acp_label(ferris_idea_core::ClaudePlanMode::Terminal);
        assert!(
            terminal.contains("Anthropic API key") && terminal.contains("Claude Code (Terminal)")
        );
    }
}
