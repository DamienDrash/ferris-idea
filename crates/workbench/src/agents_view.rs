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
    PendingPermission,
};
use ferris_idea_core::agent_turns::{ChangeKind, TurnChanges};
use ferris_idea_core::terminal_agents::{self as terms, Mode, Registry};
use gpui::{
    Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, Stateful, Window,
    div, prelude::*, px,
};

use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

pub mod agents_text;
mod sections;

pub use agents_text::{Readable, readable, safe_start_mode, without_questions};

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
    /// Sessions of earlier runs offered to continue, as last read (v3 behaviour 25).
    resumable: Vec<(String, String)>,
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
    input: Entity<EditorView>,
    scroll: gpui::ScrollHandle,
    focus: FocusHandle,
    /// What was drawn last, to redraw only when the agents changed.
    seen: Vec<(String, u64, u64, AgentState)>,
    /// What the end of the output held when last drawn; a change scrolls to it.
    shown_end: (usize, usize),
    /// Attachments for the next prompt: label and text (behaviour 37).
    context: Vec<(String, String)>,
    /// The person opened (`true`) or closed the Add or start an agent area; `None`: open while
    /// the list is empty (v4 behaviour 26).
    add_open: Option<bool>,
    /// Hosted agents whose start mode was checked (v4 behaviour 30).
    mode_checked: HashSet<String>,
    /// The agent whose needs-you block the person was taken to (v4 behaviour 28).
    jumped: Option<String>,
    /// Output entries whose Details are shown (v4 behaviour 29).
    details: HashSet<u64>,
    /// Focus of the agent list (v4 behaviour 28).
    list_focus: FocusHandle,
    /// Focus of the needs-you block (v4 behaviour 28).
    needed_focus: FocusHandle,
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

fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

fn button(id: impl Into<gpui::ElementId>, label: impl Into<gpui::SharedString>) -> Stateful<Div> {
    let p = Palette::current();
    div()
        .id(id)
        .flex_none()
        .h(px(20.))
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
            resumable: Vec::new(),
            mode: Mode::Manual,
            model: cx.new(EditorView::field),
            config: LoadedHostConfig::default(),
            file,
            found: Vec::new(),
            folders: None,
            selected: None,
            note: None,
            input: cx.new(EditorView::field),
            scroll: gpui::ScrollHandle::new(),
            focus: cx.focus_handle(),
            seen: Vec::new(),
            shown_end: (0, 0),
            context: Vec::new(),
            add_open: None,
            mode_checked: HashSet::new(),
            jumped: None,
            details: HashSet::new(),
            list_focus: cx.focus_handle(),
            needed_focus: cx.focus_handle(),
            _poll: poll,
        };
        v.reload();
        v.resumable = v.resumable_rows();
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

    /// Focus handle of the prompt field.
    pub fn focus(&self, cx: &gpui::App) -> FocusHandle {
        self.input.read(cx).focus()
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        self.check_start_modes(cx);
        let pending = ferris_idea_claude_link::state(&self.root).map_or(0, |s| s.pending_diffs);
        self.terminals.poll(pending);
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
            self.scroll.scroll_to_bottom();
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
                self.add_open = None;
                self.select(&id, cx);
            }
            Err(e) => self.note = Some(format!("Starting Claude Code failed: {e}")),
        }
        self.resumable = self.resumable_rows();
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
                self.add_open = None;
                self.select(&id, cx);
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

    /// Sends the prompt field's text to the selected agent (behaviour 7).
    pub fn send(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            self.note = Some("Start an agent first".into());
            cx.notify();
            return;
        };
        if self.is_terminal(&id) {
            self.note = Some("Type in Claude Code's terminal".into());
            cx.notify();
            return;
        }
        let text = self.input.read(cx).state.buffer.text();
        if text.trim().is_empty() {
            return;
        }
        let mut prompt = text.trim_end().to_owned();
        for (label, body) in &self.context {
            prompt.push_str(&format!("\n\nContext — {label}:\n```\n{body}\n```"));
        }
        match self.host.prompt(&id, &prompt) {
            Ok(()) => {
                self.note = None;
                self.context.clear();
                self.input.update(cx, |e, cx| e.set_text("", cx));
            }
            Err(e) => self.note = Some(e),
        }
        cx.notify();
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

    /// Stops hosted agent `id` (behaviour 5); the host waits for it in the background.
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

    /// The attachments' labels (tests).
    pub fn context_labels(&self) -> Vec<String> {
        self.context.iter().map(|(l, _)| l.clone()).collect()
    }

    /// Switches the selected agent to the next mode or model it offers (behaviours 32, 33).
    pub fn next_option(&mut self, mode: bool, cx: &mut Context<Self>) {
        let Some(s) = self.selected_snapshot() else {
            return;
        };
        let (offered, current) = if mode {
            (&s.modes, &s.current_mode)
        } else {
            (&s.models, &s.current_model)
        };
        if offered.is_empty() {
            return;
        }
        let at = offered
            .iter()
            .position(|o| Some(&o.id) == current.as_ref())
            .map_or(0, |i| (i + 1) % offered.len());
        let next = offered[at].id.clone();
        let done = if mode {
            self.host.set_mode(&s.id, &next)
        } else {
            self.host.set_model(&s.id, &next)
        };
        if let Err(e) = done {
            self.note = Some(e);
        }
        cx.notify();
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

    /// The options row of the selected agent: mode, model, sign-in, IDE tools (behaviours
    /// 31–34).
    fn options_row(&self, s: &AgentSnapshot, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let name = |list: &[host::Offer], id: &Option<String>| {
            id.as_ref().map_or_else(
                || "—".to_owned(),
                |i| {
                    list.iter()
                        .find(|o| o.id == *i)
                        .map_or_else(|| masked(i), |o| masked(&o.name))
                },
            )
        };
        let mut row = div().flex().flex_wrap().items_center().gap_2().text_xs();
        if !s.modes.is_empty() {
            // A mode without questions is named so (v4 behaviour 31).
            let open = s
                .current_mode
                .as_ref()
                .and_then(|m| s.modes.iter().find(|o| o.id == *m))
                .is_some_and(without_questions);
            let label = format!(
                "Mode: {}{}",
                name(&s.modes, &s.current_mode),
                if open { " (no questions)" } else { "" }
            );
            row = row.child(
                button("agents-mode", label.clone())
                    .when(open, |b| {
                        b.text_color(c(pal.status_text(crate::palette::Status::Warning)))
                    })
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name("Mode of the agent")
                            .value(label)
                            .test_id("agents-mode")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.next_option(true, cx)),
                    ),
            );
        }
        if !s.models.is_empty() {
            let label = format!("Model: {}", name(&s.models, &s.current_model));
            row =
                row.child(
                    button("agents-model", label.clone())
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name("Model of the agent")
                                .value(label)
                                .test_id("agents-model")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.next_option(false, cx)
                        })),
                );
        }
        if s.ide_tools {
            row = row.child(
                div()
                    .text_color(c(pal.ui_dim))
                    .child("Ferris IDEA tools: on (your agent rights)"),
            );
        }
        row
    }

    /// Selects hosted agent `id`.
    pub fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.selected.as_deref() != Some(id) {
            self.details.clear();
            self.jumped = None;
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

    /// Selects agent `id` and moves the focus to the place of the input (v4 behaviour 28).
    pub fn go_to_needed(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.select(id, cx);
        match self.needed_of(id) {
            Some(Needed::Answer) => {
                self.jumped = Some(id.to_owned());
                let f = self.input.read(cx).focus();
                window.focus(&f);
            }
            Some(_) => {
                self.jumped = Some(id.to_owned());
                window.focus(&self.needed_focus);
            }
            None => window.focus(&self.list_focus),
        }
        cx.notify();
    }

    /// Whether the keyboard focus is in the needs-you block (tests).
    pub fn focus_in_needed(&self, window: &Window) -> bool {
        self.needed_focus.is_focused(window)
    }

    /// Whether the keyboard focus is in the task field (tests).
    pub fn focus_in_prompt(&self, window: &Window, cx: &gpui::App) -> bool {
        self.input.read(cx).focus().is_focused(window)
    }

    /// Whether the Add or start an agent area is open (v4 behaviour 26).
    pub fn add_area_open(&self) -> bool {
        self.add_open.unwrap_or_else(|| self.list_ids().is_empty())
    }

    /// Opens or closes the Add or start an agent area (v4 behaviour 26).
    pub fn toggle_add_area(&mut self, cx: &mut Context<Self>) {
        self.add_open = Some(!self.add_area_open());
        cx.notify();
    }

    /// The ids of the agent list in order: hosted agents, then Claude Code sessions.
    fn list_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.host.list().into_iter().map(|s| s.id).collect();
        ids.extend(self.terminals.list().into_iter().map(|s| s.id));
        if self.claude_found {
            ids.extend(self.resumable.iter().map(|r| format!("earlier:{}", r.0)));
        }
        ids
    }

    /// Selects the previous (`-1`) or next (`1`) agent of the list (v4 behaviour 28).
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .list_ids()
            .into_iter()
            .filter(|i| !i.starts_with("earlier:"))
            .collect();
        if ids.is_empty() {
            return;
        }
        let at = self
            .selected
            .as_ref()
            .and_then(|s| ids.iter().position(|i| i == s));
        let next = match at {
            None => 0,
            Some(i) => (i as isize + by).clamp(0, ids.len() as isize - 1) as usize,
        };
        let id = ids[next].clone();
        self.select(&id, cx);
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

    /// The note shown to the person.
    pub fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn entries(&self) -> Vec<OutputEntry> {
        let Some(id) = &self.selected else {
            return Vec::new();
        };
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

    fn newest_changes(&self) -> Option<TurnChanges> {
        let id = self.selected.as_ref()?;
        let changes = if self.is_terminal(id) {
            self.terminals.changes(id)
        } else {
            self.host.changes(id).ok()?
        };
        changes.into_iter().rev().find(|t| !t.files.is_empty())
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.key == "enter" && !k.modifiers.shift && !k.modifiers.alt {
            self.send(cx);
            cx.stop_propagation();
        }
    }

    fn card(&self, p: &PendingPermission, cx: &mut Context<Self>) -> Stateful<Div> {
        let pal = Palette::current();
        let request = p.request;
        let mut lines = Vec::new();
        for d in &p.diffs {
            lines.push((
                format!(
                    "{}{}",
                    masked(&d.path),
                    if d.old_text.is_none() {
                        " (new file)"
                    } else {
                        ""
                    }
                ),
                pal.ui_text,
            ));
            for l in diff_lines(d.old_text.as_deref(), &d.new_text) {
                let colour = if l.starts_with('+') {
                    pal.status_text(crate::palette::Status::Success)
                } else if l.starts_with('-') {
                    pal.status_text(crate::palette::Status::Error)
                } else {
                    pal.ui_dim
                };
                lines.push((masked(&l), colour));
            }
            if d.cut {
                lines.push((
                    "… the agent's text was cut at its size limit".into(),
                    pal.ui_dim,
                ));
            }
        }
        let more = lines.len().saturating_sub(CARD_LINES);
        lines.truncate(CARD_LINES);
        let buttons = p
            .options
            .iter()
            .filter(|o| o.kind == "allow_once" || o.kind.starts_with("reject"))
            .map(|o| {
                let allow = o.kind == "allow_once";
                let test_id = format!(
                    "agents-{}-{request}-{}",
                    if allow { "allow" } else { "reject" },
                    o.option_id
                );
                let option = o.option_id.clone();
                let label = if o.name.trim().is_empty() {
                    if allow {
                        "Allow once".to_owned()
                    } else {
                        "Reject".to_owned()
                    }
                } else {
                    masked(&o.name)
                };
                button(gpui::SharedString::from(test_id.clone()), label.clone())
                    .relative()
                    .semantics(button_node(
                        &label,
                        test_id,
                        // Approving is reserved for the person (behaviour 9).
                        if allow { Effect::Trust } else { Effect::None },
                    ))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.answer(request, &option, cx)
                    }))
            })
            .collect::<Vec<_>>();
        div()
            .id(("agents-card", request as usize))
            .relative()
            .semantics(
                Semantics::new(Role::Group)
                    .name(format!(
                        "Permission request {request}: {}",
                        masked(&p.title)
                    ))
                    .test_id(format!("agents-card-{request}")),
            )
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(px(6.))
            .border_1()
            .border_color(c(pal.focus))
            .bg(c(pal.island))
            .child(div().text_xs().text_color(c(pal.ui_dim)).child(format!(
                "Agent asks ({})",
                if p.kind.is_empty() {
                    "other"
                } else {
                    p.kind.as_str()
                }
            )))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(masked(&p.title)),
            )
            .when_some(p.similar_refused, |d, r| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(pal.status_text(crate::palette::Status::Warning)))
                        .child(format!(
                            "You refused a similar request in this turn (request {r})"
                        )),
                )
            })
            .when(!lines.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .font_family(crate::fonts::editor_family())
                        .text_xs()
                        .children(lines.into_iter().map(|(l, colour)| {
                            div().whitespace_nowrap().text_color(c(colour)).child(l)
                        }))
                        .when(more > 0, |d| {
                            d.child(
                                div()
                                    .text_color(c(pal.ui_dim))
                                    .child(format!("… {more} more line(s)")),
                            )
                        }),
                )
            })
            .child(div().flex().gap_2().children(buttons))
    }

    /// The row that starts Claude Code as a terminal agent (v2 behaviour 13).
    fn claude_code_row(&self, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let mode = self.mode;
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().child("Claude Code (Terminal)"))
            .child(
                button("agents-claude-mode", format!("Mode: {}", mode.words()))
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
            )
            .child(
                div()
                    .id("agents-claude-model")
                    .relative()
                    .semantics(
                        Semantics::new(Role::TextInput)
                            .name("Model for Claude Code (empty: its default)")
                            .test_id("agents-claude-model"),
                    )
                    .w(px(90.))
                    .h(px(20.))
                    .px_1()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(pal.separator))
                    .text_xs()
                    .child(self.model.clone()),
            )
            .child(
                button("agents-start-claude-code", "Start")
                    .relative()
                    .semantics(button_node(
                        "Start Claude Code (Terminal)",
                        "agents-start-claude-code".into(),
                        Effect::Run,
                    ))
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.start_claude_code(cx)),
                    ),
            )
    }

    /// A session of an earlier run with Continue (v3 behaviour 25).
    fn resumable_row(&self, i: usize, session: &str, title: &str, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let session = session.to_owned();
        let test_id = format!("agents-continue-{i}");
        div()
            .relative()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(format!("{} {title} finished earlier", terms::PROGRAM))
                    .test_id(format!("agents-earlier-{i}")),
            )
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(if title == terms::PROGRAM {
                        title.to_owned()
                    } else {
                        format!("{} — {title}", terms::PROGRAM)
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c(pal.ui_dim))
                    .child("finished earlier"),
            )
            .child(
                button(gpui::SharedString::from(test_id.clone()), "Continue")
                    .relative()
                    // It starts Claude Code in a terminal, as Start does (behaviour 14).
                    .semantics(button_node("Continue", test_id, Effect::Run))
                    .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                        cx.emit(AgentsEvent::ResumeClaudeCode(session.clone()))
                    })),
            )
    }

    fn changes_block(&self, t: &TurnChanges, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let turn = t.turn;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(px(6.))
            .border_1()
            .border_color(c(pal.separator))
            .relative()
            .semantics(
                Semantics::new(Role::Group)
                    .name(format!("Turn {turn} changed {} file(s)", t.files.len()))
                    .test_id("agents-changes"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().text_xs().child(format!(
                        "Turn {turn} changed {} file(s){}",
                        t.files.len(),
                        if t.undone { " — undone" } else { "" }
                    )))
                    .when(!t.undone, |d| {
                        d.child(
                            button("agents-undo", format!("Undo turn {turn}"))
                                .relative()
                                .semantics(button_node(
                                    &format!("Undo turn {turn}"),
                                    "agents-undo".into(),
                                    Effect::Write,
                                ))
                                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.undo(turn, cx)
                                })),
                        )
                    }),
            )
            .children(t.files.iter().enumerate().map(|(i, f)| {
                let kind = match f.kind {
                    ChangeKind::Created => "created",
                    ChangeKind::Modified => "modified",
                    ChangeKind::Deleted => "deleted",
                };
                let counts = if f.binary {
                    "binary".to_owned()
                } else {
                    format!("+{} −{}", f.added, f.removed)
                };
                let path = self.root.join(&f.path);
                let open = f.kind != ChangeKind::Deleted;
                div()
                    .id(("agents-change-file", i))
                    .relative()
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(format!("{} {kind} {counts}", f.path))
                            .test_id(format!("agents-change-file-{i}"))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .flex()
                    .gap_2()
                    .text_xs()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal.tree_hover)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(f.path.clone()),
                    )
                    .child(
                        div()
                            .text_color(c(pal.ui_dim))
                            .child(format!("{kind} {counts}")),
                    )
                    .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                        if open {
                            cx.emit(AgentsEvent::OpenFile(path.clone()));
                        }
                    }))
            }))
    }
}

impl Render for AgentsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = Palette::current();
        let changes = self.newest_changes();
        // A new entry or change list comes into view (behaviours 6, 11); cards stand in the
        // needs-you block.
        let end = (
            self.entries().last().map_or(0, |e| e.seq as usize + 1),
            changes
                .as_ref()
                .map_or(0, |t| t.files.len() + usize::from(t.undone)),
        );
        if end != self.shown_end {
            self.shown_end = end;
            self.scroll.scroll_to_bottom();
        }
        div()
            .id("agents")
            .key_context("Agents")
            .track_focus(&self.focus)
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(self.list_section(cx))
            .child(self.add_section(cx))
            .when_some(self.note.clone(), |d, n| {
                d.child(
                    div()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(n.clone())
                                .test_id("agents-note"),
                        )
                        .flex_none()
                        .px_3()
                        .pb_1()
                        .text_xs()
                        .text_color(c(pal.ui_muted))
                        .child(n),
                )
            })
            .child(div().h(px(1.)).flex_none().bg(c(pal.separator)))
            .child(self.card_section(changes, cx))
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
