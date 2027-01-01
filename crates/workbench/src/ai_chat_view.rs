//! The AI Chat tool window (`SPEC-0138`): a conversation with the endpoint named in Settings ›
//! Tools › AI Assistant. Code from the editor, terminal and run output, failed tests, problems and
//! the Git diff are attached visibly as chips before they are sent; terminal tabs can be shared
//! with the chat, and commands in answers typed into a terminal (`SPEC-0313`). Nothing is sent
//! while the assistant is off.
//!
//! v4 (OBS-0063): answers are drawn as Markdown (`crate::ai_markdown`), code blocks in the
//! editors' colours with Copy, Insert at Caret, Replace Selection and Apply (a diff preview first,
//! one undo step after); the current file is offered as a context chip that goes only when
//! clicked; the question field takes several lines and has Send and Stop.
//!
//! `SPEC-0363` r1: the window shows one session at a time, chosen in the header's switcher; chats
//! are sessions of their own, agents are started from + (`sessions`), and the Chat and Agents tabs
//! are gone. r1b: chats and agent sessions are drawn by one conversation component
//! (`conversation`, `transcript`): transcript, status line with Stop, composer.

use crate::semantics::{Annotated, AxAction, EDITING, Effect, KeyDoes, Role, Semantics};
use ferris_idea_i18n::{protected, t};
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use ferris_idea_ai::context::SharedTab;
use ferris_idea_ai::{Attachment, Message};
use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight,
    KeyDownEvent, Stateful, WeakEntity, Window, div, prelude::*, px,
};

use crate::ai_markdown::{self as md, Block, Run};
use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::terminal_view::TerminalView;
use crate::tips::Tipped;
use crate::workbench_view::c;

mod agent_markdown;
mod conversation;
mod dock;
pub(crate) use dock::ARMING;
mod failure;
pub(crate) mod keyboard_approval;
mod led;
mod menu_keys;
mod needs_you;
mod queue;
mod sessions;
mod speaking;
mod transcript;
mod turns;
mod usage;
pub use conversation::AI_STOP;
pub(crate) use keyboard_approval::SETTLE as KEY_SETTLE;
pub use keyboard_approval::platform_note as keyboard_platform_note;
pub use needs_you::{AI_NEXT_NEEDS_YOU, AI_PREVIOUS_NEEDS_YOU, needs_you_words};
use sessions::{Conversation, Held, Popup};
pub use speaking::Hear;

/// What "+" attaches (`SPEC-0138` v4 behaviour 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachKind {
    /// The whole file of the active editor.
    File,
    /// The active editor's selection.
    Selection,
    /// The Problems tool window's selected problem, else every problem.
    Problems,
    /// The active terminal's last command and its output.
    Terminal,
    /// The working tree's diff against `HEAD`.
    GitDiff,
    /// Files chosen by name in Search Everywhere (`SPEC-0313` v3 behaviour 11).
    Files,
    /// A symbol's declaration chosen in Search Everywhere.
    Symbol,
    /// One of the newest commits.
    Commit,
    /// The project's file names as a tree.
    Structure,
}

impl AttachKind {
    const ALL: [AttachKind; 9] = [
        AttachKind::File,
        AttachKind::Selection,
        AttachKind::Files,
        AttachKind::Symbol,
        AttachKind::Problems,
        AttachKind::Terminal,
        AttachKind::GitDiff,
        AttachKind::Commit,
        AttachKind::Structure,
    ];

    fn label(self) -> String {
        match self {
            AttachKind::File => t!("ai-chat-attach-file"),
            AttachKind::Selection => t!("ai-chat-attach-selection"),
            AttachKind::Problems => t!("ai-chat-attach-problems"),
            AttachKind::Terminal => t!("ai-chat-attach-terminal"),
            AttachKind::GitDiff => t!("ai-chat-attach-diff"),
            AttachKind::Files => t!("ai-chat-attach-files"),
            AttachKind::Symbol => t!("ai-chat-attach-symbol"),
            AttachKind::Commit => t!("ai-chat-attach-commit"),
            AttachKind::Structure => t!("ai-chat-attach-structure"),
        }
    }

    fn id(self) -> &'static str {
        match self {
            AttachKind::File => "file",
            AttachKind::Selection => "selection",
            AttachKind::Problems => "problems",
            AttachKind::Terminal => "terminal",
            AttachKind::GitDiff => "git-diff",
            AttachKind::Files => "files",
            AttachKind::Symbol => "symbol",
            AttachKind::Commit => "commit",
            AttachKind::Structure => "structure",
        }
    }
}

/// A change to a file the chat shows before it is made (`SPEC-0138` v4 behaviour 8): the file's
/// text when the preview was made, the char range replaced and the text put there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyPreview {
    /// The file.
    pub path: PathBuf,
    /// The workspace path shown, with ` (selection)` when only the selection is replaced.
    pub label: String,
    /// The file's text when the preview was made; Apply refuses when it changed since.
    pub before: String,
    /// The chars replaced.
    pub range: Range<usize>,
    /// What replaces them.
    pub replacement: String,
}

impl ApplyPreview {
    /// The file's text after the change.
    pub fn after(&self) -> String {
        let chars: Vec<char> = self.before.chars().collect();
        let start = self.range.start.min(chars.len());
        let end = self.range.end.min(chars.len()).max(start);
        let mut out: String = chars[..start].iter().collect();
        out.push_str(&self.replacement);
        out.extend(&chars[end..]);
        out
    }
}

/// What the window asks the workbench to do.
pub enum AiChatEvent {
    /// A screen reader speaks this sentence once (`SPEC-0363` behaviour 68).
    Say(String, Hear),
    /// Hide the window (⇧Escape, `SPEC-0363` behaviour 55).
    Hide,
    /// Give the keyboard focus back to the editor; the window stays (Escape, behaviour 55).
    FocusEditor,
    /// Type this command into a terminal without pressing Enter (`SPEC-0313` behaviour 8).
    InsertCommand(String),
    /// Insert the code at the active editor's caret (`SPEC-0138` v4 behaviour 8).
    InsertAtCaret(String),
    /// Replace the active editor's selection with the code.
    ReplaceSelection(String),
    /// Make the preview of applying code block `usize` (its text) to the active file.
    PreviewApply(usize, String),
    /// Make the change the person confirmed in the preview.
    Apply(ApplyPreview),
    /// Attach this to the next question ("+", `SPEC-0138` v4 behaviour 9).
    Attach(AttachKind),
    /// `@` typed at a word's start: choose a file to attach (`SPEC-0313` v3 behaviour 11).
    Mention,
    /// Attach this commit, by its short hash, from the "+" list.
    AttachCommit(String),
    /// Open this address in the browser; the person confirmed it (behaviour 7).
    OpenLink(String),
    /// Open this workspace file in the editor (`SPEC-0357` behaviour 11).
    OpenFile(PathBuf),
    /// Open Settings › Tools › AI Assistant with this row selected: the fix of an item the +
    /// menu or the chat cannot offer now (`SPEC-0363` v1.6 behaviours 2 and 3).
    OpenAiSettings(crate::AiRow),
    /// Run Claude Code's own sign-in in a terminal tab from the Claude section of the settings, or
    /// show its install ways there when it is not installed (`SPEC-0368` behaviours 10 and 12).
    ClaudeSignIn,
    /// What the Agents tab asks of the window (`SPEC-0357` v2): Claude Code sessions.
    Agents(crate::agents_view::AgentsEvent),
    /// Open the agent log of hosted agent `id` named `name` as a read-only tab (`SPEC-0363`
    /// behaviour 45).
    OpenAgentLog {
        /// The hosted agent's id.
        id: String,
        /// Its name, for the tab's title.
        name: String,
    },
    /// Open turn `turn` of hosted agent `id` in the diff viewer, file `path` or all its files
    /// (`SPEC-0363` behaviours 46, 48).
    ReviewTurn {
        /// The hosted agent's id.
        id: String,
        /// Its name, for the banner.
        name: String,
        /// The turn's number.
        turn: u64,
        /// One file of the turn, relative to the workspace; `None` for all.
        path: Option<String>,
    },
    /// Open an agent's own settings file or the agent configuration in the editor (`SPEC-0363`
    /// behaviour 33); Ferris IDEA never parses or changes the agent's own file.
    OpenSettingsFile(PathBuf),
    /// The number of sessions that need the person changed (`SPEC-0363` behaviours 16, 19).
    NeedsYou,
    /// Open the agent inbox (`SPEC-0363` behaviour 59).
    OpenInbox,
    /// Show this inbox target, as MCP `ai_inbox` `open` asked (`SPEC-0363` behaviour 61).
    OpenTarget(ferris_idea_core::ai_inbox::Target),
}

/// A terminal tab shared with the chat (`SPEC-0313` behaviour 5).
struct Shared {
    view: WeakEntity<TerminalView>,
    last: SharedTab,
}

/// The label of the offered context chip, read on every frame.
pub type LabelFn = dyn Fn(&App) -> Option<String>;
/// The offered context as an attachment, read when the question goes.
pub type AttachmentFn = dyn Fn(&App) -> Option<Attachment>;
/// The editors' colours of a code block's lines.
type Colours = Vec<Vec<(Range<usize>, String)>>;

/// What the workbench offers as context (`SPEC-0138` v4 behaviour 9): the label of the active
/// file or selection, and the attachment made from it when the person turned the chip on.
#[derive(Clone)]
pub struct ContextSource {
    /// The chip's label now, `None` without an open file.
    pub label: Rc<LabelFn>,
    /// The attachment, made only when the question is sent with the chip on.
    pub attachment: Rc<AttachmentFn>,
}

/// How a user message is shown: its chips and the question as typed.
#[derive(Clone)]
struct Asked {
    chips: Vec<String>,
    question: String,
}

/// The window.
pub struct AiChatView {
    /// The workspace, under which the chat's state is published for MCP.
    root: PathBuf,
    /// The conversation so far (user and assistant messages).
    messages: Vec<Message>,
    /// The chips and question of each user message by its index, for drawing.
    asked: HashMap<usize, Asked>,
    /// Chips waiting for the next question (`SPEC-0313` behaviour 1).
    attachments: Vec<Attachment>,
    /// Terminal tabs shared with this chat.
    shared: Vec<Shared>,
    /// The terminal the newest terminal chip came from (`SPEC-0313` behaviour 8).
    last_terminal: Option<WeakEntity<TerminalView>>,
    /// Every answer to the newest question, in order, and the one shown (`SPEC-0138` v6
    /// behaviour 12): Regenerate adds one, ‹ and › step through them.
    answers: Vec<String>,
    shown_answer: usize,
    /// Waiting for an answer, since when.
    busy: bool,
    started: Option<Instant>,
    /// Why the last question got no answer, or why a chip or a command was refused.
    error: Option<String>,
    /// A note that is no error ("Copied", "Applied").
    info: Option<String>,
    /// Set to stop the answer that is arriving (`SPEC-0157` behaviour 2).
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    input: Entity<EditorView>,
    /// The conversation's scroll position: it follows the newest message, so the answer and its
    /// Insert into Terminal actions are in view (hand test 214).
    scroll: gpui::ScrollHandle,
    focus: FocusHandle,
    /// The workbench's offer of the current file.
    source: Option<ContextSource>,
    /// The offered chip's label when last drawn; another file resets the chip to suggested.
    suggestion: Option<String>,
    /// The offered chip is switched on: it goes with the next question.
    context_on: bool,
    /// The "+" list is open.
    adding: bool,
    /// The newest commits the "+" list shows after Commit… (short hash, subject).
    commits: Option<Vec<(String, String)>>,
    /// The field's text when it last changed, to see an `@` typed.
    typed: String,
    /// A link waiting for the person's confirmation.
    pending_link: Option<String>,
    /// The preview of Apply and the code block it belongs to.
    preview: Option<(usize, ApplyPreview)>,
    /// The code block whose Copy was pressed last.
    copied: Option<usize>,
    /// The sideways scroll of each code block and its overflow when last drawn (C3).
    code_scroll: HashMap<usize, (gpui::ScrollHandle, f32)>,
    /// The editors' colours of code blocks by language and text.
    colours: HashMap<(String, String), Rc<Colours>>,
    /// The agents' cards and their start and find parts, made on first use (`SPEC-0357`).
    agents: Option<Entity<crate::AgentsView>>,
    _agents_events: Option<gpui::Subscription>,
    /// The sessions of the workspace (`SPEC-0363` behaviour 6).
    sessions_registry: Arc<ferris_idea_core::ai_sessions::Registry>,
    /// The sessions as last looked at, and what of them was drawn.
    latest: Vec<ferris_idea_core::ai_sessions::Session>,
    drawn: Vec<(String, String, u64)>,
    /// What a screen reader was told of them.
    speaking: speaking::Speaking,
    /// The chat whose conversation the fields above hold, and the other chats' conversations.
    chat_id: String,
    chats: HashMap<String, Conversation>,
    /// The session shown (`SPEC-0363` behaviour 1).
    shown: String,
    /// The open popup of the header.
    popup: Option<Popup>,
    /// The switcher's rows held in place while it is open (`SPEC-0363` behaviour 13).
    held: Option<Held>,
    /// What was typed into the open switcher, and its keyboard row.
    filter: String,
    cursor: usize,
    popup_focus: FocusHandle,
    /// The rows of the message field with its long lines wrapped.
    field_rows: usize,
    /// The stops of the header's buttons and of the open list.
    menu: menu_keys::MenuKeys,
    /// Whether a program's key moved the focus (`SPEC-0363` v1.17 behaviour 29).
    led: led::Led,
    /// The transcript follows the newest entry (`SPEC-0363` behaviour 44); the person scrolled
    /// since the last frame; the shown session and the size of its content when last drawn.
    follow: bool,
    /// The focus on the transcript's rows that open, those rows as last drawn (entry, and whether
    /// it is a full text) and the one the keys are on (`SPEC-0363` v1.9 behaviour 69).
    rows_focus: FocusHandle,
    rows: Vec<(u64, bool)>,
    row_at: Option<u64>,
    wheel: bool,
    content: (String, usize, usize),
    /// The entry seq of each drawn transcript row, in order (keeps the reader's place).
    keys: Vec<u64>,
    /// The row at the top of the view when old rows left and where it stood, checked against the
    /// next layout.
    anchor: Option<(u64, gpui::Pixels)>,
    /// Entries whose full text or thought is open, by session and seq.
    opened: std::collections::HashSet<(String, u64)>,
    /// The composer's text of each session not shown.
    drafts: HashMap<String, String>,
    _agents_seen: Option<gpui::Subscription>,
    /// The request dock's state (`SPEC-0363` behaviours 23–35).
    dock: dock::Dock,
    /// The prompt queue's state (`SPEC-0363` behaviours 49–52).
    queue: queue::QueueUi,
    /// The prompt of a headless CLI started from + (`SPEC-0348` v9.3 behaviour 59).
    headless_field: Entity<EditorView>,
    /// The count, the notifications and the inbox's number (`SPEC-0363` behaviours 16–20, 59).
    telling: needs_you::Telling,
    _look: gpui::Task<()>,
}

impl EventEmitter<AiChatEvent> for AiChatView {}

/// The most rows the message field grows to before it scrolls.
const FIELD_LINES: usize = 8;

impl AiChatView {
    /// An empty conversation of the workspace at `root`.
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let input = cx.new(EditorView::message_field);
        // Use AI features switched off stops an answer that is arriving (`SPEC-0138` v9
        // behaviour 1); the off panel follows from the settings.
        cx.observe_global::<crate::appearance::CurrentIdeSettings>(|this: &mut Self, cx| {
            if !crate::appearance::ide_settings(cx).ai.enabled {
                this.stop(cx);
            }
            cx.notify();
        })
        .detach();
        // `@` typed at the field's start or after a space chooses a file; the `@` stays as typed
        // and goes once a file is chosen (`SPEC-0313` v3 behaviour 11).
        cx.observe(&input, |this: &mut Self, input, cx| {
            let text = input.read(cx).state.buffer.text();
            let before = std::mem::replace(&mut this.typed, text.clone());
            if !this.busy
                && text.len() == before.len() + 1
                && text.starts_with(&before)
                && text.ends_with('@')
                && (before.is_empty() || before.ends_with(char::is_whitespace))
            {
                cx.emit(AiChatEvent::Mention);
            }
        })
        .detach();
        let sessions_registry = ferris_idea_core::ai_sessions::shared(&root);
        let chat_id = sessions_registry.new_chat(&chat_model(cx).0.for_registry());
        // One look four times a second, whether the window is shown or not (`SPEC-0363`).
        let look = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(250))
                    .await;
                if this.update(cx, |v, cx| v.look(cx)).is_err() {
                    break;
                }
            }
        });
        let queue = queue::QueueUi::new(&sessions_registry, cx);
        Self {
            root,
            messages: Vec::new(),
            asked: HashMap::new(),
            attachments: Vec::new(),
            shared: Vec::new(),
            last_terminal: None,
            answers: Vec::new(),
            shown_answer: 0,
            busy: false,
            started: None,
            error: None,
            info: None,
            stop: Default::default(),
            input,
            headless_field: cx.new(EditorView::field),
            typed: String::new(),
            scroll: gpui::ScrollHandle::new(),
            focus: cx.focus_handle(),
            source: None,
            suggestion: None,
            context_on: false,
            adding: false,
            commits: None,
            pending_link: None,
            preview: None,
            copied: None,
            code_scroll: HashMap::new(),
            colours: HashMap::new(),
            agents: None,
            _agents_events: None,
            sessions_registry,
            latest: Vec::new(),
            drawn: Vec::new(),
            speaking: Default::default(),
            shown: chat_id.clone(),
            chat_id,
            chats: HashMap::new(),
            popup: None,
            held: None,
            filter: String::new(),
            cursor: 0,
            popup_focus: cx.focus_handle(),
            field_rows: 1,
            menu: menu_keys::MenuKeys::new(cx),
            led: led::Led::default(),
            follow: true,
            rows_focus: cx.focus_handle(),
            rows: Vec::new(),
            row_at: None,
            wheel: false,
            content: Default::default(),
            keys: Vec::new(),
            anchor: None,
            opened: Default::default(),
            drafts: HashMap::new(),
            _agents_seen: None,
            dock: dock::Dock::new(cx),
            queue,
            telling: Default::default(),
            _look: look,
        }
    }

    /// The agents' part of the window, made when missing.
    pub fn ensure_agents(&mut self, cx: &mut Context<Self>) -> Entity<crate::AgentsView> {
        if let Some(v) = &self.agents {
            return v.clone();
        }
        let root = self.root.clone();
        let view = cx.new(|cx| crate::AgentsView::new(root, cx));
        self._agents_events = Some(cx.subscribe(
            &view,
            |this, _, event: &crate::agents_view::AgentsEvent, cx| match event {
                crate::agents_view::AgentsEvent::OpenFile(path) => {
                    cx.emit(AiChatEvent::OpenFile(path.clone()))
                }
                // A session started from + is shown (`SPEC-0363` behaviour 3).
                crate::agents_view::AgentsEvent::Started(id) => {
                    this.look(cx);
                    this.show_session(id, None, cx);
                }
                other => cx.emit(AiChatEvent::Agents(other.clone())),
            },
        ));
        // The agents' output is drawn in this view's transcript.
        self._agents_seen = Some(cx.observe(&view, |_, _, cx| cx.notify()));
        self.agents = Some(view.clone());
        view
    }

    /// The agents' part, once made.
    pub fn agents_view(&self) -> Option<Entity<crate::AgentsView>> {
        self.agents.clone()
    }

    /// The focus handle around the whole view: the input, the messages and the buttons.
    pub fn scope(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The first char in view of the message field and the caret's row within the view, `None` while
    /// that row is not in view (tests).
    pub fn message_view(&self, cx: &gpui::App) -> Option<(usize, usize)> {
        self.input.read(cx).wrapped_view()
    }

    /// Focus handle of the question field.
    pub fn focus(&self, cx: &gpui::App) -> FocusHandle {
        // While the chat is not ready its field is not drawn: the window's own focus keeps the
        // keys (⇧Escape, Escape) working (`SPEC-0363` v1.6 behaviour 2).
        if self.shown == self.chat_id && not_ready(cx).is_some() {
            return self.focus.clone();
        }
        self.input.read(cx).focus()
    }

    /// Sets what the workbench offers as context (`SPEC-0138` v4 behaviour 9).
    pub fn set_context_source(&mut self, source: ContextSource) {
        self.source = Some(source);
    }

    fn budget(cx: &gpui::App) -> usize {
        ferris_idea_ai::context::attachment_chars(
            crate::appearance::ide_settings(cx).ai.attachment_chars,
        )
    }

    /// Publishes the waiting chips and shared tabs for `ai_assistant` (`SPEC-0313` behaviour 9).
    fn publish(&self, cx: &gpui::App) {
        ferris_idea_ai::live::Live::global().set_chat(
            &self.root,
            ferris_idea_ai::live::ChatState {
                attachments: self.attachments.iter().map(Into::into).collect(),
                shared: self.shared_names(cx),
                answers: self.messages.iter().filter(|m| m.role != "user").count(),
                answer_variants: self.answers.len(),
            },
        );
    }

    /// Adds a chip for the next question (`SPEC-0138` behaviour 3, `SPEC-0313` behaviour 1); a
    /// chip beyond the limits is refused with a note.
    pub fn attach(&mut self, attachment: Attachment, cx: &mut Context<Self>) {
        // The same chip twice would send the same code twice (`SPEC-0138` v5 behaviour 3).
        if ferris_idea_ai::context::already_attached(&self.attachments, &attachment) {
            return;
        }
        match ferris_idea_ai::context::may_add(&self.attachments, &attachment, Self::budget(cx)) {
            Ok(()) => {
                self.attachments.push(attachment);
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.publish(cx);
        cx.notify();
    }

    /// Adds a chip from the terminal `view`, which "Insert into Terminal" then types into.
    pub fn attach_from_terminal(
        &mut self,
        attachment: Attachment,
        view: &Entity<TerminalView>,
        cx: &mut Context<Self>,
    ) {
        self.last_terminal = Some(view.downgrade());
        self.attach(attachment, cx);
    }

    /// Removes chip `i` (its ×).
    pub fn remove_attachment(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.attachments.len() {
            self.attachments.remove(i);
            self.publish(cx);
            cx.notify();
        }
    }

    /// The waiting chips as their texts (tests).
    pub fn chips(&self) -> Vec<String> {
        self.attachments.iter().map(Attachment::chip).collect()
    }

    /// The offered context chip: its label and whether it is on (tests, `SPEC-0138` v4
    /// behaviour 9).
    pub fn context_chip(&self) -> Option<(String, bool)> {
        self.suggestion.clone().map(|s| (s, self.context_on))
    }

    /// Turns the offered context chip on or off.
    pub fn toggle_context(&mut self, cx: &mut Context<Self>) {
        if self.suggestion.is_some() {
            self.context_on = !self.context_on;
            cx.notify();
        }
    }

    /// Shows the newest commits in the "+" list for one to be attached (`SPEC-0313` v3
    /// behaviour 11).
    pub fn show_commits(&mut self, commits: Vec<(String, String)>, cx: &mut Context<Self>) {
        self.commits = Some(commits);
        self.adding = true;
        self.commits_listed();
        cx.notify();
    }

    /// The commits the "+" list shows (tests).
    pub fn commits_shown(&self) -> Option<&[(String, String)]> {
        self.commits.as_deref()
    }

    /// Takes the `@` typed for a file out of the field once the file is chosen (`SPEC-0313` v3
    /// behaviour 11).
    pub fn drop_mention(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).state.buffer.text();
        if let Some(rest) = text.strip_suffix('@') {
            let rest = rest.to_owned();
            self.input.update(cx, |f, cx| f.set_text(&rest, cx));
        }
    }

    /// Puts `question` into the field without sending it (`SPEC-0313` behaviour 4).
    pub fn prefill(&mut self, question: &str, cx: &mut Context<Self>) {
        self.input.update(cx, |f, cx| f.set_text(question, cx));
    }

    /// The question field's text.
    pub fn question(&self, cx: &gpui::App) -> String {
        self.input.read(cx).state.buffer.text()
    }

    /// Shares the terminal `view` with the chat, or stops sharing it (`SPEC-0313` behaviour 5).
    pub fn share(&mut self, view: &Entity<TerminalView>, on: bool, cx: &mut Context<Self>) {
        let known = self.shared.iter().position(|s| s.view == view.downgrade());
        match (on, known) {
            (true, None) => self.shared.push(Shared {
                view: view.downgrade(),
                last: SharedTab::default(),
            }),
            (false, Some(i)) => {
                self.shared.remove(i);
            }
            _ => {}
        }
        view.update(cx, |v, cx| v.set_shared(on, cx));
        self.publish(cx);
        cx.notify();
    }

    /// Stops sharing every tab (New Chat, the assistant switched off).
    pub fn unshare_all(&mut self, cx: &mut Context<Self>) {
        for s in std::mem::take(&mut self.shared) {
            if let Some(v) = s.view.upgrade() {
                v.update(cx, |v, cx| v.set_shared(false, cx));
            }
        }
        self.publish(cx);
        cx.notify();
    }

    /// Names of the shared tabs that still exist.
    pub fn shared_names(&self, cx: &gpui::App) -> Vec<String> {
        self.shared
            .iter()
            .filter_map(|s| s.view.upgrade())
            .map(|v| {
                v.read(cx)
                    .label()
                    .unwrap_or_else(|| t!("ai-chat-tab-local"))
            })
            .collect()
    }

    /// The terminal "Insert into Terminal" types into: the shared tab, else the one of the newest
    /// terminal chip (`SPEC-0313` behaviour 8).
    pub fn command_target(&self) -> Option<Entity<TerminalView>> {
        self.shared
            .iter()
            .rev()
            .find_map(|s| s.view.upgrade())
            .or_else(|| self.last_terminal.as_ref().and_then(WeakEntity::upgrade))
    }

    /// Says why a command or a code block was not inserted.
    pub fn note(&mut self, text: String, cx: &mut Context<Self>) {
        self.error = Some(text);
        self.info = None;
        cx.notify();
    }

    /// Says what was done ("Applied to …").
    pub fn inform(&mut self, text: String, cx: &mut Context<Self>) {
        self.info = Some(text);
        self.error = None;
        cx.notify();
    }

    /// The note shown that is no error (tests).
    pub fn info(&self) -> Option<&str> {
        self.info.as_deref()
    }

    /// Whether an answer is awaited.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Sets the question field (tests).
    pub fn set_question(&mut self, text: &str, cx: &mut Context<Self>) {
        self.input.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// The commands of the assistant's answers, newest last (`SPEC-0313` behaviour 8).
    pub fn commands(&self) -> Vec<String> {
        self.messages
            .iter()
            .filter(|m| m.role == "assistant")
            .flat_map(|m| ferris_idea_ai::context::command_blocks(&m.content))
            .collect()
    }

    /// The code blocks of the assistant's answers in the order drawn: language and text.
    pub fn code_blocks(&self) -> Vec<(String, String)> {
        self.messages
            .iter()
            .filter(|m| m.role == "assistant")
            .flat_map(|m| md::parse(&m.content))
            .filter_map(|b| match b {
                Block::Code(lang, code) => Some((lang, code)),
                _ => None,
            })
            .collect()
    }

    /// The preview of Apply shown, if any (tests).
    pub fn apply_preview(&self) -> Option<&ApplyPreview> {
        self.preview.as_ref().map(|(_, p)| p)
    }

    /// Shows the preview of applying code block `block` (the workbench made it).
    pub fn show_apply_preview(
        &mut self,
        block: usize,
        preview: ApplyPreview,
        cx: &mut Context<Self>,
    ) {
        self.preview = Some((block, preview));
        self.error = None;
        self.info = None;
        cx.notify();
    }

    /// The link waiting for confirmation (tests).
    pub fn pending_link(&self) -> Option<&str> {
        self.pending_link.as_deref()
    }

    /// The conversation as text (tests): `You: …`, `AI: …`, `Attached: chip`, `Sharing: tab`,
    /// `Error: …`.
    pub fn texts(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .messages
            .iter()
            .map(|m| {
                // not-shown: for the tests
                let who = if m.role == "user" { "You" } else { "AI" };
                format!("{who}: {}", m.content)
            })
            .collect();
        out.extend(
            self.attachments
                .iter()
                // not-shown: for the tests
                .map(|a| format!("Attached: {}", a.chip())),
        );
        if let Some(e) = &self.error {
            // not-shown: for the tests
            out.push(format!("Error: {e}"));
        }
        out
    }

    /// The shared tabs' snapshots that changed since they last went (`SPEC-0313` behaviour 5).
    fn shared_snapshots(&mut self, cx: &mut Context<Self>) {
        let ai = crate::appearance::ide_settings(cx).ai;
        let lines = ferris_idea_ai::context::terminal_lines(ai.terminal_lines);
        let budget = ferris_idea_ai::context::attachment_chars(ai.attachment_chars);
        self.shared.retain(|s| s.view.upgrade().is_some());
        let mut new = Vec::new();
        for s in &mut self.shared {
            let Some(view) = s.view.upgrade() else {
                continue;
            };
            let Some(mut a) = view.read(cx).ai_attachment(
                ferris_idea_ai::context::Source::TerminalCommand,
                lines,
                budget,
            ) else {
                continue;
            };
            if s.last.take(&a.code) {
                a.label.push_str(" (shared)");
                new.push(a);
            }
        }
        for a in new {
            if ferris_idea_ai::context::may_add(&self.attachments, &a, budget).is_ok() {
                self.attachments.push(a);
            }
        }
    }

    /// The offered chip's attachment when it is on and not attached already.
    fn offered_attachment(&mut self, cx: &mut Context<Self>) {
        if !self.context_on {
            return;
        }
        self.context_on = false;
        let Some(source) = self.source.clone() else {
            return;
        };
        let Some(a) = (source.attachment)(cx) else {
            return;
        };
        if self.attachments.iter().any(|b| b.label == a.label) {
            return;
        }
        if ferris_idea_ai::context::may_add(&self.attachments, &a, Self::budget(cx)).is_ok() {
            self.attachments.insert(0, a);
        }
    }

    /// Sends the question field's text, or `question` when given, with the waiting chips, the
    /// offered file when its chip is on, and the shared tabs' new output (behaviour 4, v4
    /// behaviour 9, `SPEC-0313` behaviours 1, 5). The answer arrives in the background.
    pub fn ask(&mut self, question: Option<&str>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let text = match question {
            Some(q) => q.to_owned(),
            None => self.input.read(cx).state.buffer.text(),
        };
        if text.trim().is_empty() {
            return;
        }
        let settings = crate::appearance::ide_settings(cx).ai;
        if self.refused_by_plan(&settings, cx) {
            return;
        }
        // The offered file is read only for a question the person sends from the field; Explain
        // Code attaches its own.
        if question.is_none() && settings.enabled {
            self.offered_attachment(cx);
        }
        if settings.enabled {
            self.shared_snapshots(cx);
        }
        let message = ferris_idea_ai::user_message_with(&text, &self.attachments);
        self.asked.insert(
            self.messages.len(),
            Asked {
                chips: self.chips(),
                question: text.trim().to_owned(),
            },
        );
        self.messages.push(message);
        self.attachments.clear();
        self.answers.clear();
        self.shown_answer = 0;
        self.adding = false;
        self.input.update(cx, |f, cx| f.set_text("", cx));
        self.stream_answer(settings, cx);
    }

    /// Claude's plan set to the Terminal without the Anthropic API template sends nothing, not
    /// even to the endpoint beside it; the question stays in the field (SPEC-0160 v2 behaviour 6).
    /// A missing key is found by the request itself, which sends nothing either.
    fn refused_by_plan(
        &mut self,
        settings: &ferris_idea_core::AiSettings,
        cx: &mut Context<Self>,
    ) -> bool {
        if settings.enabled
            && ferris_idea_ai::claude_in_terminal(settings)
            // not-shown: compared with the name of a provider
            && (ferris_idea_ai::provider_of(&settings.endpoint) != Some("Anthropic")
                || settings.model.trim().is_empty())
        {
            self.error = Some(ferris_idea_ai::AiError::ClaudePlan.to_string());
            self.info = None;
            cx.notify();
            return true;
        }
        false
    }

    /// Whether the newest question can be asked again: no answer is arriving and the
    /// conversation ends with that question's answer or with the question itself, which got none
    /// (`SPEC-0138` v6 behaviour 12).
    pub fn can_regenerate(&self) -> bool {
        !self.busy && !self.messages.is_empty()
    }

    /// The answers kept for the newest question and the one shown, 0-based (tests).
    pub fn answer_variants(&self) -> (usize, usize) {
        (self.answers.len(), self.shown_answer)
    }

    /// Asks the newest question again with the conversation as it was sent, and nothing else:
    /// waiting chips, the offered file, shared tabs and the field stay for the next question
    /// (`SPEC-0138` v6 behaviour 12). The new answer is added to the kept ones.
    pub fn regenerate(&mut self, cx: &mut Context<Self>) {
        if !self.can_regenerate() {
            return;
        }
        let settings = crate::appearance::ide_settings(cx).ai;
        if self.refused_by_plan(&settings, cx) {
            return;
        }
        if self.messages.last().is_some_and(|m| m.role != "user") {
            self.messages.pop();
        }
        self.stream_answer(settings, cx);
    }

    /// Shows the kept answer `delta` steps after (or before) the one shown; a follow-up
    /// question carries the one shown (`SPEC-0138` v6 behaviour 12).
    pub fn show_answer(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.busy || self.answers.len() < 2 {
            return;
        }
        let to = self.shown_answer as isize + delta;
        if to < 0 || to as usize >= self.answers.len() {
            return;
        }
        self.shown_answer = to as usize;
        if let Some(last) = self.messages.last_mut()
            && last.role != "user"
        {
            last.content = self.answers[self.shown_answer].clone();
        }
        self.preview = None;
        cx.notify();
    }

    /// After an answer that failed or stopped before its first piece: the empty message goes and
    /// the answer shown before a regeneration comes back.
    fn restore_answer(&mut self) {
        if self
            .messages
            .last()
            .is_some_and(|m| m.role != "user" && m.content.is_empty())
        {
            self.messages.pop();
        }
        if self.messages.last().is_some_and(|m| m.role == "user")
            && let Some(shown) = self.answers.get(self.shown_answer)
        {
            self.messages.push(Message::new("assistant", shown.clone()));
        }
    }

    /// Streams the answer to the conversation as it stands, which ends with a question, into a
    /// new last message (`SPEC-0157` behaviour 1).
    fn stream_answer(&mut self, settings: ferris_idea_core::AiSettings, cx: &mut Context<Self>) {
        let sent = self.messages.clone();
        self.publish(cx);
        self.error = None;
        self.info = None;
        self.preview = None;
        self.busy = true;
        self.started = Some(Instant::now());
        // The answer is streamed into the last message as it arrives (SPEC-0157 behaviour 1).
        self.messages.push(Message::new("assistant", ""));
        // The person asked: the transcript follows the answer (`SPEC-0363` behaviour 44).
        self.follow = true;
        let shared = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.stop = stop.clone();
        let pieces = shared.clone();
        let result = std::sync::Arc::new(std::sync::Mutex::new(None));
        let slot = result.clone();
        // The key is read off the UI thread: a keychain prompt would stop the window drawing.
        cx.background_spawn(async move {
            let key =
                ferris_idea_ai::stored_key(&ferris_idea_database::SystemStore, &settings.endpoint);
            let answer =
                ferris_idea_ai::chat_stream(&settings, key.as_deref(), &sent, &mut |piece| {
                    if let Ok(mut s) = pieces.lock() {
                        s.push_str(piece);
                    }
                    !stop.load(std::sync::atomic::Ordering::Relaxed)
                });
            if let Ok(mut r) = slot.lock() {
                *r = Some(answer);
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut seconds = 0;
            let answer = loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(40))
                    .await;
                if let Some(answer) = result.lock().ok().and_then(|mut r| r.take()) {
                    break answer;
                }
                let so_far = shared.lock().map(|s| s.clone()).unwrap_or_default();
                let alive = this.update(cx, |this, cx| {
                    if let Some(last) = this.messages.last_mut()
                        && last.content != so_far
                    {
                        last.content = so_far;
                        cx.notify();
                    }
                    // The seconds of "Answering…" count on.
                    let now = this.started.map(|s| s.elapsed().as_secs()).unwrap_or(0);
                    if now != seconds {
                        seconds = now;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.started = None;
                match answer {
                    Ok(text) if !text.is_empty() => {
                        if let Some(last) = this.messages.last_mut() {
                            last.content = text.clone();
                        }
                        // One the person stopped is not complete.
                        if !this.stop.load(std::sync::atomic::Ordering::Relaxed) {
                            let (said, hear) = speaking::answer_complete(&text);
                            cx.emit(AiChatEvent::Say(said, hear));
                        }
                        this.answers.push(text);
                        this.shown_answer = this.answers.len() - 1;
                    }
                    // Stopped before the first piece: no empty answer is kept.
                    Ok(_) => this.restore_answer(),
                    Err(e) => {
                        // An empty answer is not kept; a failed regeneration leaves the answer
                        // shown before.
                        this.restore_answer();
                        let error = e.to_string();
                        // One line, with secrets masked, as everything that is spoken.
                        cx.emit(AiChatEvent::Say(this.say().words(&error), Hear::Polite));
                        this.error = Some(error);
                    }
                }
                this.publish(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Stops the answer that is arriving; what came so far stays (`SPEC-0157` behaviour 2).
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
        }
    }

    /// Starts a new conversation; sharing ends (`SPEC-0313` behaviour 5).
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if !self.busy {
            self.messages.clear();
            self.answers.clear();
            self.shown_answer = 0;
            self.asked.clear();
            self.attachments.clear();
            self.error = None;
            self.info = None;
            self.preview = None;
            self.pending_link = None;
            self.copied = None;
            self.code_scroll.clear();
            self.context_on = false;
            self.unshare_all(cx);
        }
    }

    /// Asks to open `url` (a link of an answer): it opens only after confirmation, and only
    /// `http` and `https` (`SPEC-0138` v4 behaviour 7). A `file://` link to an existing file of
    /// the project opens that file in the editor at once (`SPEC-0138` v4.1, `SPEC-0363` v1.5
    /// behaviour 43, hand test 221 finding d); no other file ever opens.
    pub fn click_link(&mut self, url: String, cx: &mut Context<Self>) {
        if let Some(path) = md::project_file(&url, &self.root) {
            self.pending_link = None;
            cx.emit(AiChatEvent::OpenFile(path));
            return;
        }
        self.pending_link = Some(url);
        cx.notify();
    }

    fn open_link(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.pending_link.take()
            && md::openable(&url)
        {
            cx.emit(AiChatEvent::OpenLink(url));
        }
        cx.notify();
    }

    fn copy(&mut self, block: usize, code: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code.to_owned()));
        self.copied = Some(block);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.led_refuses(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let before = window.focused(cx);
        self.do_key(event, window, cx);
        self.follow_focus(before, event, window, cx);
    }

    fn do_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The open popup takes the keys first (`SPEC-0363` behaviour 13).
        if self.menu_key(event, window, cx) || self.popup_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        // The Claude Agent's configuration question (`SPEC-0368` behaviour 23): answered, the keys
        // go on in the composer.
        if let Some(agents) = self.agents.clone() {
            let (taken, answered) =
                agents.update(cx, |a, cx| a.claude_question_key(event, window, cx));
            if answered {
                let field = self.focus(cx);
                window.focus(&field, cx);
            }
            let card = self.shown == sessions::CLAUDE_START;
            if taken
                || agents.update(cx, |a, cx| {
                    card && a.card_key(event, window, cx) || a.picker_key(event, window, cx)
                })
            {
                cx.stop_propagation();
                return;
            }
        }
        if self.rows_key(event, window, cx)
            || self.dock_key(event, window, cx)
            || self.queue_key(event, window, cx)
        {
            cx.stop_propagation();
            return;
        }
        let k = &event.keystroke;
        // The one Escape rule (`SPEC-0363` behaviour 55).
        if k.key == "escape" {
            self.escape(k.modifiers.shift, window, cx);
            cx.stop_propagation();
            return;
        }
        // New chat (`SPEC-0363` behaviour 3).
        if k.key == "n" && k.modifiers.secondary(cx) && !k.modifiers.shift && !k.modifiers.alt {
            self.new_chat(cx);
            cx.stop_propagation();
            return;
        }
        // ⌘D: the newest turn's changes of the shown agent in the diff viewer (`SPEC-0363`
        // behaviour 46).
        if self.shown != self.chat_id
            && k.key == "d"
            && k.modifiers.secondary(cx)
            && !k.modifiers.shift
            && !k.modifiers.alt
            && self.review_newest_turn(cx)
        {
            cx.stop_propagation();
            return;
        }
        // ⇧Enter is a line break where the caret stands (behaviour 48a).
        if k.key == "enter"
            && k.modifiers.shift
            && !(k.modifiers.alt || k.modifiers.control || k.modifiers.platform)
            && self.input.read(cx).focus().is_focused(window)
            && !self.input.read(cx).is_composing()
        {
            self.input.update(cx, |f, cx| {
                f.run_action("EditorEnter", cx);
                cx.notify();
            });
            cx.stop_propagation();
            return;
        }
        // Enter in the composer sends, or queues while the session is busy (behaviour 49).
        if k.key == "enter"
            && !k.modifiers.shift
            && !k.modifiers.alt
            && (self.shown == self.chat_id || self.input.read(cx).focus().is_focused(window))
            // The button of a chat that cannot answer yet is pressed by it.
            && !self.menu.fix.is_focused(window)
        {
            self.enter(cx);
            cx.stop_propagation();
        }
    }

    /// The editors' colours of `code` in `language`, kept while the answer stays.
    fn colours_of(&mut self, language: &str, code: &str) -> Rc<Colours> {
        let key = (language.to_owned(), code.to_owned());
        if let Some(c) = self.colours.get(&key) {
            return c.clone();
        }
        let colours = Rc::new(match md::file_for_language(language) {
            Some(file) => crate::diff_model::syntax_by_line(std::path::Path::new(file), code),
            None => Vec::new(),
        });
        // An answer arriving makes a new entry per piece of its open block.
        if self.colours.len() > 64 {
            self.colours.clear();
        }
        self.colours.insert(key, colours.clone());
        colours
    }
}

/// A small text button of the chat (code block actions, the field's buttons).
fn small_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    let p = Palette::current();
    div()
        .id(id)
        .flex_none()
        .h(px(20.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(4.))
        // A button, not text: a frame and a fill that darkens under the pointer (window
        // check C2).
        .border_1()
        .border_color(c(p.separator))
        .bg(c(p.island))
        .text_xs()
        .text_color(c(p.ui_text))
        .cursor_pointer()
        .hover(|s| s.bg(c(p.tree_hover)))
        .active(|s| s.bg(c(p.tree_selection_inactive)))
        .child(label.into())
}

impl AiChatView {
    /// Regenerate: asks the newest question again (`SPEC-0138` v6 behaviour 12).
    fn regenerate_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = Palette::current();
        small_button("ai-regenerate", t!("ai-chat-regenerate"))
            .text_color(c(p.ui_dim))
            .relative()
            .semantics(button_semantics(
                &t!("ai-chat-regenerate"),
                "ai-regenerate".into(),
                Effect::Http,
            ))
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.regenerate(cx)))
    }
}

fn button_semantics(name: &str, test_id: String, effect: Effect) -> Semantics {
    Semantics::new(Role::Button)
        .name(name)
        .test_id(test_id)
        .action(AxAction::Click)
        .effects(&[effect])
}

/// Counters of the elements drawn in one frame, for their ids.
#[derive(Default)]
struct Counts {
    code: usize,
    command: usize,
    link: usize,
    table: usize,
    piece: usize,
}

impl AiChatView {
    /// Inline runs as words that wrap only between words (`SPEC-0138` v4 behaviour 7): inline
    /// code is a chip in the editors' font, links open after confirmation.
    fn flow(&self, runs: &[Run], counts: &mut Counts, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let words = md::words(runs);
        let mut link_ids: HashMap<usize, usize> = HashMap::new();
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_x_1()
            .gap_y_0p5()
            .children(words.into_iter().map(|word| {
                let shown: String = word.iter().map(|(_, t)| t.as_str()).collect();
                // A word longer than the line is cut at its end, never broken into characters.
                div()
                    .flex_none()
                    .max_w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .relative()
                    .semantics(Semantics::new(Role::TextRun).name(shown))
                    .children(word.into_iter().map(|(i, text)| {
                        let run = &runs[i];
                        // A piece never wraps and never shrinks: a chip that could shrink was
                        // laid out a few pixels wide with its text one character per line over
                        // the words around it (window check C1, 2026-11-15).
                        let piece = div()
                            .flex_none()
                            .whitespace_nowrap()
                            .when(run.bold, |d| d.font_weight(FontWeight::BOLD))
                            .when(run.italic, |d| d.italic());
                        if run.code {
                            return piece
                                .font_family(crate::fonts::editor_family())
                                .text_size(px(12.))
                                .px(px(4.))
                                .rounded(px(3.))
                                .bg(c(p.tree_selection_inactive))
                                .relative()
                                .semantics(Semantics::new(Role::Code).name(text.clone()))
                                .child(text)
                                .into_any_element();
                        }
                        if let Some(url) = run.link.clone() {
                            let n = *link_ids.entry(i).or_insert_with(|| {
                                counts.link += 1;
                                counts.link - 1
                            });
                            let label = md::plain(std::slice::from_ref(run));
                            counts.piece += 1;
                            return piece
                                .id(("ai-link-piece", counts.piece))
                                .text_color(c(p.link))
                                .underline()
                                .cursor_pointer()
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Link)
                                        .name(label)
                                        .description(url.clone())
                                        .test_id(format!("ai-link-{n}"))
                                        .action(AxAction::Click)
                                        .effects(&[Effect::None]),
                                )
                                .child(text)
                                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.click_link(url.clone(), cx)
                                }))
                                .into_any_element();
                        }
                        piece.child(text).into_any_element()
                    }))
            }))
    }

    /// The sideways scroll of code block `n` and, when its lines are wider than the block, what
    /// shows that they go on (window check C3): a fade at the edge that has more and a thin bar
    /// under the lines with the shown part as its thumb. The sizes are those of the last frame;
    /// when they changed the chat draws once more.
    fn overflow(
        &mut self,
        n: usize,
        cx: &mut Context<Self>,
    ) -> (gpui::ScrollHandle, Option<Vec<AnyElement>>) {
        let p = Palette::current();
        let (scroll, drawn) = self
            .code_scroll
            .entry(n)
            .or_insert_with(|| (gpui::ScrollHandle::new(), 0.))
            .clone();
        let max = f32::from(scroll.max_offset().x);
        if (max - drawn).abs() > 0.5 {
            if let Some(entry) = self.code_scroll.get_mut(&n) {
                entry.1 = max;
            }
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        if max <= 0.5 {
            return (scroll, None);
        }
        let shown = f32::from(scroll.bounds().size.width).max(1.);
        let left = (-f32::from(scroll.offset().x)).clamp(0., max);
        let total = shown + max;
        let bg: gpui::Hsla = gpui::rgb(p.background).into();
        let mut clear = bg;
        clear.a = 0.;
        let fade = |to_right: bool| {
            div()
                .absolute()
                .top_0()
                .bottom(px(4.))
                .w(px(32.))
                .when(to_right, |d| d.right_0())
                .when(!to_right, |d| d.left_0())
                .bg(gpui::linear_gradient(
                    if to_right { 90. } else { 270. },
                    gpui::linear_color_stop(clear, 0.),
                    gpui::linear_color_stop(bg, 1.),
                ))
                .into_any_element()
        };
        let mut parts = Vec::new();
        if left < max - 0.5 {
            parts.push(fade(true));
        }
        if left > 0.5 {
            parts.push(fade(false));
        }
        parts.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(4.))
                .semantics(
                    Semantics::new(Role::ScrollBar)
                        .name(t!("ai-chat-code-more"))
                        .value(t!(
                            "ai-chat-code-shown",
                            shown = format!("{shown:.0}"),
                            total = format!("{total:.0}")
                        ))
                        .test_id(format!("ai-code-more-{n}")),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .h(px(3.))
                        .left(px(shown * left / total))
                        .w(px((shown * shown / total).max(16.)))
                        .rounded(px(2.))
                        .bg(c(p.ui_dim)),
                )
                .into_any_element(),
        );
        (scroll, Some(parts))
    }

    /// One code block: a header with its language and actions, the lines in the editors' colours
    /// (`SPEC-0138` v4 behaviour 8).
    fn code_block(
        &mut self,
        language: &str,
        code: &str,
        command: Option<(usize, String)>,
        counts: &mut Counts,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let n = counts.code;
        counts.code += 1;
        let colours = self.colours_of(language, code);
        let lh = crate::fonts::editor_line_height();
        let shown = if language.is_empty() {
            "text".to_owned()
        } else {
            language.to_owned()
        };
        let copied = self.copied == Some(n);
        let (scroll, more) = self.overflow(n, cx);
        let action = |id: &str, label: &str, effect: Effect, event: fn(String) -> AiChatEvent| {
            let code = code.to_owned();
            small_button(
                gpui::ElementId::Name(format!("ai-code-{id}-{n}").into()),
                label.to_owned(),
            )
            .relative()
            .semantics(button_semantics(label, format!("ai-code-{id}-{n}"), effect))
            .on_click(
                cx.listener(move |_, _: &gpui::ClickEvent, _, cx| cx.emit(event(code.clone()))),
            )
        };
        let insert = action(
            "insert",
            &t!("ai-chat-code-insert"),
            Effect::Write,
            AiChatEvent::InsertAtCaret,
        );
        let replace = action(
            "replace",
            &t!("ai-chat-code-replace"),
            Effect::Write,
            AiChatEvent::ReplaceSelection,
        );
        let copy_code = code.to_owned();
        let apply_code = code.to_owned();
        let preview = self
            .preview
            .as_ref()
            .filter(|(b, _)| *b == n)
            .map(|(_, p)| p.clone());
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(px(6.))
            .border_1()
            .border_color(c(p.separator))
            .bg(gpui::rgb(p.background))
            .overflow_hidden()
            .relative()
            .semantics(
                Semantics::new(Role::Code)
                    .name(shown.clone())
                    .value(code.to_owned())
                    .test_id(format!("ai-code-{n}")),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py(px(2.))
                    .border_b_1()
                    .border_color(c(p.separator))
                    .bg(c(p.island))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(40.))
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(shown),
                    )
                    .child(
                        small_button(
                            gpui::ElementId::Name(format!("ai-code-copy-{n}").into()),
                            if copied {
                                t!("ai-chat-copied")
                            } else {
                                t!("common-copy")
                            },
                        )
                        .relative()
                        .semantics(button_semantics(
                            &t!("common-copy"),
                            format!("ai-code-copy-{n}"),
                            Effect::None,
                        ))
                        .on_click(cx.listener(
                            move |this, _: &gpui::ClickEvent, _, cx| this.copy(n, &copy_code, cx),
                        )),
                    )
                    .when_some(command, |d, (k, command)| {
                        // Typed into a terminal, never run (`SPEC-0313` behaviour 8).
                        d.child(
                            small_button(("ai-insert", k), t!("ai-chat-code-terminal"))
                                .relative()
                                .semantics(button_semantics(
                                    &t!("ai-chat-code-terminal"),
                                    format!("ai-insert-{k}"),
                                    Effect::None,
                                ))
                                .tip_text(
                                    format!("ai-insert-tip-{k}"),
                                    ferris_idea_ui::tooltip::Tip::plain(protected!(
                                        "ai-chat-asks-terminal"
                                    )),
                                )
                                .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                    cx.emit(AiChatEvent::InsertCommand(command.clone()))
                                })),
                        )
                    })
                    .child(insert)
                    .child(replace)
                    .child(
                        small_button(
                            gpui::ElementId::Name(format!("ai-code-apply-{n}").into()),
                            t!("ai-chat-code-apply-ask"),
                        )
                        .relative()
                        .semantics(button_semantics(
                            &t!("common-apply"),
                            format!("ai-code-apply-{n}"),
                            Effect::None,
                        ))
                        .on_click(cx.listener(
                            move |_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(AiChatEvent::PreviewApply(n, apply_code.clone()))
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .relative()
                    .child(
                        div()
                            .id(("ai-code-lines", n))
                            .track_scroll(&scroll)
                            .w_full()
                            .flex()
                            .flex_row()
                            .overflow_x_scroll()
                            .px_2()
                            .py_1()
                            .font_family(crate::fonts::editor_family())
                            .text_size(px(crate::fonts::editor_font_size()))
                            .text_color(gpui::rgb(p.text))
                            // As wide as the longest line, so the block scrolls sideways.
                            .child(div().flex_none().flex().flex_col().children(
                                code.split('\n').enumerate().map(|(i, line)| {
                                    let kinds = colours.get(i).cloned().unwrap_or_default();
                                    div()
                                        .h(px(lh))
                                        .whitespace_nowrap()
                                        .child(crate::diff_view::side_text(line, &kinds, &[], 0))
                                }),
                            )),
                    )
                    .when_some(more, |d, more| d.children(more)),
            )
            .when_some(preview, |d, preview| {
                d.child(self.preview_rows(&preview, cx))
            })
            .into_any_element()
    }

    /// The diff of the Apply preview with its buttons (`SPEC-0138` v4 behaviour 8): nothing
    /// changes before "Apply Changes".
    fn preview_rows(&self, preview: &ApplyPreview, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let after = preview.after();
        let rows = ferris_idea_vcs::side_by_side(&preview.before, &after);
        let unified = ferris_idea_vcs::unified_rows(&rows);
        let changed: Vec<usize> = unified
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kind.is_some())
            .map(|(i, _)| i)
            .collect();
        // Changed lines with two lines around them.
        let keep: std::collections::BTreeSet<usize> = changed
            .iter()
            .flat_map(|&i| i.saturating_sub(2)..(i + 3).min(unified.len()))
            .collect();
        let added = unified
            .iter()
            .filter(|r| r.kind == Some(ferris_idea_vcs::LineChangeKind::Added))
            .count();
        let deleted = unified
            .iter()
            .filter(|r| r.kind == Some(ferris_idea_vcs::LineChangeKind::Deleted))
            .count();
        let lh = crate::fonts::editor_line_height();
        let mut last = None;
        let mut lines: Vec<AnyElement> = Vec::new();
        for &i in keep.iter().take(400) {
            if last.is_some_and(|l: usize| i > l + 1) {
                lines.push(
                    div()
                        .h(px(lh))
                        .text_color(c(p.ui_dim))
                        .child("⋯")
                        .into_any_element(),
                );
            }
            last = Some(i);
            let r = &unified[i];
            let (sign, bg) = match r.kind {
                Some(ferris_idea_vcs::LineChangeKind::Added) => ("+", Some(p.diff_inserted)),
                Some(ferris_idea_vcs::LineChangeKind::Deleted) => ("−", Some(p.diff_deleted)),
                Some(_) => ("~", Some(p.diff_modified)),
                None => (" ", None),
            };
            lines.push(
                div()
                    .h(px(lh))
                    .whitespace_nowrap()
                    .flex()
                    .when_some(bg, |d, bg| d.bg(gpui::rgba((bg << 8) | 0x55)))
                    .child(
                        div()
                            .w(px(14.))
                            .flex_none()
                            .text_color(c(p.ui_muted))
                            .child(sign),
                    )
                    .child(r.text.clone())
                    .into_any_element(),
            );
        }
        let none = changed.is_empty();
        div()
            .w_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(c(p.separator))
            .relative()
            .semantics(
                Semantics::new(Role::Group)
                    .name(String::from(protected!(
                        "ai-chat-asks-apply-to",
                        file = preview.label.as_str()
                    )))
                    .value(format!("+{added} −{deleted}"))
                    .test_id("ai-apply-preview"),
            )
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(if none {
                        String::from(protected!(
                            "ai-chat-asks-apply-same",
                            file = preview.label.as_str()
                        ))
                    } else {
                        String::from(protected!(
                            "ai-chat-asks-apply-changes",
                            file = preview.label.as_str(),
                            added = added,
                            deleted = deleted
                        ))
                    }),
            )
            .child(
                div()
                    .id("ai-apply-diff")
                    .w_full()
                    .max_h(px(lh * 16.))
                    .overflow_y_scroll()
                    .px_2()
                    .font_family(crate::fonts::editor_family())
                    .text_size(px(crate::fonts::editor_font_size()))
                    .children(lines),
            )
            .children(crate::language::own_words())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .p_2()
                    .child(
                        crate::metrics::button(
                            "ai-apply-cancel",
                            String::from(protected!("ai-chat-asks-cancel")),
                            false,
                        )
                        .relative()
                        .semantics(button_semantics(
                            protected!("ai-chat-asks-cancel").as_str(),
                            "ai-apply-cancel".into(),
                            Effect::None,
                        ))
                        .on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, _, cx| {
                                this.preview = None;
                                cx.notify();
                            },
                        )),
                    )
                    .when(!none, |d| {
                        d.child(
                            crate::metrics::button(
                                "ai-apply-confirm",
                                String::from(protected!("ai-chat-asks-apply")),
                                true,
                            )
                            .relative()
                            .semantics(button_semantics(
                                protected!("ai-chat-asks-apply").as_str(),
                                "ai-apply-confirm".into(),
                                Effect::Write,
                            ))
                            .on_click(cx.listener(
                                |this, _: &gpui::ClickEvent, _, cx| {
                                    if let Some((_, preview)) = this.preview.take() {
                                        cx.emit(AiChatEvent::Apply(preview));
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The blocks of an answer (`SPEC-0138` v4 behaviour 7).
    fn blocks(
        &mut self,
        content: &str,
        counts: &mut Counts,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = Palette::current();
        let commands = ferris_idea_ai::context::command_blocks(content);
        let mut shell = 0usize;
        let mut out = Vec::new();
        for block in md::parse(content) {
            let element = match block {
                Block::Heading(level, runs) => {
                    let size = match level {
                        1 => 17.,
                        2 => 15.5,
                        3 => 14.,
                        _ => 13.,
                    };
                    div()
                        .w_full()
                        .mt(px(if level <= 2 { 6. } else { 2. }))
                        .text_size(px(size))
                        .font_weight(FontWeight::SEMIBOLD)
                        .relative()
                        .semantics(Semantics::new(Role::Heading).name(md::plain(&runs)))
                        .child(self.flow(&runs, counts, cx))
                        .into_any_element()
                }
                Block::Paragraph(runs) => div()
                    .w_full()
                    .relative()
                    .semantics(Semantics::new(Role::Paragraph).name(md::plain(&runs)))
                    .child(self.flow(&runs, counts, cx))
                    .into_any_element(),
                Block::Item(depth, marker, runs) => div()
                    .w_full()
                    .flex()
                    .ml(px(depth as f32 * 16.))
                    .relative()
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(format!("{marker} {}", md::plain(&runs))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(18.))
                            .pr_1()
                            .text_color(c(p.ui_muted))
                            .child(marker),
                    )
                    .child(div().flex_1().min_w_0().child(self.flow(&runs, counts, cx)))
                    .into_any_element(),
                Block::Quote(runs) => div()
                    .w_full()
                    .pl_2()
                    .border_l_2()
                    .border_color(c(p.separator))
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(Semantics::new(Role::Blockquote).name(md::plain(&runs)))
                    .child(self.flow(&runs, counts, cx))
                    .into_any_element(),
                Block::Rule => div()
                    .w_full()
                    .my_1()
                    .h(px(1.))
                    .bg(c(p.separator))
                    .relative()
                    .semantics(Semantics::new(Role::Splitter).name(t!("ai-chat-rule")))
                    .into_any_element(),
                Block::Code(language, code) => {
                    let is_shell = ferris_idea_ai::context::SHELL_LANGUAGES
                        .contains(&language.as_str())
                        && !code.trim().is_empty();
                    let command = if is_shell {
                        let k = shell;
                        shell += 1;
                        commands.get(k).cloned().map(|cmd| {
                            let id = counts.command;
                            counts.command += 1;
                            (id, cmd)
                        })
                    } else {
                        None
                    };
                    self.code_block(&language, &code, command, counts, cx)
                }
                Block::Table(header, rows) => {
                    let n = counts.table;
                    counts.table += 1;
                    let columns = header
                        .len()
                        .max(rows.iter().map(Vec::len).max().unwrap_or(0));
                    let row = |cells: &[Vec<Run>],
                               head: bool,
                               this: &Self,
                               counts: &mut Counts,
                               cx: &mut Context<Self>| {
                        div()
                            .w_full()
                            .flex()
                            .when(head, |d| {
                                d.bg(c(p.island)).font_weight(FontWeight::SEMIBOLD)
                            })
                            .children((0..columns).map(|k| {
                                let cell = cells.get(k).cloned().unwrap_or_default();
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px_2()
                                    .py(px(3.))
                                    .when(k > 0, |d| d.border_l_1().border_color(c(p.separator)))
                                    .relative()
                                    .semantics(Semantics::new(Role::Cell).name(md::plain(&cell)))
                                    .child(this.flow(&cell, counts, cx))
                            }))
                    };
                    let mut table = div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(c(p.separator))
                        .overflow_hidden()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Table)
                                .name(
                                    header
                                        .iter()
                                        .map(|h| md::plain(h))
                                        .collect::<Vec<_>>()
                                        .join(" | "),
                                )
                                .value(t!(
                                    "ai-chat-table-size",
                                    columns = columns,
                                    rows = rows.len()
                                ))
                                .test_id(format!("ai-table-{n}")),
                        )
                        .child(row(&header, true, self, counts, cx));
                    for r in &rows {
                        table = table.child(
                            div()
                                .border_t_1()
                                .border_color(c(p.separator))
                                .child(row(r, false, self, counts, cx)),
                        );
                    }
                    table.into_any_element()
                }
            };
            out.push(element);
        }
        out
    }

    /// The header (`SPEC-0363` behaviour 2): the title, the session switcher, the needs-you count
    /// and + (New session).
    fn header(&self, cx: &mut Context<Self>) -> Div {
        div()
            // The shared tool window header (SPEC-0061 v6 behaviour 33).
            .map(crate::metrics::panel_header)
            .min_w_0()
            .child(crate::metrics::panel_title(t!("ai-chat-title")))
            .child(self.switcher_button(cx))
            .child(self.header_actions(cx))
    }

    /// The message field of the composer, growing to [`FIELD_LINES`] rows, with `placeholder`
    /// while empty.
    fn field(&self, name: &str, placeholder: impl Into<String>, cx: &mut Context<Self>) -> Div {
        let placeholder: String = placeholder.into();
        let lines = self.field_rows.clamp(1, FIELD_LINES);
        div()
            .w_full()
            .h(px(lines as f32 * crate::fonts::editor_line_height() + 6.))
            .min_w_0()
            .overflow_hidden()
            .relative()
            .semantics(
                Semantics::new(Role::MultilineTextInput)
                    .name(name)
                    .description(placeholder.clone())
                    .test_id("ai-question")
                    .action(AxAction::Click)
                    .effects(&[Effect::None])
                    // Enter sends, as the button does (SPEC-0319 behaviour 56f).
                    .takes(EDITING, KeyDoes::Effects(vec![Effect::None]))
                    .takes(&["enter"], KeyDoes::Effects(vec![Effect::Http])),
            )
            .child(crate::field_hint::with_hint(&self.input, placeholder, cx))
    }

    /// The chips row of the field: "+", the offered file and the waiting chips (`SPEC-0138` v4
    /// behaviour 9, `SPEC-0313` behaviour 1).
    fn chips_row(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let chips = self.chips();
        let offered = self
            .suggestion
            .clone()
            .filter(|s| !self.attachments.iter().any(|a| a.label == *s));
        let on = self.context_on;
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                small_button("ai-add", "+")
                    .w(px(20.))
                    .justify_center()
                    .border_1()
                    .border_color(c(p.separator))
                    .track_focus(&self.menu.attach)
                    .focus(|b| b.border_color(c(p.ui_text)))
                    .when(self.adding, |d| d.bg(c(p.tree_hover)))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(t!("ai-chat-attach"))
                            .test_id("ai-add")
                            .expanded(self.adding)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .tip_text(
                        "ai-add-tip",
                        ferris_idea_ui::tooltip::Tip::plain(t!("ai-chat-attach-tip")),
                    )
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.toggle_adding(cx)),
                    ),
            )
            .when_some(offered, |d, label| {
                d.child(
                    div()
                        .id("ai-context")
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(px(20.))
                        .px_2()
                        .rounded(px(4.))
                        .border_1()
                        .text_xs()
                        .max_w_full()
                        .cursor_pointer()
                        .when(on, |d| d.border_color(c(p.focus)).text_color(c(p.ui_text)))
                        .when(!on, |d| {
                            d.border_dashed()
                                .border_color(c(p.separator))
                                .text_color(c(p.ui_muted))
                        })
                        .relative()
                        .semantics(
                            Semantics::new(Role::CheckBox)
                                .name(label.clone())
                                .checked(on)
                                .test_id("ai-context")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .tip_text(
                            "ai-context-tip",
                            ferris_idea_ui::tooltip::Tip::plain(if on {
                                protected!("ai-chat-asks-context-on")
                            } else {
                                protected!("ai-chat-asks-context-off")
                            }),
                        )
                        .child(if on { "✓" } else { "+" })
                        .child(div().min_w_0().truncate().child(label))
                        .on_click(
                            cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.toggle_context(cx)
                            }),
                        ),
                )
            })
            .children(chips.into_iter().enumerate().map(|(i, chip)| {
                div()
                    .id(("ai-chip", i))
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(20.))
                    .px_2()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(p.focus))
                    .text_xs()
                    // A long chip stays inside the chat's width; its × stays visible
                    // (hand test 213: it was cut off with the rest of the line).
                    .max_w_full()
                    .child(div().flex_1().min_w_0().truncate().child(chip))
                    .child(
                        div()
                            .id(("ai-chip-remove", i))
                            .flex_none()
                            .relative()
                            .semantics(button_semantics(
                                &t!("ai-chat-attachment-remove"),
                                format!("ai-chip-remove-{i}"),
                                Effect::None,
                            ))
                            .cursor_pointer()
                            .text_color(c(p.ui_muted))
                            .child("×")
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.remove_attachment(i, cx)
                            })),
                    )
            }))
    }

    /// The "+" list (`SPEC-0138` v4 behaviour 9).
    fn add_list(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let list = div()
            .w_full()
            .flex()
            .flex_col()
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(c(p.popup_border))
            .bg(c(p.popup));
        // After Commit…: the newest commits, one click attaches one (SPEC-0313 v3 behaviour 11).
        if let Some(commits) = &self.commits {
            return list.children(commits.iter().enumerate().map(|(i, (hash, subject))| {
                let hash = hash.clone();
                let name = format!("{hash} {subject}");
                let row = div()
                    .id(("ai-add-commit", i))
                    .px_2()
                    .py(px(3.))
                    .flex()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(p.tree_hover)))
                    .relative()
                    .semantics(
                        Semantics::new(Role::MenuItem)
                            .name(name)
                            .test_id(format!("ai-add-commit-{i}"))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(c(p.ui_dim))
                            .child(hash.clone()),
                    )
                    .child(div().min_w_0().truncate().child(subject.clone()));
                self.attach_row(format!("ai-add-commit-{i}"), row)
                    .on_choose(cx, move |this, _, cx| {
                        this.adding = false;
                        this.commits = None;
                        cx.emit(AiChatEvent::AttachCommit(hash.clone()));
                        cx.notify();
                    })
            }));
        }
        list.children(AttachKind::ALL.into_iter().map(|kind| {
            let row = div()
                .id(gpui::ElementId::Name(
                    format!("ai-add-{}", kind.id()).into(),
                ))
                .px_2()
                .py(px(3.))
                .cursor_pointer()
                .hover(|s| s.bg(c(p.tree_hover)))
                .relative()
                .semantics(
                    Semantics::new(Role::MenuItem)
                        .name(kind.label())
                        .test_id(format!("ai-add-{}", kind.id()))
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(kind.label());
            self.attach_row(format!("ai-add-{}", kind.id()), row)
                .on_choose(cx, move |this, _, cx| {
                    this.adding = false;
                    cx.emit(AiChatEvent::Attach(kind));
                    cx.notify();
                })
        }))
    }

    fn attach_row(&self, id: String, row: Stateful<Div>) -> menu_keys::MenuRow<'_> {
        menu_keys::MenuRow {
            view: self,
            id,
            row,
            person: false,
        }
    }
}

/// What the chat uses, by kind; the window words it (`SPEC-0369`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum ChatModel {
    NotSetUp,
    Off,
    ClaudePlan,
    /// Claude Code is chosen and not signed in.
    SignedOut,
    /// Claude over the API, by the model's name.
    ApiKey(String),
    /// A model on this computer.
    Local(String),
    /// Any other model or program.
    Named(String),
}

impl ChatModel {
    /// The words of the header.
    fn label(&self) -> String {
        match self {
            ChatModel::NotSetUp => t!("ai-chat-model-none"),
            ChatModel::Off => t!("ai-chat-model-off"),
            ChatModel::ClaudePlan => t!("ai-chat-model-plan"),
            // not-shown: the name of a product
            ChatModel::SignedOut => "Claude ⚠".to_owned(),
            ChatModel::ApiKey(model) => t!("ai-chat-model-key", model = model.as_str()),
            ChatModel::Local(model) => t!("ai-chat-model-local", model = model.as_str()),
            ChatModel::Named(model) => model.clone(),
        }
    }

    /// The model or service alone, without "· local" or "· your plan".
    fn service(&self) -> String {
        match self {
            // not-shown: the name of a product
            ChatModel::ClaudePlan => "Claude".to_owned(),
            ChatModel::ApiKey(model) | ChatModel::Local(model) => model.clone(),
            other => other.label(),
        }
    }

    /// The English label the list of sessions keeps: agents read it too.
    fn for_registry(&self) -> String {
        ferris_idea_i18n::in_english(|| self.label())
    }
}

/// The chat's state in the header and the details of its tooltip (`SPEC-0363` v1.6 behaviour 2):
/// one state, never "Off" beside a connection.
fn chat_model(cx: &App) -> (ChatModel, Vec<String>) {
    use ferris_idea_ai::setup::ChatUses;
    let ai = crate::appearance::ide_settings(cx).ai;
    let not_set_up = || (ChatModel::NotSetUp, vec![t!("ai-chat-choose")]);
    if !ai.enabled {
        return (ChatModel::Off, vec![t!("ai-chat-model-off-why")]);
    }
    let model = ai.model.trim().to_owned();
    let endpoint = ai.endpoint.trim().to_owned();
    match ChatUses::of(&ai) {
        ChatUses::NotSetUp => not_set_up(),
        ChatUses::ClaudePlan => {
            let check = ferris_idea_ai::claude_plan::latest(&ai.claude_program).map(|s| s.check);
            let plan = check
                .as_ref()
                .and_then(|c| c.sign_in.as_ref())
                .and_then(|s| match &s.state {
                    ferris_idea_ai::claude_plan::SignInState::Plan(name) => Some(name.clone()),
                    _ => None,
                });
            match (&check, plan) {
                (Some(c), Some(name)) => {
                    let version = match &c.version {
                        Some(Ok(v)) => Some(v.to_string()),
                        _ => None,
                    };
                    let through = match (version, name) {
                        (None, None) => t!("ai-chat-model-through-plan"),
                        (Some(v), None) => t!("ai-chat-model-through-version", version = v),
                        (None, Some(n)) => t!("ai-chat-model-through-named", plan = n),
                        (Some(v), Some(n)) => {
                            t!("ai-chat-model-through-both", version = v, plan = n)
                        }
                    };
                    (ChatModel::ClaudePlan, vec![through])
                }
                (Some(_), None) => (
                    ChatModel::SignedOut,
                    vec![t!("ai-chat-model-signed-out")],
                ),
                (None, _) => (
                    ChatModel::ClaudePlan,
                    vec![t!("ai-chat-model-through-plan")],
                ),
            }
        }
        ChatUses::ClaudeApiKey
            // not-shown: compared with the name of a provider
            if ferris_idea_ai::provider_of(&endpoint) == Some("Anthropic") && !model.is_empty() =>
        {
            (ChatModel::ApiKey(model), vec![endpoint])
        }
        ChatUses::ClaudeApiKey => not_set_up(),
        ChatUses::Codex | ChatUses::Gemini => {
            let cli = ferris_idea_ai::subscription::Cli::from_id(&ai.subscription);
            let name = cli.map_or("", |c| c.name());
            (
                ChatModel::Named(if model.is_empty() {
                    name.to_owned()
                } else {
                    model
                }),
                vec![t!("ai-chat-model-through", name = name)],
            )
        }
        ChatUses::Endpoint if model.is_empty() => not_set_up(),
        ChatUses::Endpoint => {
            let local = ferris_idea_ai::providers::endpoint_is_loopback(&endpoint);
            (
                if local {
                    ChatModel::Local(model)
                } else {
                    ChatModel::Named(model)
                },
                vec![endpoint],
            )
        }
    }
}

impl AiChatView {
    /// The panel of [`not_ready`]: a heading, a sentence and one button.
    fn not_ready_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (heading, sentence, button, _) = not_ready(cx)?;
        let p = Palette::current();
        Some(
            div()
                .p_3()
                .flex_none()
                .flex()
                .flex_col()
                .gap_2()
                .relative()
                .semantics(
                    Semantics::new(Role::Group)
                        .name(heading.clone())
                        .test_id("ai-chat-not-ready"),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
                .when_some(sentence, |d, s| {
                    d.child(div().text_color(c(p.ui_muted)).child(s))
                })
                .child(
                    div().flex().child(
                        crate::metrics::button("ai-chat-not-ready-fix", button.clone(), true)
                            .track_focus(&self.menu.fix)
                            .focus(|s| s.border_color(c(p.ui_text)))
                            .relative()
                            .semantics(button_semantics(
                                &button,
                                "ai-chat-not-ready-fix".into(),
                                Effect::None,
                            ))
                            .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                if let Some((_, _, _, e)) = not_ready(cx) {
                                    cx.emit(e);
                                }
                            })),
                    ),
                )
                .into_any_element(),
        )
    }
}

impl AiChatView {
    /// The sheet Connect the Claude Agent over the window, while open (`SPEC-0368` v2.5
    /// behaviour 39a).
    fn token_sheet(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self
            .agents
            .clone()
            .and_then(|a| a.update(cx, |a, cx| a.claude_token_card(cx)))?;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .p_3()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x0000_0066))
                .occlude()
                .child(sheet)
                .into_any_element(),
        )
    }
}

/// What replaces the composer of a chat that cannot answer now (`SPEC-0363` v1.6 behaviour 2):
/// the heading, the sentence, the button and what it does.
fn not_ready(cx: &App) -> Option<(String, Option<String>, String, AiChatEvent)> {
    let ai = crate::appearance::ide_settings(cx).ai;
    if !ai.enabled {
        return Some((
            t!("ai-chat-off"),
            Some(protected!("ai-chat-asks-nothing-sent").into()),
            t!("ai-chat-open-settings"),
            AiChatEvent::OpenAiSettings(crate::AiRow::UseAiFeatures),
        ));
    }
    if AiChatView::chat_blocked(&ai).is_some() || chat_model(cx).0 == ChatModel::NotSetUp {
        return Some((
            t!("ai-chat-choose"),
            None,
            t!("ai-chat-open-settings"),
            AiChatEvent::OpenAiSettings(crate::AiRow::ChatUses),
        ));
    }
    (chat_model(cx).0 == ChatModel::SignedOut).then(|| {
        (
            t!("ai-chat-sign-in"),
            None,
            protected!("rights-ai-sign-in").into(),
            AiChatEvent::ClaudeSignIn,
        )
    })
}

impl AiChatView {
    /// Whether the keyboard is anywhere in the window.
    pub(crate) fn has_keyboard(&self, window: &Window, cx: &gpui::App) -> bool {
        self.focus.contains_focused(window, cx)
    }
}

impl Render for AiChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // An agent session or the Claude Code start card in the same frame as a chat
        // (`SPEC-0363` behaviour 1): transcript, what it needs of the person, status line,
        // composer.
        self.menu.begin();
        self.field_rows = self.input.update(cx, |f, _| f.wrapped_rows(window));
        let popup = self.popup_layer(cx);
        if self.shown != self.chat_id {
            self.menu.settle(window, cx);
            // A confined terminal just started is shown without a message field: the window itself
            // has the keys then (behaviour 69).
            let home = self.home(cx);
            let confined = self
                .agents
                .as_ref()
                .is_some_and(|a| a.read(cx).confined_screen(&self.shown).is_some());
            if confined && self.input.read(cx).focus().is_focused(window) {
                window.focus(&home, cx);
            }
            let (items, agents, composer) = self.agent_parts(cx);
            let dock = self.dock(window, cx);
            let usage = self.usage_lines(cx);
            let status = self.status_line(cx);
            let queued = self.queue_list(cx);
            return div()
                .id("ai-chat")
                .key_context("AiChat")
                .capture_key_down(cx.listener(Self::on_key))
                .track_focus(&self.focus)
                .size_full()
                .min_w_0()
                .flex()
                .flex_col()
                .child(self.header(cx))
                .children(popup)
                .children(self.needs_you_banner(cx))
                .child(self.transcript(items, cx))
                .children(agents)
                .children(self.plan_limit_line(cx))
                .children(self.led_line(false))
                .children(dock)
                .children(usage)
                .children(status)
                .children(queued)
                .child(composer)
                .relative()
                .children(self.token_sheet(cx))
                .into_any_element();
        }
        let p = Palette::current();
        let ai = crate::appearance::ide_settings(cx).ai;
        // Sharing ends when the assistant is switched off (`SPEC-0313` behaviour 5).
        if !ai.enabled && !self.shared.is_empty() {
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |this, cx| this.unshare_all(cx));
            })
            .detach();
        }
        // The offered file follows the active editor; another one starts as suggested again.
        let offered = self.source.as_ref().and_then(|s| (s.label)(cx));
        if offered != self.suggestion {
            self.suggestion = offered;
            self.context_on = false;
        }
        let messages = self.messages.clone();
        let busy_now = self.busy;
        let sharing = self.shared_names(cx);
        let mut counts = Counts::default();
        let empty = self.question(cx).trim().is_empty();
        let last = messages.len().saturating_sub(1);
        self.follow_content(
            (
                messages.len(),
                messages.last().map_or(0, |m| m.content.len()),
            ),
            Vec::new(),
        );
        let mut conversation: Vec<AnyElement> = Vec::new();
        for (i, m) in messages.iter().enumerate() {
            if m.role == "user" {
                let asked = self.asked.get(&i).cloned().unwrap_or(Asked {
                    chips: Vec::new(),
                    question: m.content.clone(),
                });
                conversation.push(
                    div()
                        .w_full()
                        .flex()
                        .justify_end()
                        .child(
                            div()
                                .max_w(gpui::relative(0.88))
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .px_3()
                                .py_2()
                                .rounded(px(10.))
                                .bg(c(p.tree_selection_inactive))
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Article)
                                        .name(t!("ai-chat-you"))
                                        .value(asked.question.clone())
                                        .test_id(format!("ai-message-{i}")),
                                )
                                .when(!asked.chips.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1()
                                            .text_xs()
                                            .text_color(c(p.ui_muted))
                                            .children(asked.chips.iter().map(|chip| {
                                                div()
                                                    .px_1()
                                                    .rounded(px(3.))
                                                    .border_1()
                                                    .border_color(c(p.separator))
                                                    .child(format!("📎 {chip}"))
                                            })),
                                    )
                                })
                                .children(self.blocks(&asked.question, &mut counts, cx)),
                        )
                        .into_any_element(),
                );
            } else {
                let arriving = self.busy && i == last;
                let raw = m.content.clone();
                let has_text = !raw.is_empty();
                let blocks = self.blocks(&m.content, &mut counts, cx);
                conversation.push(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Article)
                                .name("AI")
                                .value(raw.clone())
                                .busy(arriving)
                                .test_id(format!("ai-message-{i}")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(c(p.ui_dim))
                                .child(div().flex_1().child(t!("ai-chat-assistant")))
                                .when(!arriving && has_text, |d| {
                                    d.child(
                                        small_button(("ai-copy-answer", i), t!("common-copy"))
                                            .text_color(c(p.ui_dim))
                                            .relative()
                                            .semantics(button_semantics(
                                                &t!("ai-chat-copy-answer"),
                                                format!("ai-copy-answer-{i}"),
                                                Effect::None,
                                            ))
                                            .on_click(cx.listener(
                                                move |this, _: &gpui::ClickEvent, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(raw.clone()),
                                                    );
                                                    this.info = Some(t!("ai-chat-copied-answer"));
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                })
                                // The newest answer can be asked again; the kept ones are
                                // stepped through (SPEC-0138 v6 behaviour 12).
                                .when(i == last && !arriving && self.answers.len() > 1, |d| {
                                    let (n, at) = (self.answers.len(), self.shown_answer);
                                    d.child(
                                        small_button("ai-answer-previous", "‹")
                                            .text_color(c(p.ui_dim))
                                            .relative()
                                            .semantics(button_semantics(
                                                &t!("ai-chat-answer-previous"),
                                                "ai-answer-previous".into(),
                                                Effect::None,
                                            ))
                                            .on_click(cx.listener(
                                                |this, _: &gpui::ClickEvent, _, cx| {
                                                    this.show_answer(-1, cx)
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .semantics(
                                                Semantics::new(Role::Status)
                                                    .name(format!("{} / {n}", at + 1))
                                                    .test_id("ai-answer-variant"),
                                            )
                                            .child(format!("{} / {n}", at + 1)),
                                    )
                                    .child(
                                        small_button("ai-answer-next", "›")
                                            .text_color(c(p.ui_dim))
                                            .relative()
                                            .semantics(button_semantics(
                                                &t!("ai-chat-answer-next"),
                                                "ai-answer-next".into(),
                                                Effect::None,
                                            ))
                                            .on_click(cx.listener(
                                                |this, _: &gpui::ClickEvent, _, cx| {
                                                    this.show_answer(1, cx)
                                                },
                                            )),
                                    )
                                })
                                .when(i == last && !arriving && has_text, |d| {
                                    d.child(self.regenerate_button(cx))
                                }),
                        )
                        .children(blocks)
                        .into_any_element(),
                );
            }
        }
        let busy = self.busy;
        let add_list = self.adding.then(|| self.add_list(cx));
        self.menu.settle(window, cx);
        let queues = self.queues_now();
        let send = if queues {
            t!("ai-chat-queue")
        } else {
            t!("ai-chat-send")
        };
        div()
            .id("ai-chat")
            .key_context("AiChat")
            .capture_key_down(cx.listener(Self::on_key))
            .track_focus(&self.focus)
            .size_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .children(popup)
            .children(self.needs_you_banner(cx))
            // A Claude plan session waiting for its configuration question (SPEC-0368 b. 23).
            .children(
                self.agents
                    .clone()
                    .and_then(|a| a.update(cx, |a, cx| a.claude_question_card(window, cx))),
            )
            .children(self.plan_limit_line(cx))
            .children(self.led_line(false))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    // How to ask and what is offered, while there is a composer to do it with.
                    .when(messages.is_empty() && not_ready(cx).is_none(), |d| {
                        d.child(
                            div()
                                .pt_4()
                                .text_color(c(p.ui_muted))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(t!("ai-chat-ask-heading"))
                                .child(
                                    div()
                                        .text_xs()
                                        .child(String::from(protected!("ai-chat-asks-offered"))),
                                ),
                        )
                    })
                    .children(conversation)
                    .when_some(
                        self.error.as_deref().map(crate::crate_words::said),
                        |d, e| {
                            d.child(
                                div()
                                    .text_color(c(p.status_text(crate::palette::Status::Error)))
                                    .relative()
                                    .semantics(
                                        Semantics::new(Role::Status)
                                            .name(e.clone())
                                            .test_id("ai-error"),
                                    )
                                    .child(e),
                            )
                        },
                    )
                    // The newest question got no answer: it can be asked again (SPEC-0138 v6
                    // behaviour 12).
                    .when(
                        !busy_now && messages.last().is_some_and(|m| m.role == "user"),
                        |d| d.child(div().flex().child(self.regenerate_button(cx))),
                    )
                    .map(|d| self.transcript(vec![d.into_any_element()], cx)),
            )
            .when_some(self.pending_link.clone(), |d, url| {
                let ok = md::openable(&url);
                d.child(
                    div()
                        .mx_2()
                        .mb_1()
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c(p.separator))
                        .bg(c(p.island))
                        .relative()
                        .semantics(
                            Semantics::new(Role::Group)
                                .name(String::from(protected!("ai-chat-asks-link")))
                                .value(url.clone())
                                .test_id("ai-link-confirm"),
                        )
                        .child(div().text_xs().child(if ok {
                            String::from(protected!("ai-chat-asks-link-open"))
                        } else {
                            String::from(protected!("ai-chat-asks-link-refused"))
                        }))
                        .child(div().text_xs().text_color(c(p.ui_muted)).child(url))
                        .children(crate::language::own_words())
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    crate::metrics::button(
                                        "ai-link-cancel",
                                        String::from(protected!("ai-chat-asks-cancel")),
                                        false,
                                    )
                                    .relative()
                                    .semantics(button_semantics(
                                        protected!("ai-chat-asks-cancel").as_str(),
                                        "ai-link-cancel".into(),
                                        Effect::None,
                                    ))
                                    .on_click(cx.listener(
                                        |this, _: &gpui::ClickEvent, _, cx| {
                                            this.pending_link = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .when(ok, |d| {
                                    d.child(
                                        crate::metrics::button(
                                            "ai-link-open",
                                            String::from(protected!("ai-chat-asks-open")),
                                            true,
                                        )
                                        .relative()
                                        .semantics(button_semantics(
                                            protected!("ai-chat-asks-open").as_str(),
                                            "ai-link-open".into(),
                                            Effect::None,
                                        ))
                                        .on_click(
                                            cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                                this.open_link(cx)
                                            }),
                                        ),
                                    )
                                }),
                        ),
                )
            })
            .when(!sharing.is_empty(), |d| {
                d.child(
                    div()
                        .px_3()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(String::from(protected!(
                            "ai-chat-asks-sharing",
                            tabs = sharing
                                .iter()
                                .map(|n| format!("\"{n}\""))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))),
                )
            })
            .children(add_list.map(|list| div().px_2().pb_1().child(list)))
            // The status line while an answer streams, with Stop (`SPEC-0363` behaviour 22).
            .children(self.status_line(cx))
            // The prompt queue (`SPEC-0363` behaviour 50).
            .children(self.queue_list(cx))
            // While the chat cannot answer, a panel with the fix in place of the composer, so
            // there is no Send that cannot send (`SPEC-0363` v1.6 behaviour 2).
            .children(self.not_ready_panel(cx))
            // The field: chips, the question over several lines, Send (`SPEC-0138` v4
            // behaviour 11).
            .when(not_ready(cx).is_none(), |d| {
                d.child(
                    div().p_2().flex_none().child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c(p.field_border()))
                            .bg(gpui::rgb(p.background))
                            .child(self.chips_row(cx))
                            .child(self.field(
                                &t!("ai-chat-question"),
                                t!("ai-chat-question-hint"),
                                cx,
                            ))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(c(p.ui_dim))
                                            .child(match &self.info {
                                                Some(info) => info.clone(),
                                                None if queues => t!("ai-chat-keys-queue"),
                                                None => t!("ai-chat-keys-send"),
                                            }),
                                    )
                                    .child(
                                        crate::metrics::button("ai-send", send.clone(), true)
                                            .when((busy && !queues) || empty, |d| d.opacity(0.5))
                                            .relative()
                                            .semantics(
                                                Semantics::new(Role::Button)
                                                    .name(send)
                                                    .test_id("ai-send")
                                                    .enabled((!busy || queues) && !empty)
                                                    .action(AxAction::Click)
                                                    .effects(&[Effect::Http]),
                                            )
                                            .on_click(cx.listener(
                                                |this, _: &gpui::ClickEvent, _, cx| this.enter(cx),
                                            )),
                                    ),
                            ),
                    ),
                )
            })
            .relative()
            .children(self.token_sheet(cx))
            .into_any_element()
    }
}
