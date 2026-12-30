//! The AI chat and what the person hands it from the terminal, the Run tool window, the Problems
//! tool window and the Git diff (`SPEC-0138`, `SPEC-0313`): chips, Explain with AI, sharing a
//! terminal tab, and typing a suggested command into a terminal without running it.

use ferris_idea_ai::Attachment;
use ferris_idea_ai::context::{self as ai_context, Source};
use gpui::{App, AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::TerminalView;
use crate::context_menu as model;

impl WorkbenchView {
    /// The chat, created on first use with its events wired (`SPEC-0138` behaviour 4).
    pub(super) fn ensure_ai_chat(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<crate::AiChatView> {
        if let Some(v) = &self.ai_chat {
            return v.clone();
        }
        let root = self.root.clone();
        let view = cx.new(|cx| crate::AiChatView::new(root, cx));
        // The current file offered as a context chip (`SPEC-0138` v4 behaviour 9): its label on
        // every frame, its text only when the question goes with the chip on.
        let (a, b) = (cx.entity().downgrade(), cx.entity().downgrade());
        view.update(cx, |v, _| {
            v.set_context_source(crate::ai_chat_view::ContextSource {
                label: std::rc::Rc::new(move |cx: &App| {
                    a.upgrade().and_then(|w| w.read(cx).ai_offered_label(cx))
                }),
                attachment: std::rc::Rc::new(move |cx: &App| {
                    b.upgrade()
                        .and_then(|w| w.read(cx).ai_attachment_of(None, cx))
                }),
            })
        });
        self._ai_chat_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, chat, event: &crate::AiChatEvent, window, cx| match event {
                crate::AiChatEvent::Hide => {
                    this.show_ai_chat = false;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                crate::AiChatEvent::FocusEditor => this.focus_active(window, cx),
                crate::AiChatEvent::InsertCommand(command) => {
                    this.ai_insert_command(command, window, cx)
                }
                crate::AiChatEvent::InsertAtCaret(code) => {
                    this.ai_insert_code(chat, code, false, window, cx)
                }
                crate::AiChatEvent::ReplaceSelection(code) => {
                    this.ai_insert_code(chat, code, true, window, cx)
                }
                crate::AiChatEvent::PreviewApply(block, code) => {
                    this.ai_preview_apply(chat, *block, code, cx)
                }
                crate::AiChatEvent::Apply(preview) => this.ai_apply(chat, preview, window, cx),
                crate::AiChatEvent::Attach(kind) => this.ai_attach_kind(chat, *kind, window, cx),
                // SPEC-0313 v3 behaviour 11: `@` chooses a file, "+" › Commit… lists commits.
                crate::AiChatEvent::Mention => this.ai_attach_everywhere(
                    crate::everywhere_model::Filter::Files,
                    true,
                    window,
                    cx,
                ),
                crate::AiChatEvent::AttachCommit(hash) => {
                    this.ai_attach_commit(chat, hash, window, cx)
                }
                crate::AiChatEvent::OpenFile(path) => {
                    // A file of the workspace the agent's turn changed (`SPEC-0357` behaviour 11).
                    if path.starts_with(&this.root) {
                        this.open(path, window, cx);
                    }
                }
                // SPEC-0363 v1.6 behaviour 3: an item that cannot be used opens its fix.
                crate::AiChatEvent::OpenAiSettings(row) => {
                    this.open_settings(crate::settings_model::Page::Ai, window, cx);
                    if let Some(v) = this.settings_dialog() {
                        v.update(cx, |v, cx| v.select_ai_row(*row, cx));
                    }
                }
                crate::AiChatEvent::ClaudeSignIn => {
                    this.open_settings(crate::settings_model::Page::Ai, window, cx);
                    if let Some(v) = this.settings_dialog() {
                        v.update(cx, |v, cx| {
                            v.select_ai_row(crate::AiRow::Claude, cx);
                            v.claude_sign_in(cx);
                        });
                    }
                }
                // Claude Code as a terminal agent (`SPEC-0357` v2 behaviours 13–18).
                crate::AiChatEvent::Agents(event) => match event {
                    crate::agents_view::AgentsEvent::StartClaudeCode { mode, model } => {
                        let started =
                            this.start_claude_code_agent(*mode, model.clone(), window, cx);
                        if let Some(agents) = chat.read(cx).agents_view() {
                            agents.update(cx, |a, cx| a.started_claude_code(started, cx));
                        }
                    }
                    // Continue a session of an earlier run (`SPEC-0357` v3 behaviour 25).
                    crate::agents_view::AgentsEvent::ResumeClaudeCode(session) => {
                        let saved = this
                            .terminal_agents()
                            .resumable()
                            .into_iter()
                            .find(|r| &r.session == session);
                        let started = match saved {
                            Some(r) => this.resume_claude_code_agent(
                                ferris_idea_core::terminal_agents::Mode::from_arg(&r.mode)
                                    .unwrap_or(ferris_idea_core::terminal_agents::Mode::Manual),
                                r.model.clone(),
                                Some(&r.session),
                                window,
                                cx,
                            ),
                            None => Err("that session is no longer offered".into()),
                        };
                        if let Some(agents) = chat.read(cx).agents_view() {
                            agents.update(cx, |a, cx| a.started_claude_code(started, cx));
                        }
                    }
                    crate::agents_view::AgentsEvent::StopTerminal(id) => {
                        this.stop_claude_code_agent(id, cx)
                    }
                    crate::agents_view::AgentsEvent::ShowTerminal(id) => {
                        this.show_claude_code_agent(id, window, cx)
                    }
                    // The open file or the selection as context of the next prompt
                    // (`SPEC-0348` v3 behaviour 37).
                    crate::agents_view::AgentsEvent::AttachContext(kind) => {
                        let attached = this.agent_context(*kind, cx);
                        if let Some(agents) = chat.read(cx).agents_view() {
                            agents.update(cx, |a, cx| match attached {
                                Ok((label, text)) => a.add_context(label, text, cx),
                                Err(e) => a.set_note(e, cx),
                            });
                        }
                    }
                    crate::agents_view::AgentsEvent::OpenTokenTerminal => {
                        let ai = crate::appearance::ide_settings(cx).ai;
                        let command = ferris_idea_ai::claude_plan::find(&ai.claude_program)
                            .map(|p| ferris_idea_ai::claude_plan::setup_token_command(&p.path))
                            .unwrap_or_else(|_| crate::claude_token::SETUP_COMMAND.to_owned());
                        this.step_settings_aside(cx);
                        this.open_private_terminal(&command, window, cx)
                    }
                    crate::agents_view::AgentsEvent::CloseTokenTerminal => {
                        this.close_private_terminals(window, cx)
                    }
                    crate::agents_view::AgentsEvent::OpenFile(_)
                    | crate::agents_view::AgentsEvent::Started(_) => {}
                },
                crate::AiChatEvent::OpenAgentLog { id, name } => {
                    this.open_agent_log(id, name, window, cx)
                }
                crate::AiChatEvent::ReviewTurn {
                    id,
                    name,
                    turn,
                    path,
                } => this.review_agent_turn(id, name, *turn, path.as_deref(), window, cx),
                crate::AiChatEvent::OpenSettingsFile(file) => {
                    if file.is_file() {
                        this.open(file, window, cx);
                    } else {
                        this.status = Some(format!("{} does not exist yet", file.display()));
                        cx.notify();
                    }
                }
                // The stripe badge and the status bar entry follow the count (`SPEC-0363`
                // behaviours 16, 19).
                crate::AiChatEvent::NeedsYou => cx.notify(),
                crate::AiChatEvent::OpenInbox => this.open_inbox(window, cx),
                crate::AiChatEvent::OpenTarget(target) => {
                    this.open_inbox_target(target.clone(), window, cx)
                }
                crate::AiChatEvent::OpenLink(url) => {
                    // Only addresses the person confirmed, and only http and https (behaviour 7).
                    if crate::ai_markdown::openable(url) {
                        cx.open_url(url);
                        this.opened_urls.push(url.clone());
                        this.status = Some(format!("Opened {url}"));
                        cx.notify();
                    }
                }
            },
        ));
        // Notifications only while the project window has no focus (`SPEC-0363` behaviour 20).
        let active = window.is_window_active();
        view.update(cx, |v, _| v.set_ide_focused(active));
        let chat = view.downgrade();
        self._ai_chat_activation =
            Some(cx.observe_window_activation(window, move |_, window, cx| {
                let active = window.is_window_active();
                let _ = chat.update(cx, |v, _| v.set_ide_focused(active));
            }));
        self.ai_chat = Some(view.clone());
        view
    }

    /// The number on the AI Chat stripe button (`SPEC-0363` behaviour 16).
    pub(super) fn stripe_badge(
        &self,
        w: ferris_idea_ui::tool_windows::ToolWindow,
        cx: &App,
    ) -> Option<ferris_idea_ui::tool_windows::Badge> {
        if w != ferris_idea_ui::tool_windows::ToolWindow::AiChat {
            return None;
        }
        let n = self.ai_chat.as_ref()?.read(cx).needs_you_count();
        ferris_idea_ui::tool_windows::Badge::of(w, n, &crate::ai_chat_view::needs_you_words(n))
    }

    /// The badge drawn on a stripe button: a small number at its top right corner.
    pub(super) fn stripe_badge_element(
        badge: &ferris_idea_ui::tool_windows::Badge,
        w: ferris_idea_ui::tool_windows::ToolWindow,
    ) -> gpui::AnyElement {
        use crate::semantics::{Annotated, Role, Semantics};
        use gpui::{FontWeight, div, prelude::*, px};
        let p = crate::palette::Palette::current();
        div()
            .absolute()
            .top(px(1.))
            .right(px(1.))
            .min_w(px(14.))
            .h(px(14.))
            .px(px(3.))
            .rounded(px(7.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.))
            .font_weight(FontWeight::BOLD)
            .bg(super::c(p.status_text(crate::palette::Status::Warning)))
            .text_color(super::c(p.island))
            .relative()
            .semantics(
                Semantics::new(Role::Status)
                    .name(badge.says.clone())
                    .test_id(format!("stripe-badge-{}", w.id())),
            )
            .child(badge.text())
            .into_any_element()
    }

    /// "⛉ 2 sessions need you" in the status bar while the AI Chat window is hidden; a click
    /// opens it on the oldest of them (`SPEC-0363` behaviour 19).
    pub(super) fn ai_needs_you_widget(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
        use gpui::{div, prelude::*};
        if self.show_ai_chat {
            return None;
        }
        let n = self.ai_chat.as_ref()?.read(cx).needs_you();
        if n == 0 {
            return None;
        }
        let words = crate::ai_chat_view::needs_you_words(n);
        let p = crate::palette::Palette::current();
        Some(
            div()
                .id("ai-needs-you-widget")
                .map(super::status_widget)
                .text_color(super::c(p.status_text(crate::palette::Status::Warning)))
                .child(format!("⛉ {words}"))
                .semantics(
                    Semantics::new(Role::Button)
                        .name(words)
                        .test_id("ai-needs-you-widget")
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                    this.show_ai_chat(false, window, cx);
                    if let Some(chat) = this.ai_chat.clone() {
                        chat.update(cx, |v, cx| {
                            v.go_to_needs_you(true, Some(window), cx);
                        });
                    }
                }))
                .into_any_element(),
        )
    }

    /// Opens the agent inbox over the editor area (`SPEC-0363` behaviour 59; Find Action
    /// `FerrisIDEA.AgentInbox`, the switcher's "Open inbox (N)", ⋯ › Open inbox).
    pub fn open_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let inbox = match self.inbox.clone() {
            Some(v) => v,
            None => {
                let root = self.root.clone();
                let v = cx.new(|cx| crate::inbox_view::InboxView::new(root, cx));
                self._inbox_events = Some(cx.subscribe_in(
                    &v,
                    window,
                    |this, _, event: &crate::inbox_view::InboxEvent, window, cx| {
                        match event {
                            crate::inbox_view::InboxEvent::Open(target) => {
                                this.open_inbox_target(target.clone(), window, cx)
                            }
                            crate::inbox_view::InboxEvent::Close => {
                                this.inbox = None;
                                this._inbox_events = None;
                                this.focus_active(window, cx);
                            }
                            crate::inbox_view::InboxEvent::Count(n) => {
                                if let Some(chat) = this.ai_chat.clone() {
                                    chat.update(cx, |v, cx| v.set_inbox_open(*n, cx));
                                }
                            }
                        }
                        cx.notify();
                    },
                ));
                self.inbox = Some(v.clone());
                v
            }
        };
        window.focus(&inbox.read(cx).focus(), cx);
        cx.notify();
    }

    /// The agent inbox, while it is open.
    pub fn inbox_view(&self) -> Option<Entity<crate::inbox_view::InboxView>> {
        self.inbox.clone()
    }

    /// Shows an inbox item's target (`SPEC-0363` behaviour 61): a session (or its turn) in the
    /// AI Chat window with the focus on its dock, an item or a message in the Tickets window.
    pub(super) fn open_inbox_target(
        &mut self,
        target: ferris_idea_core::ai_inbox::Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_core::ai_inbox::Target;
        match target {
            Target::Session { id } | Target::Turn { session: id, .. } => {
                self.show_ai_chat(false, window, cx);
                if let Some(chat) = self.ai_chat.clone() {
                    chat.update(cx, |v, cx| v.show_session(&id, Some(window), cx));
                }
            }
            Target::Item { key }
            | Target::Message {
                item: Some(key), ..
            } => self.show_ticket(Some(&key), window, cx),
            Target::Message { item: None, .. } => self.show_ticket(None, window, cx),
        }
    }

    /// Shows the Tickets window, with the item `key` selected when it is listed.
    fn show_ticket(&mut self, key: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tickets.shown {
            self.toggle_tool_window(
                ferris_idea_ui::tool_windows::ToolWindow::Tickets,
                window,
                cx,
            );
        }
        if let (Some(key), Some(tool)) = (key, self.tickets_tool()) {
            tool.update(cx, |t, cx| {
                let at = t.model().rows().iter().position(|r| r.key == key);
                if let Some(i) = at {
                    t.select(i, cx);
                }
            });
        }
    }

    /// The active file or its selection as an attachment for an agent's prompt: a label (path
    /// relative to the project, with lines for a selection) and the text (`SPEC-0348` v3
    /// behaviour 37).
    fn agent_context(
        &self,
        kind: crate::agents_view::ContextKind,
        cx: &Context<Self>,
    ) -> Result<(String, String), String> {
        let (Some(editor), Some(path)) = (self.active_editor(), self.active_file()) else {
            return Err("Open a file to attach it".into());
        };
        let rel = path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .display()
            .to_string();
        match kind {
            crate::agents_view::ContextKind::File => Ok((rel, editor.read(cx).state.buffer.text())),
            crate::agents_view::ContextKind::Selection => {
                let sel = self
                    .editor_selection(cx)
                    .filter(|s| !s.text.is_empty())
                    .ok_or("Select text to attach it")?;
                Ok((
                    format!("{rel} lines {}–{}", sel.start_line + 1, sel.end_line + 1),
                    sel.text,
                ))
            }
        }
    }

    /// Puts a code block of an answer at the active editor's caret, or in place of its selection,
    /// as one undo step (`SPEC-0138` v4 behaviour 8).
    fn ai_insert_code(
        &mut self,
        chat: &Entity<crate::AiChatView>,
        code: &str,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some(path)) = (self.active_editor(), self.active_file()) else {
            chat.update(cx, |c, cx| {
                c.note("Open a file to put the code into".into(), cx)
            });
            return;
        };
        let caret = editor.read(cx).state.carets.primary();
        let (from, to) = (caret.anchor.min(caret.head), caret.anchor.max(caret.head));
        if replace && from == to {
            chat.update(cx, |c, cx| {
                c.note("Select the code to replace in the editor first".into(), cx)
            });
            return;
        }
        let at = if replace {
            from..to
        } else {
            caret.head..caret.head
        };
        editor.update(cx, |e, cx| e.replace_ranges(&[(at, code.to_owned())], cx));
        let rel = path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let done = if replace {
            "Replaced the selection in"
        } else {
            "Inserted into"
        };
        chat.update(cx, |c, cx| {
            c.inform(format!("{done} {rel}; Undo takes it back"), cx)
        });
        self.focus_editor(window, cx);
        cx.notify();
    }

    /// The preview of applying code block `block` to the active file: its selection when there
    /// is one, else the whole file (`SPEC-0138` v4 behaviour 8). Nothing changes yet.
    fn ai_preview_apply(
        &mut self,
        chat: &Entity<crate::AiChatView>,
        block: usize,
        code: &str,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some(path)) = (self.active_editor(), self.active_file()) else {
            chat.update(cx, |c, cx| {
                c.note("Open the file to apply the code to".into(), cx)
            });
            return;
        };
        let e = editor.read(cx);
        let before = e.state.buffer.text();
        let caret = e.state.carets.primary();
        let (from, to) = (caret.anchor.min(caret.head), caret.anchor.max(caret.head));
        let rel = path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let mut replacement = code.to_owned();
        let (range, label) = if from < to {
            (from..to, format!("{rel} (selection)"))
        } else {
            // A whole file keeps its last line break.
            if before.ends_with('\n') && !replacement.ends_with('\n') {
                replacement.push('\n');
            }
            (0..before.chars().count(), rel)
        };
        let preview = crate::ai_chat_view::ApplyPreview {
            path,
            label,
            before,
            range,
            replacement,
        };
        chat.update(cx, |c, cx| c.show_apply_preview(block, preview, cx));
    }

    /// Makes the change confirmed in the preview as one undo step; refused when the file changed
    /// since the preview was made (`SPEC-0138` v4 behaviour 8).
    fn ai_apply(
        &mut self,
        chat: &Entity<crate::AiChatView>,
        preview: &crate::ai_chat_view::ApplyPreview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editors.get(&preview.path).cloned() else {
            chat.update(cx, |c, cx| c.note("The file is no longer open".into(), cx));
            return;
        };
        if editor.read(cx).state.buffer.text() != preview.before {
            chat.update(cx, |c, cx| {
                c.note(
                    "The file changed since the preview; press Apply again to see the new diff"
                        .into(),
                    cx,
                )
            });
            return;
        }
        editor.update(cx, |e, cx| {
            e.replace_ranges(&[(preview.range.clone(), preview.replacement.clone())], cx)
        });
        let label = preview.label.clone();
        chat.update(cx, |c, cx| {
            c.inform(format!("Applied to {label}; Undo takes it back"), cx)
        });
        let path = preview.path.clone();
        self.open(&path, window, cx);
        cx.notify();
    }

    /// What "+" in the chat attaches (`SPEC-0138` v4 behaviour 9); what cannot be attached is
    /// said in the chat, where the person looks.
    fn ai_attach_kind(
        &mut self,
        chat: &Entity<crate::AiChatView>,
        kind: crate::ai_chat_view::AttachKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::ai_chat_view::AttachKind;
        match kind {
            AttachKind::File | AttachKind::Selection => {
                let whole = kind == AttachKind::File;
                match self.ai_attachment_of(Some(whole), cx) {
                    Some(a) => chat.update(cx, |c, cx| c.attach(a, cx)),
                    None => chat.update(cx, |c, cx| {
                        c.note(
                            if whole {
                                "Open a file to attach it".into()
                            } else {
                                "Select code in the editor to attach it".into()
                            },
                            cx,
                        )
                    }),
                }
                window.focus(&chat.read(cx).focus(cx), cx);
            }
            AttachKind::Files | AttachKind::Symbol => {
                let filter = if kind == AttachKind::Files {
                    crate::everywhere_model::Filter::Files
                } else {
                    crate::everywhere_model::Filter::Symbols
                };
                self.ai_attach_everywhere(filter, false, window, cx);
            }
            AttachKind::Commit => {
                if self.ai_enabled(cx) {
                    match crate::ai_context_model::commits(&self.root) {
                        Some(list) => chat.update(cx, |c, cx| {
                            c.show_commits(
                                list.into_iter().map(|l| (l.hash, l.subject)).collect(),
                                cx,
                            )
                        }),
                        None => chat.update(cx, |c, cx| {
                            c.note("The project has no Git commit to attach".into(), cx)
                        }),
                    }
                } else {
                    chat.update(cx, |c, cx| c.note(Self::ai_off_note().into(), cx));
                }
            }
            AttachKind::Structure => {
                if self.ai_enabled(cx) {
                    let (text, n) = crate::ai_context_model::structure(&self.root);
                    let (_, budget) = Self::ai_limits(cx);
                    let label = format!(
                        "Project structure · {n} file{}",
                        if n == 1 { "" } else { "s" }
                    );
                    let a = ai_context::attachment(Source::Structure, label, "text", &text, budget);
                    chat.update(cx, |c, cx| c.attach(a, cx));
                } else {
                    chat.update(cx, |c, cx| c.note(Self::ai_off_note().into(), cx));
                }
                window.focus(&chat.read(cx).focus(cx), cx);
            }
            AttachKind::Problems | AttachKind::Terminal | AttachKind::GitDiff => {
                self.status = None;
                match kind {
                    AttachKind::Problems => self.ai_attach_problems(window, cx),
                    AttachKind::Terminal => {
                        self.ai_attach_terminal(Source::TerminalCommand, false, window, cx)
                    }
                    _ => self.ai_attach_git_diff(window, cx),
                }
                if let Some(note) = self.status.take() {
                    chat.update(cx, |c, cx| c.note(note, cx));
                }
            }
        }
        cx.notify();
    }

    /// Shows the chat with `attachment` as a chip (from `terminal` when given) and, when given,
    /// `question` in the field, not sent (`SPEC-0313` behaviours 1, 4).
    fn ai_show_with(
        &mut self,
        attachment: Option<Attachment>,
        terminal: Option<Entity<TerminalView>>,
        question: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.ensure_ai_chat(window, cx);
        view.update(cx, |v, cx| {
            match (attachment, &terminal) {
                (Some(a), Some(t)) => v.attach_from_terminal(a, t, cx),
                (Some(a), None) => v.attach(a, cx),
                _ => {}
            }
            if let Some(q) = question {
                v.prefill(q, cx);
            }
        });
        self.show_ai_chat = true;
        window.focus(&view.read(cx).focus(cx), cx);
        cx.notify();
    }

    fn ai_enabled(&self, cx: &App) -> bool {
        crate::appearance::ide_settings(cx).ai.enabled
    }

    /// Nothing is read while the assistant is off (`SPEC-0313` behaviour 10).
    fn ai_refuse_when_off(&mut self, cx: &mut Context<Self>) -> bool {
        if self.ai_enabled(cx) {
            return false;
        }
        self.status = Some(Self::ai_off_note().into());
        cx.notify();
        true
    }

    fn ai_off_note() -> &'static str {
        "The AI Assistant is off; switch it on in Settings › Tools › AI Assistant"
    }

    /// Opens Search Everywhere on `filter` to choose a file or symbol for the chat; the choice is
    /// attached instead of opened, once (`SPEC-0313` v3 behaviour 11). `mention`: chosen from an
    /// `@` typed in the field, which goes once a file is chosen.
    pub fn ai_attach_everywhere(
        &mut self,
        filter: crate::everywhere_model::Filter,
        mention: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ai_refuse_when_off(cx) {
            if let Some(chat) = self.ai_chat.clone()
                && let Some(note) = self.status.take()
            {
                chat.update(cx, |c, cx| c.note(note, cx));
            }
            return;
        }
        self.open_everywhere(filter, window, cx);
        self.everywhere_attach = Some(mention);
        if let Some(v) = self.everywhere.clone() {
            v.update(cx, |v, _| v.set_purpose(Some("Attach to Chat")));
        }
        cx.notify();
    }

    /// Attaches the file at `path` whole, or with `line` the declaration of the symbol there
    /// (`SPEC-0313` v3 behaviour 11), and shows the chat.
    pub(crate) fn ai_attach_place(
        &mut self,
        path: &std::path::Path,
        line: Option<usize>,
        mention: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let full = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        };
        // The text the editor shows when the file is open, else the file on disk.
        let text = match self.editors.get(&full) {
            Some(e) => Some(e.read(cx).state.buffer.text()),
            None => std::fs::read(&full)
                .ok()
                .and_then(|b| String::from_utf8(b).ok()),
        };
        let rel = full.strip_prefix(&self.root).unwrap_or(&full).to_path_buf();
        let view = self.ensure_ai_chat(window, cx);
        let Some(text) = text else {
            view.update(cx, |c, cx| {
                c.note(
                    format!("{} is no text file; nothing attached", rel.display()),
                    cx,
                )
            });
            self.show_ai_chat = true;
            window.focus(&view.read(cx).focus(cx), cx);
            cx.notify();
            return;
        };
        let (code, first, last) = match line {
            Some(l) => {
                let lines = crate::ai_context_model::declaration_lines(&text, l);
                let code = text
                    .lines()
                    .skip(lines.start)
                    .take(lines.len().max(1))
                    .collect::<Vec<_>>()
                    .join("\n");
                (code, lines.start + 1, lines.end.max(lines.start + 1))
            }
            None => (text.clone(), 1, text.lines().count().max(1)),
        };
        let (_, budget) = Self::ai_limits(cx);
        let a = ai_context::attachment(
            Source::Code,
            format!("{}:{first}-{last}", rel.display()),
            &ferris_idea_languages::LanguageId::detect(&full)
                .map(|l| l.lsp_id().to_owned())
                .unwrap_or_default(),
            &code,
            budget,
        );
        view.update(cx, |c, cx| {
            if mention {
                c.drop_mention(cx);
            }
            c.attach(a, cx);
        });
        self.show_ai_chat = true;
        window.focus(&view.read(cx).focus(cx), cx);
        cx.notify();
    }

    /// Attaches the commit `hash` with its patch (`SPEC-0313` v3 behaviour 11).
    fn ai_attach_commit(
        &mut self,
        chat: &Entity<crate::AiChatView>,
        hash: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ai_enabled(cx) {
            chat.update(cx, |c, cx| c.note(Self::ai_off_note().into(), cx));
            return;
        }
        let subject = crate::ai_context_model::commits(&self.root)
            .and_then(|l| l.into_iter().find(|c| c.hash == hash))
            .map(|c| c.subject)
            .unwrap_or_default();
        match crate::ai_context_model::commit_text(&self.root, hash) {
            Some(text) => {
                let (_, budget) = Self::ai_limits(cx);
                let label = format!("Commit {hash} · {subject}");
                let a = ai_context::attachment(Source::Commit, label, "diff", &text, budget);
                chat.update(cx, |c, cx| c.attach(a, cx));
            }
            None => chat.update(cx, |c, cx| c.note(format!("Git has no commit {hash}"), cx)),
        }
        window.focus(&chat.read(cx).focus(cx), cx);
        cx.notify();
    }

    fn ai_limits(cx: &App) -> (usize, usize) {
        let ai = crate::appearance::ide_settings(cx).ai;
        (
            ai_context::terminal_lines(ai.terminal_lines),
            ai_context::attachment_chars(ai.attachment_chars),
        )
    }

    /// Attaches the active terminal's selection, last command or last lines to the chat; with
    /// `explain`, the selection else the last command and the question to explain it
    /// (`SPEC-0313` behaviours 2, 4).
    pub fn ai_attach_terminal(
        &mut self,
        kind: Source,
        explain: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ai_refuse_when_off(cx) {
            return;
        }
        let Some(view) = self.terminal() else {
            self.status = Some("No terminal tab is open".into());
            cx.notify();
            return;
        };
        if self.ai_refuse_private(&view, cx) {
            return;
        }
        let (lines, budget) = Self::ai_limits(cx);
        let a = {
            let v = view.read(cx);
            if explain {
                v.ai_attachment(Source::TerminalSelection, lines, budget)
                    .or_else(|| v.ai_attachment(Source::TerminalCommand, lines, budget))
            } else {
                v.ai_attachment(kind, lines, budget)
            }
        };
        let Some(a) = a else {
            self.status = Some("The terminal shows nothing to attach".into());
            cx.notify();
            return;
        };
        let question = explain.then_some(ai_context::EXPLAIN_OUTPUT);
        self.ai_show_with(Some(a), Some(view), question, window, cx);
    }

    /// Shares the active terminal tab with the chat, or stops sharing it (`SPEC-0313`
    /// behaviour 5).
    pub fn ai_share_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.terminal() else {
            return;
        };
        // No reader of the terminals gets a device's (`SPEC-0376` behaviour 9b).
        if view.read(cx).is_watched() {
            self.status =
                Some("Another person's or device's terminal is not shared with the chat".into());
            cx.notify();
            return;
        }
        let on = !view.read(cx).shared();
        if on && (self.ai_refuse_when_off(cx) || self.ai_refuse_private(&view, cx)) {
            return;
        }
        let chat = self.ensure_ai_chat(window, cx);
        chat.update(cx, |c, cx| c.share(&view, on, cx));
        if on {
            self.show_ai_chat = true;
        }
        self.status = Some(if on {
            "This tab is shared with the AI chat until you stop sharing it".into()
        } else {
            "This tab is no longer shared with the AI chat".into()
        });
        cx.notify();
    }

    /// A private tab is never attached or shared (`SPEC-0368` behaviour 12a): says so and
    /// returns true.
    fn ai_refuse_private(&mut self, view: &Entity<TerminalView>, cx: &mut Context<Self>) -> bool {
        let private = view.read(cx).is_private();
        if private {
            self.status = Some("This tab is private: nothing in it goes to the chat".into());
            cx.notify();
        }
        private
    }

    /// Names of the terminal tabs shared with the chat (the tab marker, tests).
    pub fn shared_terminal_tabs(&self, cx: &App) -> Vec<String> {
        self.terminals
            .iter()
            .filter(|t| t.panes.iter().any(|p| p.view.read(cx).shared()))
            .map(|t| t.name.clone())
            .collect()
    }

    /// Attaches the Run console's output; with `explain`, also the question (`SPEC-0313`
    /// behaviours 3, 4).
    pub fn ai_attach_run(&mut self, explain: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.ai_refuse_when_off(cx) {
            return;
        }
        let Some((name, text)) = self
            .run_view
            .as_ref()
            .and_then(|v| v.read(cx).selected_output())
        else {
            self.status = Some("The Run tool window shows no output".into());
            cx.notify();
            return;
        };
        let (_, budget) = Self::ai_limits(cx);
        let a = ai_context::attachment(
            Source::Run,
            format!("Run \"{name}\""),
            "text",
            &text,
            budget,
        );
        let question = explain.then_some(ai_context::EXPLAIN_OUTPUT);
        self.ai_show_with(Some(a), None, question, window, cx);
    }

    /// Attaches the selected failed test; with `explain`, also the question (`SPEC-0313`
    /// behaviours 3, 4).
    pub fn ai_attach_failed_test(
        &mut self,
        explain: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ai_refuse_when_off(cx) {
            return;
        }
        let Some(test) = self
            .run_view
            .as_ref()
            .and_then(|v| v.read(cx).selected_failed_test())
        else {
            self.status = Some("Select a failed test first".into());
            cx.notify();
            return;
        };
        let (_, budget) = Self::ai_limits(cx);
        let a = ai_context::attachment(
            Source::Test,
            format!("Test {}", test.name),
            "text",
            &test.text(),
            budget,
        );
        let question = explain.then_some(ai_context::EXPLAIN_TEST);
        self.ai_show_with(Some(a), None, question, window, cx);
    }

    /// Attaches the selected problem, else every problem listed (`SPEC-0313` behaviour 3).
    pub fn ai_attach_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ai_refuse_when_off(cx) {
            return;
        }
        let list = self.problems_list(cx);
        let rows = crate::problems_model::rows(&list, self.problems_scope);
        let chosen: Vec<crate::problems_model::Located> =
            match self.problems_selected.and_then(|i| rows.get(i)) {
                Some(crate::problems_model::Row::Problem(p)) => vec![p.clone()],
                _ => list,
            };
        if chosen.is_empty() {
            self.status = Some("No problems to attach".into());
            cx.notify();
            return;
        }
        let label = match chosen.as_slice() {
            [one] => format!(
                "Problems {}",
                one.path
                    .strip_prefix(&self.root)
                    .unwrap_or(&one.path)
                    .display()
            ),
            many => {
                let first = &many[0].path;
                if many.iter().all(|p| &p.path == first) {
                    format!(
                        "Problems {} · {}",
                        first.strip_prefix(&self.root).unwrap_or(first).display(),
                        many.len()
                    )
                } else {
                    format!("Problems · {}", many.len())
                }
            }
        };
        let (_, budget) = Self::ai_limits(cx);
        let text = crate::ai_context_model::problems_text(&chosen, &self.root);
        let a = ai_context::attachment(Source::Problems, label, "text", &text, budget);
        self.ai_show_with(Some(a), None, None, window, cx);
    }

    /// Attaches the working tree's diff against `HEAD` and the untracked files (`SPEC-0313`
    /// behaviour 3).
    pub fn ai_attach_git_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ai_refuse_when_off(cx) {
            return;
        }
        let Some((text, files)) = crate::ai_context_model::git_diff(&self.root) else {
            self.status = Some("The project is not a Git repository".into());
            cx.notify();
            return;
        };
        if text.is_empty() {
            self.status = Some("No changes against HEAD".into());
            cx.notify();
            return;
        }
        let (_, budget) = Self::ai_limits(cx);
        let label = format!(
            "Git diff · {files} file{}",
            if files == 1 { "" } else { "s" }
        );
        let a = ai_context::attachment(Source::GitDiff, label, "diff", &text, budget);
        self.ai_show_with(Some(a), None, None, window, cx);
    }

    /// Types `command` into a terminal without pressing Enter: the shared tab, else the one of
    /// the newest terminal chip, else the active tab, else a new one (`SPEC-0313` behaviour 8).
    pub fn ai_insert_command(
        &mut self,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self
            .ai_chat
            .as_ref()
            .and_then(|c| c.read(cx).command_target())
            .or_else(|| self.terminal());
        let view = match target {
            Some(v) => v,
            None => {
                self.restore_terminals(window, cx);
                if self.terminals.is_empty() {
                    self.add_terminal_tab(None, None, window, cx);
                }
                match self.terminal() {
                    Some(v) => v,
                    None => return,
                }
            }
        };
        let bracketed = view.read(cx).bracketed_paste();
        match ai_context::insertion(command, bracketed) {
            Ok(text) => {
                if let Some((tab, pane)) = self.locate_terminal(&view) {
                    self.terminal_tab = tab;
                    self.terminals[tab].active = pane;
                }
                view.update(cx, |v, _| v.paste(&text));
                self.show_terminal = true;
                self.focus_terminal(window, cx);
                self.status = Some("Inserted into the terminal; press Enter to run it".into());
            }
            Err(e) => {
                if let Some(chat) = &self.ai_chat {
                    chat.update(cx, |c, cx| c.note(e.to_string(), cx));
                }
            }
        }
        cx.notify();
    }

    /// Names every shell for the registry readers use (`SPEC-0313` behaviour 9): the tab name, and
    /// `name · n` for the further shells of a split tab.
    pub(super) fn sync_terminal_labels(&self, cx: &App) {
        for tab in &self.terminals {
            for (k, pane) in tab.panes.iter().enumerate() {
                let name = if k == 0 {
                    tab.name.clone()
                } else {
                    format!("{} · {}", tab.name, k + 1)
                };
                pane.view.read(cx).set_label(&self.root, &name);
            }
        }
    }

    /// Carries out an AI item of the terminal's or the Run console's context menu or of the
    /// menus (`SPEC-0313`); false when `action` is none of them.
    pub(super) fn ai_item(
        &mut self,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match action {
            model::AI_EXPLAIN_TERMINAL => {
                self.ai_attach_terminal(Source::TerminalCommand, true, window, cx)
            }
            model::AI_ATTACH_SELECTION => {
                self.ai_attach_terminal(Source::TerminalSelection, false, window, cx)
            }
            model::AI_ATTACH_COMMAND => {
                self.ai_attach_terminal(Source::TerminalCommand, false, window, cx)
            }
            model::AI_ATTACH_LINES => {
                self.ai_attach_terminal(Source::TerminalLines, false, window, cx)
            }
            model::AI_SHARE_TERMINAL => self.ai_share_terminal(window, cx),
            model::AI_EXPLAIN_RUN => self.ai_attach_run(true, window, cx),
            model::AI_ATTACH_RUN => self.ai_attach_run(false, window, cx),
            model::AI_EXPLAIN_TEST => self.ai_attach_failed_test(true, window, cx),
            model::AI_ATTACH_TEST => self.ai_attach_failed_test(false, window, cx),
            model::AI_ATTACH_PROBLEMS => self.ai_attach_problems(window, cx),
            model::AI_ATTACH_DIFF => self.ai_attach_git_diff(window, cx),
            _ => return false,
        }
        true
    }

    /// Opens the context menu of the terminal tab shown (the self-test; a secondary click does
    /// the same).
    pub fn open_terminal_menu(&mut self, cx: &mut Context<Self>) {
        self.open_context_menu(
            super::MenuPlace::Terminal,
            None,
            gpui::point(gpui::px(200.), gpui::px(200.)),
            cx,
        );
    }

    /// Opens the context menu of the Run tool window (the self-test).
    pub fn open_run_menu(&mut self, cx: &mut Context<Self>) {
        self.open_context_menu(
            super::MenuPlace::Run,
            None,
            gpui::point(gpui::px(200.), gpui::px(200.)),
            cx,
        );
    }

    /// Opens the agent log of hosted agent `id` as the read-only tab "Agent log — <name>"
    /// (`SPEC-0363` behaviour 45): its standard error, cleaned at intake, a Rust log line as
    /// level and message, each line with its time, secrets masked.
    fn open_agent_log(
        &mut self,
        id: &str,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let log = ferris_idea_core::agent_host::shared(&self.root)
            .log(id)
            .unwrap_or_default();
        let offset = crate::git_log_model::local_offset_cached();
        let mut text: String = log
            .iter()
            .map(|l| {
                let t = (l.time as i64 + offset).rem_euclid(86_400);
                let words = crate::agents_view::readable(&l.text).summary;
                format!(
                    "{:02}:{:02}:{:02}  {}\n",
                    t / 3600,
                    (t % 3600) / 60,
                    t % 60,
                    ai_context::mask_secrets(&words).0
                )
            })
            .collect();
        if text.is_empty() {
            text = "Nothing on standard error so far.\n".into();
        }
        let clean = |s: &str| s.replace(['/', '\\', ':', '\0'], "_");
        let Some(file) = ferris_idea_core::user_cache_dir().map(|d| {
            d.join("agent-logs")
                .join(clean(id))
                .join(format!("Agent log — {}", clean(name)))
        }) else {
            self.status = Some("No cache folder for the agent log".into());
            cx.notify();
            return;
        };
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, text));
        if let Err(e) = written {
            self.status = Some(format!("The agent log cannot be written: {e}"));
            cx.notify();
            return;
        }
        self.open(&file, window, cx);
        if let Some(editor) = self.editors.get(&file).cloned() {
            editor.update(cx, |e, cx| {
                e.reload_from_disk(cx);
                e.set_read_only(true);
            });
        }
        cx.notify();
    }

    /// Opens turn `turn` of hosted agent `id` read-only in the diff viewer (`SPEC-0363`
    /// behaviours 46, 48): file `path`, or every recorded text file of the turn one after the
    /// other under a line naming it, with the banner "Changed by <name> in turn N".
    fn review_agent_turn(
        &mut self,
        id: &str,
        name: &str,
        turn: u64,
        path: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changes = ferris_idea_core::agent_host::shared(&self.root)
            .changes(id)
            .unwrap_or_default();
        let Some(t) = changes.into_iter().find(|t| t.turn == turn) else {
            self.status = Some(format!("Turn {turn} is no longer kept"));
            cx.notify();
            return;
        };
        let files: Vec<&str> = match path {
            Some(p) => vec![p],
            None => t.files.iter().map(|f| f.path.as_str()).collect(),
        };
        let (mut old, mut new) = (String::new(), String::new());
        for f in &files {
            let (b, a) = t.texts(f).unwrap_or_else(|| {
                (
                    String::new(),
                    format!("{}\n", ferris_idea_i18n::t!("diff-turn-no-text")),
                )
            });
            if path.is_none() {
                let head = format!("──── {f} ────\n");
                old.push_str(&head);
                new.push_str(&head);
            }
            old.push_str(&b);
            new.push_str(&a);
            for s in [&mut old, &mut new] {
                if !s.ends_with('\n') {
                    s.push('\n');
                }
            }
        }
        let name = ai_context::mask_secrets(name).0;
        let title = match path {
            Some(p) => ferris_idea_i18n::t!("diff-turn-of-file", path = p, turn = turn),
            None => ferris_idea_i18n::t!("diff-turn", n = files.len(), turn = turn),
        };
        let rows = ferris_idea_vcs::side_by_side(&old, &new);
        let file = path.map(|p| self.root.join(p));
        let view = cx.new(|cx| {
            let v = crate::DiffView::new(title, rows, cx)
                .with_sides(
                    &ferris_idea_i18n::t!("diff-turn-before", turn = turn),
                    &ferris_idea_i18n::t!("diff-turn-after", turn = turn),
                )
                .with_stepping()
                .with_banner(ferris_idea_i18n::t!(
                    "diff-turn-by",
                    name = &name,
                    turn = turn
                ));
            match &file {
                Some(f) => v.with_texts(f, &old, &new),
                None => v,
            }
        });
        let session = id.to_owned();
        cx.subscribe_in(
            &view,
            window,
            move |this, _, _: &crate::diff_view::DiffBack, window, cx| {
                this.diff = None;
                this.show_ai_chat(false, window, cx);
                if let Some(chat) = this.ai_chat.clone() {
                    chat.update(cx, |v, cx| {
                        v.show_session(&session, None, cx);
                        v.focus_dock(window, cx);
                    });
                }
                cx.notify();
            },
        )
        .detach();
        self.present_diff(view, window, cx);
    }
}
