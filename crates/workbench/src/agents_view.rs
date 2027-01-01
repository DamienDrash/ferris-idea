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

use ferris_idea_i18n::{protected, t};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_core::agent_detect::{self, Found};
use ferris_idea_core::agent_host::{
    self as host, AgentHost, AgentSnapshot, AgentState, Choice, LoadedHostConfig, OutputEntry,
};
use ferris_idea_core::terminal_agents::{self as terms, Mode, Registry};
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, KeyDownEvent, Stateful, Window, div,
    prelude::*, px,
};

use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::workbench_view::c;

#[path = "agents_claude_token.rs"]
mod claude_token_card;
mod confined;

pub mod agents_text;
mod pickers;
pub use pickers::{MODEL_NOT_CHOSEN, agent_settings_file};
mod sections;

pub use agents_text::{
    Readable, clean, full_text, plan_model_error, readable, record_words, safe_start_mode,
};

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
    /// Type `claude setup-token` into a private terminal tab (`SPEC-0368` behaviour 12a).
    OpenTokenTerminal,
    /// Close the private terminal tabs, which still show the token (behaviour 12a).
    CloseTokenTerminal,
}

/// What runs and would end with Ferris IDEA, for the question on quitting (`SPEC-0357` v2
/// behaviour 22): [`working_agents`], and Claude Code sessions working on a turn.
pub fn running_agents(root: &Path, terminals: &Registry) -> Vec<String> {
    let mut out = working_agents(root);
    out.extend(terminals.running_names());
    out
}

/// The hosted agents that are Working or Need approval: they can go on without the window
/// (`SPEC-0393` behaviours 3 and 5).
pub fn working_agents(root: &Path) -> Vec<String> {
    host::shared(root)
        .list()
        .into_iter()
        .filter(|s| {
            !s.exited
                && matches!(
                    s.state,
                    AgentState::Working | AgentState::WaitingForApproval
                )
        })
        .map(|s| hosted_words(&s.id, s.state))
        .collect()
}

/// An agent as the questions before closing and quitting name it.
pub(crate) fn hosted_words(id: &str, state: AgentState) -> String {
    match state {
        AgentState::Working => protected!("b2-agents-running-working", id = id).into(),
        AgentState::WaitingForApproval => protected!("b2-agents-running-approval", id = id).into(),
        other => protected!(
            "b2-agents-running-other",
            id = id,
            state = state_words(other)
        )
        .into(),
    }
}

/// [`working_agents`] of the project at `root`, each with the project's name.
pub(crate) fn named_with_project(root: &Path) -> Vec<String> {
    let project = crate::close_model::project_name(root);
    let agents = working_agents(root).into_iter();
    agents.map(|name| format!("{project}: {name}")).collect()
}

/// The label of the Claude Code ACP adapter by the Claude plan mode (v2 behaviour 23).
pub fn claude_acp_label(plan: ferris_idea_core::ClaudePlanMode) -> String {
    match plan {
        ferris_idea_core::ClaudePlanMode::Chat => {
            String::from(protected!("b2-agents-asks-plan-chat"))
        }
        ferris_idea_core::ClaudePlanMode::Terminal => {
            String::from(protected!("b2-agents-asks-plan-key"))
        }
    }
}

/// Whether a found or configured agent is the Claude Code ACP adapter.
pub(crate) fn is_claude_acp(command: &Path) -> bool {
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
            // not-shown: no view draws it
            Self::Approval => "Needs your approval",
            // not-shown: no view draws it
            Self::SignIn => "Sign in to continue",
            // not-shown: no view draws it
            Self::Answer => "The agent waits for your answer",
            // not-shown: no view draws it
            Self::Terminal => "Answer Claude Code in its terminal",
        }
    }

    /// Where the badge goes, in words.
    pub fn target(self) -> &'static str {
        match self {
            // not-shown: no view draws it
            Self::Approval => "the approval",
            // not-shown: no view draws it
            Self::SignIn => "the sign-in",
            // not-shown: no view draws it
            Self::Answer => "the task field",
            // not-shown: no view draws it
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
    /// The note that refused one more plan session: it has **Show** beside it while it stands
    /// (`SPEC-0368` behaviour 32).
    plan_limit: Option<String>,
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
    /// Why the mode without questions just chosen cannot be switched to (`SPEC-0368` v2.11
    /// behaviour 19a), shown in the list in place of the confirmation.
    refused_mode: Option<String>,
    mode_keys: pickers::PickerKeys,
    model_keys: pickers::PickerKeys,
    /// The stops of the start card's Mode and Start (`SPEC-0363` v1.14 behaviour 57).
    card_keys: [FocusHandle; 2],
    /// The Claude Agent sessions started without the edit right, and whether they ask about each
    /// edit or have no tool to change files (`SPEC-0368` behaviour 19a).
    without_edit_right: std::collections::HashMap<String, bool>,
    /// A plan session waiting for the configuration question.
    claude_question: Option<ClaudeQuestion>,
    /// The plan sessions started with Ferris IDEA's tools only, by id: a restart keeps that.
    plan_chats: std::collections::HashSet<String>,
    /// The card that assigns the Claude Agent's sign-in token (`SPEC-0368` v2.4 behaviour 39a).
    token_card: Option<claude_token_card::TokenCard>,
    /// The sheet opened a private terminal tab for the token (`SPEC-0368` behaviour 12a).
    token_tab_open: bool,
    /// The Connect sheet is drawn over Settings, not in this window (the project owner, 2026-12-14).
    token_sheet_over_settings: bool,
    /// The screens of the confined terminals started here (`SPEC-0357` v5.9 behaviour 35).
    confined: confined::Screens,
    _poll: gpui::Task<()>,
}

impl EventEmitter<AgentsEvent> for AgentsView {}

/// Debug builds only: the program run in place of `ferris-idea claude-acp` (window tests have no
/// `ferris-idea` binary); its arguments follow the given ones.
#[cfg(debug_assertions)]
static CLAUDE_ACP_PROGRAM: std::sync::OnceLock<(PathBuf, Vec<String>)> = std::sync::OnceLock::new();

/// Debug builds only: runs `program` with `args` before the `claude-acp` arguments for plan
/// sessions of this process (the first call wins).
#[cfg(debug_assertions)]
pub fn use_claude_acp_program(program: PathBuf, args: Vec<String>) {
    let _ = CLAUDE_ACP_PROGRAM.set((program, args));
}

/// A Claude plan session waiting for the configuration question (`SPEC-0368` behaviour 23).
struct ClaudeQuestion {
    program: PathBuf,
    chat: bool,
    safe: bool,
    mine: ferris_idea_ai::claude_config::Found,
    project: ferris_idea_ai::claude_config::Found,
    /// The assigned vault entry's handle and value for this start (`SPEC-0368` v2.4 behaviour
    /// 39a); wiped when the question is dropped.
    token: Option<(String, crate::claude_token::Secret)>,
    /// Agents have no right to change files here, so only Run without it lets Claude change them,
    /// asking each time (`SPEC-0368` v2.10 behaviour 19a).
    asks_edits: bool,
    /// The answers' focus handles by choice, in Tab order; empty until the card is first drawn.
    keys: Vec<(usize, gpui::FocusHandle)>,
}

/// The agent id of plan sessions in the host (`SPEC-0368`; `ai_sessions` kind `claude_plan`).
pub const CLAUDE_PLAN_AGENT: &str = "claude-plan";

/// A Claude Agent's session folder, created private (0700) because it is a sandbox root.
fn private_folder(folder: &Path) -> Result<(), String> {
    ferris_idea_core::private_fs::create_dir_all(folder)
        .map_err(|e| t!("b2-agents-session-folder", why = e.to_string()))
}

pub(crate) fn state_words(s: AgentState) -> String {
    match s {
        AgentState::Working => t!("b2-agents-working"),
        AgentState::WaitingForApproval => t!("b2-agents-needs-approval"),
        AgentState::WaitingForInput => t!("b2-agents-needs-input"),
        AgentState::Idle => t!("b2-agents-idle"),
        AgentState::Done => t!("b2-agents-done"),
        AgentState::Failed => t!("b2-agents-failed"),
        AgentState::Unknown => t!("b2-agents-unknown"),
    }
}

/// Agent text as it may be shown: terminal control codes taken out, then secrets masked
/// (behaviour 6, v4.1 behaviour 29).
pub(crate) fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(&clean(text)).0
}

/// A block of text that wraps within the width it is given and never draws outside its own box
/// (v4.1 behaviour 34).
pub(crate) fn text_block(text: impl Into<gpui::SharedString>) -> Div {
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
            plan_limit: None,
            seen: Vec::new(),
            context: Vec::new(),
            mode_checked: HashSet::new(),
            model_help: false,
            picker: None,
            confirm_mode: None,
            refused_mode: None,
            mode_keys: pickers::PickerKeys::new(cx),
            model_keys: pickers::PickerKeys::new(cx),
            card_keys: [cx.focus_handle(), cx.focus_handle()],
            without_edit_right: Default::default(),
            claude_question: None,
            plan_chats: Default::default(),
            token_card: None,
            token_tab_open: false,
            token_sheet_over_settings: false,
            confined: confined::Screens::default(),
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
                problem: Some(t!("b2-agents-no-settings")),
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
        let shown = self.read_confined();
        if shown && now == self.seen {
            cx.notify();
        }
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
                Ok(()) => t!(
                    "b2-agents-started-in-mode",
                    id = s.id.as_str(),
                    mode = name.as_str()
                ),
                Err(e) => t!(
                    "b2-agents-mode-switch-failed",
                    id = s.id.as_str(),
                    mode = name.as_str(),
                    why = e.to_string()
                ),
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
            self.note = Some(t!("b2-agents-no-model-name", model = model.as_str()));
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
            Err(e) => self.note = Some(t!("b2-agents-claude-code-failed", why = e.to_string())),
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
                (s.id.clone(), s.title.clone(), state_words(s.state), mode)
            })
            .collect()
    }

    fn selected_snapshot(&self) -> Option<AgentSnapshot> {
        self.selected
            .as_ref()
            .and_then(|id| self.host.snapshot(id).ok())
    }

    /// Starts the agent of session `id` again (`SPEC-0363` behaviour 33). The Claude Agent is no
    /// entry of `agent-host.toml`: it starts as from the + menu, with the tools it had.
    pub fn restart(&mut self, id: &str, agent: &str, cx: &mut Context<Self>) {
        if agent == CLAUDE_PLAN_AGENT {
            self.start_claude_plan(self.plan_chats.contains(id), cx);
        } else {
            self.start(agent, cx);
        }
    }

    /// Starts configured agent `agent` (behaviour 2).
    pub fn start(&mut self, agent: &str, cx: &mut Context<Self>) {
        self.reload();
        if let Some(p) = &self.config.problem {
            self.note = Some(t!("b2-agents-nothing-starts", why = p.to_string()));
            cx.notify();
            return;
        }
        let Some(def) = self.config.config.get(agent).cloned() else {
            self.note = Some(t!("b2-agents-not-configured", agent = agent));
            cx.notify();
            return;
        };
        let started = host::plan(&def, &self.root, |n| std::env::var_os(n))
            .and_then(|plan| host::with_ide_tools(plan, &def, &self.config.config))
            .and_then(|mut plan| {
                // SPEC-0348 v5.7 behaviour 45: the project's rules and skills with the first
                // prompt, unless switched off for this agent or the project is not trusted.
                plan.shared_config = Some(ferris_idea_ai::agent_config::for_hosted_agent(
                    &self.root,
                    self.config.config.passes_shared_config(&def.id),
                    ferris_idea_core::trust::allows_project_code(&self.root),
                ));
                self.host.start(&def, plan, self.config.config.max_agents)
            });
        match started {
            Ok(id) => {
                self.note = None;
                self.select(&id, cx);
                cx.emit(AgentsEvent::Started(id.clone()));
            }
            Err(e) => {
                self.note = Some(t!(
                    "b2-agents-start-failed",
                    agent = def.id.as_str(),
                    why = e.to_string()
                ))
            }
        }
        cx.notify();
    }

    /// The name and the record in words of configured agent `agent` (`SPEC-0348` v9.3
    /// behaviour 59).
    pub fn described(&self, agent: &str) -> Option<(String, String)> {
        let d = self.config.config.get(agent)?;
        Some((
            d.name.clone().unwrap_or_else(|| d.id.clone()),
            record_words(d),
        ))
    }

    /// Whether configured agent `agent` is a headless CLI (`SPEC-0348` v9 behaviour 55).
    pub fn is_headless(&self, agent: &str) -> bool {
        self.config
            .config
            .get(agent)
            .is_some_and(|d| d.adapter.headless.is_some())
    }

    /// Starts the headless CLI `agent` with `text` as its one prompt (`SPEC-0348` v9.3 behaviour
    /// 59): no Ferris IDEA tools, no vault values, no shared configuration (behaviour 58). Whether
    /// it started; an empty `text` starts nothing.
    pub fn start_headless(&mut self, agent: &str, text: &str, cx: &mut Context<Self>) -> bool {
        self.reload();
        let text = text.trim();
        let started = match (&self.config.problem, self.config.config.get(agent).cloned()) {
            _ if text.is_empty() => return false,
            (Some(p), _) => Err(t!("b2-agents-nothing-starts", why = p.to_string())),
            (None, None) => Err(t!("b2-agents-not-configured", agent = agent)),
            (None, Some(def)) => host::plan(&def, &self.root, |n| std::env::var_os(n))
                .and_then(|plan| {
                    self.host
                        .start_headless(&def, plan, self.config.config.max_agents, text)
                })
                .map_err(|e| {
                    t!(
                        "b2-agents-start-failed",
                        agent = def.id.as_str(),
                        why = e.to_string()
                    )
                }),
        };
        let ok = started.is_ok();
        match started {
            Ok(id) => {
                self.note = None;
                self.select(&id, cx);
                cx.emit(AgentsEvent::Started(id));
            }
            Err(e) => self.note = Some(e),
        }
        cx.notify();
        ok
    }

    /// The settings folder's file beside the grant file with `name` (the same prefix, as tests
    /// name their files).
    fn settings_file(&self, name: &str) -> Option<PathBuf> {
        let f = self.file.as_ref()?;
        let own = f.file_name()?.to_string_lossy().into_owned();
        let prefix = own.strip_suffix(host::HOST_FILE).unwrap_or("");
        Some(f.with_file_name(format!("{prefix}{name}")))
    }

    /// Claude Agent (your plan) (`SPEC-0368` behaviours 5, 14–19, 23, 24, 32): the person's own
    /// Claude Code, found and checked, run by `ferris-idea claude-acp` as an agent of the host, so
    /// the window draws it as every hosted agent. Tools by the rights the person granted agents;
    /// the project's and the person's Claude Code configuration only after the question; an
    /// untrusted project runs with Ferris IDEA's tools only; at most `claude_plan_max_sessions`.
    pub fn start_claude_plan(&mut self, chat: bool, cx: &mut Context<Self>) {
        let ai = crate::appearance::ide_settings(cx).ai;
        let configured = ai.claude_program.clone();
        let max = ai.claude_plan_max_sessions();
        let running: Vec<String> = self
            .host
            .list()
            .into_iter()
            .filter(|a| a.agent == CLAUDE_PLAN_AGENT && !a.state.ended())
            .map(|a| a.id)
            .collect();
        if running.len() >= max {
            self.note = Some(format!(
                "{} {}",
                crate::crate_words::said(
                    &ferris_idea_ai::claude_plan::Reason::SessionLimit(running.len()).sentence(),
                ),
                running.join(", ")
            ));
            self.plan_limit = self.note.clone();
            cx.notify();
            return;
        }
        let safe = !ferris_idea_core::trust::allows_project_code(&self.root);
        let root = self.root.clone();
        let token_source = self.token_source(cx);
        self.note = Some(t!("b2-agents-checking"));
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            use ferris_idea_ai::claude_config::{Level, read};
            let status = ferris_idea_ai::claude_plan::check_now(&configured);
            // The assigned entry's value for this one start (SPEC-0368 v2.4 behaviour 39a).
            let token = token_source.and_then(|(source, handle)| {
                let handle = handle?;
                Some(source.value(&root, &handle).map(|v| (handle, v)))
            });
            (
                status,
                read(Level::Mine, &root),
                read(Level::Project, &root),
                token,
            )
        });
        cx.spawn(async move |this, cx| {
            let (status, mine, project, token) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(r) = status.check.reason() {
                    this.note = Some(format!(
                        "{} {}",
                        crate::crate_words::said(&r.sentence()),
                        crate::crate_words::said(r.fix())
                    ));
                    cx.notify();
                    return;
                }
                // A start without a usable token never reaches the host: the sheet opens and the
                // start continues after Save and Connect (`SPEC-0368` v2.5 behaviour 39a).
                let token = match token {
                    Some(Err(e)) => {
                        this.note = Some(t!("b2-agents-token-error", why = e.to_string()));
                        this.open_claude_token_card_for_start(chat, Some(e), cx);
                        return;
                    }
                    Some(Ok(t)) => Some(t),
                    None => {
                        if host::claude_adapter::TOKEN_REQUIRED && this.token_source(cx).is_some() {
                            this.note = None;
                            this.open_claude_token_card_for_start(chat, None, cx);
                            return;
                        }
                        None
                    }
                };
                let Ok(program) = status.check.program.map(|p| p.path) else {
                    return;
                };
                let answers = this
                    .settings_file(ferris_idea_ai::claude_config::ANSWERS_FILE)
                    .map(|f| ferris_idea_ai::claude_config::Answers::load(&f))
                    .unwrap_or_default();
                let question = ClaudeQuestion {
                    program,
                    chat,
                    safe,
                    mine,
                    project,
                    token,
                    asks_edits: !chat
                        && !safe
                        && !this.agents_may().allows(ferris_idea_core::Grant::Write),
                    keys: Vec::new(),
                };
                match ferris_idea_ai::claude_config::decide(
                    &question.mine,
                    &question.project,
                    &answers,
                    &this.root,
                    safe,
                ) {
                    // A remembered answer that keeps Claude from changing files is asked again:
                    // nothing else leads back to it (v2.10 behaviour 23).
                    Some(use_)
                        if use_ == ferris_idea_ai::claude_session::ConfigUse::Nothing
                            || !question.asks_edits =>
                    {
                        this.launch_claude_plan(&question, use_, cx)
                    }
                    _ => {
                        this.note = None;
                        this.claude_question = Some(question);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// The answer to the configuration question (`SPEC-0368` behaviour 23): 0 Run without it,
    /// 1 Use mine, 2 Use mine and the project's, anything else Cancel. Remembered per level and
    /// contents in the person's settings folder; only the person answers (`Effect::Trust`).
    pub fn answer_claude_question(&mut self, choice: usize, cx: &mut Context<Self>) {
        use ferris_idea_ai::claude_config::{ANSWERS_FILE, Answers, Level};
        use ferris_idea_ai::claude_session::ConfigUse;
        let Some(q) = self.claude_question.take() else {
            return;
        };
        let (mine, project, use_) = match choice {
            0 => (false, false, ConfigUse::Nothing),
            1 => (true, false, ConfigUse::Mine),
            2 => (true, true, ConfigUse::MineAndProject),
            _ => {
                cx.notify();
                return;
            }
        };
        if let Some(file) = self.settings_file(ANSWERS_FILE) {
            let mut answers = Answers::load(&file);
            if !q.mine.entries.is_empty() {
                answers.set(Level::Mine, &self.root, &q.mine, mine);
            }
            if !q.project.entries.is_empty() {
                answers.set(Level::Project, &self.root, &q.project, project);
            }
            if let Err(e) = answers.save(&file) {
                self.note = Some(t!("b2-agents-answer-unsaved", why = e.to_string()));
            }
        }
        self.launch_claude_plan(&q, use_, cx);
    }

    /// The configuration question waiting for the person (tests).
    pub fn claude_question(&self) -> Option<(Vec<String>, Vec<String>)> {
        self.claude_question
            .as_ref()
            .map(|q| (q.mine.entries.clone(), q.project.entries.clone()))
    }

    /// The rights the person granted agents in this project.
    fn agents_may(&self) -> ferris_idea_core::AgentPermissions {
        self.settings_file(ferris_idea_core::GRANT_FILE)
            .map(|f| ferris_idea_core::load_agent_permissions(&f, &self.root))
            .unwrap_or_default()
    }

    fn launch_claude_plan(
        &mut self,
        q: &ClaudeQuestion,
        use_: ferris_idea_ai::claude_session::ConfigUse,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_ai::claude_session::ConfigUse;
        use ferris_idea_core::Grant;
        let grants = self.agents_may();
        let has = |g: Grant| grants.allows(g);
        let mut rights = Vec::new();
        if has(Grant::Write) {
            rights.push("edit");
        }
        if has(Grant::Run) {
            rights.push("run");
        }
        if has(Grant::Http) {
            rights.push("network");
        }
        // Without the edit right every change is asked, where nothing else can allow one (v2.10
        // behaviour 19a); looked at here, outside the sandbox.
        let asks = !q.chat && !q.safe && !has(Grant::Write);
        let no_edits = match (asks, use_) {
            (false, _) => None,
            (true, ConfigUse::Nothing) => ferris_idea_ai::claude_config::managed_settings()
                .then(|| String::from(protected!("b2-agents-asks-no-edits-managed"))),
            (true, _) => Some(String::from(protected!("b2-agents-asks-no-edits-config"))),
        };
        let me = std::env::current_exe().unwrap_or_default();
        let folder = ferris_idea_ai::claude_plan::session_folder();
        let mut args = vec![
            "claude-acp".to_owned(),
            "--program".into(),
            q.program.display().to_string(),
            "--folder".into(),
            folder.display().to_string(),
            "--mode".into(),
            "manual".into(),
            "--tools".into(),
            if q.chat { "chat" } else { "agent" }.into(),
            "--rights".into(),
            rights.join(","),
            "--config".into(),
            match use_ {
                ConfigUse::Nothing => "nothing",
                ConfigUse::Mine => "mine",
                ConfigUse::MineAndProject => "both",
            }
            .into(),
        ];
        if q.safe {
            args.push("--safe".into());
        }
        if asks && no_edits.is_none() {
            args.push("--ask-edits".into());
        }
        #[cfg(debug_assertions)]
        let (me, args) = match CLAUDE_ACP_PROGRAM.get() {
            Some((p, first)) => (p.clone(), first.iter().cloned().chain(args).collect()),
            None => (me, args),
        };
        // Claude Code runs in the process sandbox like every hosted agent (SPEC-0368 S9): its
        // session folder is a sandbox root, so it exists (0700) before the start.
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        // The sign-in token goes to the host as `CLAUDE_CODE_OAUTH_TOKEN`, named by its handle
        // (SPEC-0368 v2.4 behaviour 39a).
        let oauth = host::claude_adapter::OAUTH_TOKEN_VAR;
        let def = host::AgentDef {
            id: CLAUDE_PLAN_AGENT.into(),
            // not-shown: the name of a product
            name: Some("Claude Agent".into()),
            command: me,
            args,
            env: Vec::new(),
            sandbox: ferris_idea_ai::claude_plan::sandbox(&folder, home.as_deref()),
            env_from_vault: q
                .token
                .iter()
                .map(|(handle, _)| (oauth.to_owned(), handle.clone()))
                .collect(),
            worktree: true,
            adapter: Default::default(),
        };
        let max = (crate::appearance::ide_settings(cx)
            .ai
            .claude_plan_max_sessions() as u32)
            + 8;
        let started = private_folder(&folder)
            .and_then(|()| host::plan(&def, &self.root, |n| std::env::var_os(n)))
            .and_then(|mut plan| {
                if let Some((_, value)) = &q.token {
                    plan.vault_env.insert(oauth, value.expose())?;
                }
                // SPEC-0348 v5.7 behaviour 45 for the Claude Agent too (SPEC-0346 v3 behaviour
                // 19): the project's rules and skills with the first prompt, hooks only from a
                // project the person trusted explicitly.
                plan.shared_config = Some(ferris_idea_ai::agent_config::for_hosted_agent(
                    &self.root,
                    self.config.config.passes_shared_config(&def.id),
                    !q.safe,
                ));
                self.host.start(&def, plan, max)
            });
        if started.is_err() {
            let _ = std::fs::remove_dir_all(&folder);
        }
        match started {
            Ok(id) => {
                self.note = if q.safe {
                    Some(String::from(protected!("b2-agents-asks-tools-only")))
                } else {
                    no_edits.clone()
                };
                if q.chat {
                    self.plan_chats.insert(id.clone());
                }
                if !has(Grant::Write) {
                    self.without_edit_right
                        .insert(id.clone(), asks && no_edits.is_none());
                }
                self.select(&id, cx);
                cx.emit(AgentsEvent::Started(id));
            }
            Err(e) => self.note = Some(t!("b2-agents-claude-agent-failed", why = e.to_string())),
        }
        cx.notify();
    }

    /// The configuration question as a card (`SPEC-0368` behaviour 23).
    pub fn claude_question_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let q = self.claude_question.as_mut()?;
        if q.keys.is_empty() {
            let (mine, project) = (q.mine.entries.is_empty(), q.project.entries.is_empty());
            q.keys = (0..4)
                .filter(|n| !(*n == 1 && mine || *n == 2 && project))
                .map(|n| (n, cx.focus_handle().tab_stop(true)))
                .collect();
            // The person started this: the keys go to the default answer (behaviour 23).
            window.focus(&q.keys[0].1, cx);
        }
        let pal = Palette::current();
        let mut card = div()
            .mx_3()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .border_1()
            .border_color(c(pal.separator))
            .rounded(px(4.))
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(String::from(protected!("b2-agents-asks-config")))
                    .test_id("agents-claude-config"),
            )
            .child(String::from(protected!("b2-agents-asks-config-label")));
        // A long configuration (many hooks and plugins) scrolls inside the card: the answers
        // below it and the composer stay in view whatever the person's Claude Code holds.
        let mut list = div()
            .id("agents-claude-config-entries")
            .max_h(px(240.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        for (title, found) in [
            (String::from(protected!("b2-agents-asks-yours")), &q.mine),
            (
                String::from(protected!("b2-agents-asks-project")),
                &q.project,
            ),
        ] {
            if found.entries.is_empty() {
                continue;
            }
            list = list.child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(title));
            for e in &found.entries {
                list = list.child(div().text_xs().text_color(c(pal.ui_muted)).child(e.clone()));
            }
        }
        card = card.child(list);
        if q.asks_edits {
            card = card.child(
                text_block(String::from(protected!("b2-agents-asks-without-edits")))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(String::from(protected!("b2-agents-asks-without-edits")))
                            .test_id("agents-claude-config-edits"),
                    ),
            );
        }
        let mut buttons = div().flex().flex_wrap().gap_2();
        for (n, handle) in q.keys.clone() {
            let label = [
                String::from(protected!("b2-agents-asks-without")),
                String::from(protected!("b2-agents-asks-mine")),
                String::from(protected!("b2-agents-asks-both")),
                String::from(protected!("b2-agents-asks-cancel")),
            ][n]
                .clone();
            let id = format!("agents-claude-config-{n}");
            buttons = buttons.child(
                crate::metrics::button(gpui::SharedString::from(id.clone()), label.clone(), n == 0)
                    .track_focus(&handle)
                    .focus(|s| s.border_color(c(pal.ui_text)))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(label)
                            .test_id(id)
                            .action(AxAction::Click)
                            .effects(&[if n == 1 || n == 2 {
                                Effect::Trust
                            } else {
                                Effect::None
                            }]),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                        // Keys are judged when they go down (`claude_question_key`).
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.answer_claude_question(n, cx)
                        }
                    })),
            );
        }
        Some(card.child(buttons))
    }

    /// A key on the configuration question (`SPEC-0368` behaviour 23): Tab, ⇧Tab, ← and → move
    /// between the answers, Return and Space give the focused one, Escape cancels. A configuration
    /// is never allowed by a key a program sent. Whether the key was taken, and whether it answered.
    pub fn claude_question_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (bool, bool) {
        let Some(q) = &self.claude_question else {
            return (false, false);
        };
        let Some(at) = q.keys.iter().position(|(_, h)| h.is_focused(window)) else {
            return (false, false);
        };
        let k = &event.keystroke;
        if k.modifiers.alt || k.modifiers.control || k.modifiers.platform {
            return (false, false);
        }
        let last = q.keys.len() - 1;
        let step = match k.key.as_str() {
            "tab" if k.modifiers.shift => last,
            "left" => last,
            "tab" | "right" => 1,
            "escape" => {
                self.answer_claude_question(3, cx);
                return (true, true);
            }
            "enter" | "space" => {
                let choice = q.keys[at].0;
                let program = crate::semantics::key_of_a_program();
                let refused = event.is_held || (program && matches!(choice, 1 | 2));
                if !refused {
                    self.answer_claude_question(choice, cx);
                }
                return (true, !refused);
            }
            _ => return (false, false),
        };
        window.focus(&q.keys[(at + step) % q.keys.len()].1, cx);
        cx.notify();
        (true, false)
    }

    /// Adds a found program to `agent-host.toml` (behaviour 3).
    pub fn add(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(file), Some(found)) = (self.file.clone(), self.found.get(index).cloned()) else {
            return;
        };
        self.note = Some(match agent_detect::add(&file, &found) {
            Ok(id) => t!(
                "b2-agents-added",
                name = found.name.as_str(),
                id = id.as_str(),
                file = file.display().to_string()
            ),
            Err(e) => t!(
                "b2-agents-add-failed",
                name = found.name.as_str(),
                why = e.to_string()
            ),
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
            // not-shown: part of the prompt the agent reads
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
            Ok(back) => t!("b2-agents-turn-undone", turn = turn, files = back.len()),
            Err(e) => t!("b2-agents-undo-refused", why = e.to_string()),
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
        if s.agent == CLAUDE_PLAN_AGENT {
            return host::claude_adapter::PLAN_NAME.to_owned();
        }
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
        if self.selected.as_deref() != Some(id) {
            // An open list, its confirmation or its refusal was about the other session.
            self.close_picker();
        }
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
            .map(|s| (s.id, state_words(s.state)))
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

    /// The refusal of one more plan session while it stands (`SPEC-0368` behaviour 32): the AI
    /// Chat window draws it with **Show**, whatever it shows.
    pub(crate) fn plan_limit(&self) -> Option<&str> {
        let refusal = self.plan_limit.as_deref()?;
        (self.note.as_deref() == Some(refusal)).then_some(refusal)
    }

    /// The person went to the running sessions: the refusal goes.
    pub(crate) fn close_plan_limit(&mut self, cx: &mut Context<Self>) {
        if self.plan_limit().is_some() {
            self.note = None;
        }
        self.plan_limit = None;
        cx.notify();
    }

    /// The note this view draws itself.
    fn own_note(&self) -> Option<String> {
        self.note.clone().filter(|_| self.plan_limit().is_none())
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

    /// The stops of Tab on the Claude Code start card: Mode, Model, Start.
    pub(crate) fn card_stops(&self, cx: &App) -> Vec<FocusHandle> {
        let [mode, start] = &self.card_keys;
        vec![mode.clone(), self.model.read(cx).focus(), start.clone()]
    }

    /// The focus is on Start of the `card`, or on an answer that allows a configuration: only the
    /// person's keys press these.
    pub(crate) fn on_person(&self, card: bool, window: &Window) -> bool {
        let allows = |q: &ClaudeQuestion| {
            let on = |(n, h): &(usize, FocusHandle)| matches!(n, 1 | 2) && h.is_focused(window);
            q.keys.iter().any(on)
        };
        card && self.card_keys[1].is_focused(window)
            || self.claude_question.as_ref().is_some_and(allows)
    }

    /// Return or Space on the start card's Mode or Start (`SPEC-0363` v1.14 behaviour 57). Start is
    /// the person's: no key a program sent and no held key presses it. Whether the key was taken.
    pub(crate) fn card_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let at = self.card_keys.iter().position(|h| h.is_focused(window));
        if k.modifiers.modified() || !matches!(k.key.as_str(), "enter" | "space") {
            return false;
        }
        let program =
            crate::semantics::is_synthesized() || gpui::key_origin() == gpui::KeyOrigin::Program;
        match at {
            None => return false,
            Some(_) if event.is_held => {}
            Some(0) => self.next_mode(cx),
            Some(_) if program => {}
            Some(_) => self.start_claude_code(cx),
        }
        true
    }

    /// Mode, Model and Start in terminal of the Claude Code start card (`SPEC-0363` behaviour
    /// 57, `SPEC-0357` v2 behaviours 13, 14).
    pub fn claude_code_row(&self, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let mode = self.mode;
        let words = match mode {
            Mode::Manual => t!("b2-agents-mode-asks"),
            Mode::AcceptEdits => t!("b2-agents-mode-edits"),
            Mode::Plan => t!("b2-agents-mode-plans"),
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
                            "{}{}",
                            t!(
                                "b2-agents-mode-button",
                                words = words.as_str(),
                                mode = mode.words()
                            ),
                            if warn { " ⚠" } else { "" }
                        ),
                    )
                    .when(warn, |b| {
                        b.text_color(c(pal.status_text(crate::palette::Status::Warning)))
                    })
                    .track_focus(&self.card_keys[0])
                    .focus(|b| b.border_color(c(pal.ui_text)))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("b2-agents-mode-for-claude"))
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
                    .child(t!("b2-agents-model"))
                    .child(
                        div()
                            .id("agents-claude-model")
                            .relative()
                            .semantics(
                                Semantics::new(Role::TextInput)
                                    .name(t!("b2-agents-model-for-claude"))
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
                            .child(t!("b2-agents-model-empty")),
                    ),
            )
            .child(
                div().flex().child(
                    crate::metrics::button(
                        "agents-start-claude-code",
                        protected!("b2-agents-start-terminal").to_string(),
                        true,
                    )
                    .track_focus(&self.card_keys[1])
                    .focus(|b| b.border_color(c(pal.ui_text)))
                    .relative()
                    // Claude Code runs there outside the sandbox: only the person starts it
                    // (ADR-0013 rule 4).
                    .semantics(
                        button_node(
                            protected!("b2-agents-start-terminal-spoken").as_str(),
                            "agents-start-claude-code".into(),
                            Effect::Trust,
                        )
                        .reserved(Reserved::Decision),
                    )
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.start_claude_code(cx)),
                    ),
                ),
            )
            .when_some(self.own_note(), |d, n| {
                d.child(text_block(masked(&n)).text_xs().text_color(c(pal.ui_muted)))
            })
    }
}

impl Render for AgentsView {
    /// What the shown agent session asks of the person, between the transcript and the status
    /// line of the conversation (`SPEC-0363` behaviour 1; the request dock of r2 replaces it):
    /// the note, the needs-you block with the approval cards, the options and the newest turn's
    /// changes.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.token_sheet_over_settings
            && let Some(focus) = self.take_claude_token_focus()
        {
            window.focus(&focus, cx);
        }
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
            .when_some(self.claude_question_card(window, cx), |d, card| {
                d.child(card)
            })
            .when(!self.token_sheet_over_settings, |d| {
                d.when_some(self.claude_token_card(cx), |d, card| d.child(card))
            })
            .when_some(self.own_note(), |d, n| {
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
