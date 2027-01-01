//! The sheet **Connect the Claude Agent** (`SPEC-0368` v2.5 behaviour 39a): it creates the Claude
//! Agent's sign-in token in a private terminal tab (behaviour 12a), takes it in a single-purpose
//! password field that stores it in the vault for this project, and lists the vault entries that
//! fit by name with Use and No token. The field is secret and typing into it is reserved for the
//! person; Save and Connect, Use and No token are the person's (`decision`, `trust`). A start
//! that found no token waits for the sheet and continues after Save and Connect. The assignment
//! and the source are [`crate::claude_token`].

use ferris_idea_i18n::protected;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{Context, Div, Entity, div, prelude::*, px};

use super::AgentsView;
use crate::claude_token::{self as token, ClaudeTokenSource, TokenEntry};
use crate::editor_view::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

/// What the sheet holds while it is open.
pub(super) struct TokenCard {
    /// The fitting entries once read, or why they could not be.
    entries: Option<Result<Vec<TokenEntry>, String>>,
    /// The pasted token: a password field, replaced by a new one after each save.
    paste: Entity<EditorView>,
    /// A save runs.
    saving: bool,
    /// "Use a token already in the vault" is open.
    existing: bool,
    /// The sentence of the last failure, with its fix.
    error: Option<String>,
    /// A start of the Claude Agent waits for the token: continue it after a save or a Use
    /// (`true` when it was started for the chat).
    resume: Option<bool>,
    /// Saved while the private tab still shows the token: say so and offer Close Tab.
    saved_with_tab: bool,
    /// The sheet's keys: Return is Close Tab once saved with the tab open.
    focus: gpui::FocusHandle,
    /// The sheet asks for the keys at the next frame (after a save with the tab open).
    wants_focus: bool,
}

impl TokenCard {
    fn new(cx: &mut Context<AgentsView>) -> Self {
        Self {
            entries: None,
            paste: cx.new(EditorView::password_field),
            saving: false,
            existing: false,
            error: None,
            resume: None,
            saved_with_tab: false,
            focus: cx.focus_handle(),
            wants_focus: false,
        }
    }
}

impl AgentsView {
    fn token_file(&self) -> Option<PathBuf> {
        self.settings_file(token::ASSIGNMENT_FILE)
    }

    /// The source and the assigned handle, when the application set a source.
    pub(super) fn token_source(
        &self,
        cx: &gpui::App,
    ) -> Option<(Arc<dyn ClaudeTokenSource>, Option<String>)> {
        let source = token::source(cx)?;
        Some((source, self.token_file().and_then(|f| token::assigned(&f))))
    }

    /// The handle assigned to the Claude Agent.
    pub fn claude_token_assigned(&self) -> Option<String> {
        self.token_file().and_then(|f| token::assigned(&f))
    }

    /// Whether the window asks for the Claude Agent's sign-in token before a start: on macOS
    /// (`SPEC-0368` behaviour 39), when the application gave the window a vault. Without one the
    /// adapter's own check refuses the start.
    pub fn claude_token_needed(&self, cx: &gpui::App) -> bool {
        ferris_idea_core::agent_host::claude_adapter::TOKEN_REQUIRED && token::source(cx).is_some()
    }

    /// Whether the sheet is open.
    pub fn claude_token_card_open(&self) -> bool {
        self.token_card.is_some()
    }

    /// The entries the sheet lists, once read.
    pub fn claude_token_entries(&self) -> Option<Result<Vec<TokenEntry>, String>> {
        self.token_card.as_ref().and_then(|t| t.entries.clone())
    }

    /// Opens the sheet and reads the fitting entries off the window's thread.
    pub fn open_claude_token_card(&mut self, cx: &mut Context<Self>) {
        self.token_sheet_over_settings = false;
        if self.token_card.is_none() {
            self.token_card = Some(TokenCard::new(cx));
        }
        cx.notify();
        let Some(source) = token::source(cx) else {
            if let Some(card) = self.token_card.as_mut() {
                card.entries = Some(Err(String::from(protected!("b2-agents-asks-no-vault"))));
            }
            return;
        };
        let root = self.root.clone();
        let task = cx
            .background_executor()
            .spawn(async move { source.entries(&root) });
        cx.spawn(async move |this, cx| {
            let entries = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(card) = this.token_card.as_mut() {
                    card.entries = Some(entries);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opens the sheet for a start that found no usable token (`chat`: started for the chat);
    /// the start continues after Save and Connect or Use. `error` is the vault's refusal.
    pub(super) fn open_claude_token_card_for_start(
        &mut self,
        chat: bool,
        error: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.open_claude_token_card(cx);
        if let Some(card) = self.token_card.as_mut() {
            card.resume = Some(chat);
            card.error = error.map(|_| String::from(protected!("b2-agents-asks-refused-token")));
        }
        cx.notify();
    }

    /// Saves the pasted token as a new vault entry of this project for the Claude Agent only and
    /// assigns it (the person's Save and Connect). The field is emptied at once and replaced by a
    /// new one; the value is held only until the vault has it.
    pub fn save_claude_token(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.token_card.as_mut() else {
            return;
        };
        if card.saving {
            return;
        }
        let value = token::pasted(token::Secret::new(card.paste.read(cx).state.buffer.text()));
        // The old field, with its history, goes; the next paste starts empty.
        card.paste = cx.new(EditorView::password_field);
        if value.expose().trim().is_empty() {
            card.error = Some(String::from(protected!("b2-agents-asks-paste-first")));
            cx.notify();
            return;
        }
        let Some(source) = token::source(cx) else {
            card.error = Some(String::from(protected!("b2-agents-asks-no-vault")));
            cx.notify();
            return;
        };
        let taken = card
            .entries
            .as_ref()
            .and_then(|e| e.as_ref().ok())
            .cloned()
            .unwrap_or_default();
        let name = token::new_entry_name(&taken);
        card.saving = true;
        card.error = None;
        let root = self.root.clone();
        let task = cx
            .background_executor()
            .spawn(async move { source.store(&root, &name, value) });
        cx.spawn(async move |this, cx| {
            let stored = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(card) = this.token_card.as_mut() {
                    card.saving = false;
                }
                match stored {
                    Ok(entry) => this.assign_claude_token(Some(&entry.handle), cx),
                    Err(e) => {
                        if let Some(card) = this.token_card.as_mut() {
                            card.error = Some(String::from(protected!(
                                "b2-agents-asks-store-failed",
                                why = e.to_string()
                            )));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Closes the sheet; a start that waited for it does not happen.
    pub fn close_claude_token_card(&mut self, cx: &mut Context<Self>) {
        self.token_card = None;
        self.token_sheet_over_settings = false;
        cx.notify();
    }

    /// Opens the sheet over Settings (Connect… in Settings › AI, the project owner's decision of
    /// 2026-12-14): Settings draws it, this window does not.
    pub fn open_claude_token_card_over_settings(&mut self, cx: &mut Context<Self>) {
        self.open_claude_token_card(cx);
        self.token_sheet_over_settings = true;
    }

    /// Close Tab: closes the private tab (its screen and scrollback are wiped) and the sheet.
    fn close_token_tab(&mut self, cx: &mut Context<Self>) {
        self.token_tab_open = false;
        self.token_card = None;
        self.token_sheet_over_settings = false;
        cx.emit(super::AgentsEvent::CloseTokenTerminal);
        cx.notify();
    }

    /// The private tab was closed some other way than Close Tab (its own close, the window): a
    /// later save closes the sheet at once (the project owner's decision of 2026-12-14).
    pub fn claude_token_tab_closed(&mut self) {
        self.token_tab_open = false;
    }

    /// The sheet's focus once, when it asked for the keys; the window that draws it focuses it.
    pub fn take_claude_token_focus(&mut self) -> Option<gpui::FocusHandle> {
        let card = self.token_card.as_mut()?;
        std::mem::take(&mut card.wants_focus).then(|| card.focus.clone())
    }

    /// Whether the open sheet belongs to Settings.
    pub fn claude_token_card_over_settings(&self) -> bool {
        self.token_card.is_some() && self.token_sheet_over_settings
    }

    /// Assigns the entry `handle` to the Claude Agent, or none (the person's choice). With an
    /// entry the sheet closes — unless the private tab still shows the token — and a start that
    /// waited for it continues.
    pub fn assign_claude_token(&mut self, handle: Option<&str>, cx: &mut Context<Self>) {
        let done = match self.token_file() {
            Some(file) => token::assign(&file, handle),
            None => Err(String::from(protected!("b2-agents-asks-no-settings"))),
        };
        match (done, handle) {
            (Err(e), _) => {
                if let Some(card) = self.token_card.as_mut() {
                    card.error = Some(String::from(protected!(
                        "b2-agents-asks-unassigned",
                        why = e.to_string()
                    )));
                }
            }
            (Ok(()), Some(_)) => {
                self.note = Some(String::from(protected!("b2-agents-asks-ready")));
                let resume = self.token_card.as_ref().and_then(|c| c.resume);
                if self.token_tab_open {
                    // The project owner's decision of 2026-12-14: the sheet stays with Close Tab as its
                    // primary button, so Return closes the tab.
                    if let Some(card) = self.token_card.as_mut() {
                        card.saved_with_tab = true;
                        card.wants_focus = true;
                        card.resume = None;
                    }
                } else {
                    self.token_card = None;
                }
                if let Some(chat) = resume {
                    self.start_claude_plan(chat, cx);
                }
            }
            (Ok(()), None) => self.note = Some(String::from(protected!("b2-agents-asks-none"))),
        }
        cx.notify();
    }

    /// A button of the sheet; `person`: reserved for the person (`decision`, `trust`).
    fn token_button(
        id: &str,
        label: &str,
        person: bool,
        enabled: bool,
        cx: &mut Context<Self>,
        handler: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<Div> {
        let pal = Palette::current();
        let mut sem = Semantics::new(Role::Button)
            .name(label.to_owned())
            .test_id(id.to_owned())
            .enabled(enabled)
            .action(AxAction::Click)
            .effects(&[if person { Effect::Trust } else { Effect::None }]);
        if person {
            sem = sem.reserved(Reserved::Decision);
        }
        div()
            .id(gpui::SharedString::from(id.to_owned()))
            .h(px(24.))
            .px(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(c(pal.separator))
            .when(!enabled, |d| d.text_color(c(pal.ui_dim)))
            .when(enabled, |d| d.hover(|s| s.bg(c(pal.toolbar_hover))))
            .child(label.to_owned())
            .relative()
            .semantics(sem)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                if enabled {
                    handler(this, cx)
                }
            }))
    }

    /// "Use a token already in the vault": the entries by name with Use, the one assigned named,
    /// and No token.
    fn existing_section(&self, card: &TokenCard, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let assigned = self.claude_token_assigned();
        let mut rows = div().flex().flex_col().gap_1().pl_3();
        match card.entries.clone() {
            None => {
                rows = rows.child(
                    div()
                        .text_color(c(pal.ui_muted))
                        .child(String::from(protected!("b2-agents-asks-reading"))),
                )
            }
            Some(Err(e)) => rows = rows.child(div().text_color(c(pal.ui_muted)).child(e)),
            Some(Ok(list)) if list.is_empty() => {
                rows = rows.child(
                    div()
                        .text_color(c(pal.ui_muted))
                        .child(String::from(protected!("b2-agents-asks-vault-empty"))),
                )
            }
            Some(Ok(list)) => {
                for (i, e) in list.into_iter().enumerate() {
                    let mine = assigned.as_deref() == Some(e.handle.as_str());
                    let handle = e.handle.clone();
                    rows = rows.child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().min_w_0().child(if mine {
                                String::from(protected!(
                                    "b2-agents-asks-assigned",
                                    name = e.name.as_str()
                                ))
                            } else {
                                e.name.clone()
                            }))
                            .when(!mine, |d| {
                                d.child(Self::token_button(
                                    &format!("agents-claude-token-use-{i}"),
                                    &String::from(protected!("b2-agents-asks-use")),
                                    true,
                                    true,
                                    cx,
                                    move |this, cx| this.assign_claude_token(Some(&handle), cx),
                                ))
                            }),
                    );
                }
            }
        }
        if assigned.is_some() {
            rows = rows.child(div().flex().child(Self::token_button(
                "agents-claude-token-none",
                &String::from(protected!("b2-agents-asks-no-token")),
                true,
                true,
                cx,
                |this, cx| this.assign_claude_token(None, cx),
            )));
        }
        let open = card.existing;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id("agents-claude-token-existing")
                    .cursor_pointer()
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(String::from(protected!("b2-agents-asks-existing")))
                            .test_id("agents-claude-token-existing")
                            .expanded(open)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .child(format!(
                        "{} {}",
                        if open { "▾" } else { "▸" },
                        String::from(protected!("b2-agents-asks-existing"))
                    ))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        if let Some(card) = this.token_card.as_mut() {
                            card.existing = !card.existing;
                        }
                        cx.notify();
                    })),
            )
            .when(open, |d| d.child(rows))
    }

    /// The sheet (`SPEC-0368` v2.5 behaviour 39a), drawn over the AI Chat window and in the
    /// Agents part.
    pub fn claude_token_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let card = self.token_card.as_ref()?;
        let pal = Palette::current();
        let muted = |text: String| {
            div()
                .text_xs()
                .text_color(c(pal.ui_muted))
                .whitespace_normal()
                .child(text.to_owned())
        };
        let step = |text: String| div().font_weight(gpui::FontWeight::SEMIBOLD).child(text);
        let sheet = div()
            .w(px(440.))
            .max_w_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .bg(c(pal.island))
            .border_1()
            .border_color(c(pal.separator))
            .rounded(px(8.))
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(token::title())
                    .test_id("agents-claude-token"),
            )
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(token::title()),
            )
            .children(crate::language::own_words());
        if card.saved_with_tab {
            return Some(
                sheet
                    .track_focus(&card.focus)
                    .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                        if e.keystroke.key == "enter" {
                            this.close_token_tab(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(div().child(String::from(protected!("b2-agents-asks-ready"))))
                    .child(
                        muted(String::from(protected!("b2-agents-asks-close-tab-hint")))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(String::from(protected!("b2-agents-asks-close-tab-hint")))
                                    .test_id("agents-claude-token-tab-hint"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .justify_end()
                            .child(
                                Self::token_button(
                                    "agents-claude-token-close-tab",
                                    &String::from(protected!("b2-agents-asks-close-tab")),
                                    false,
                                    true,
                                    cx,
                                    |this, cx| this.close_token_tab(cx),
                                )
                                .bg(c(pal.accent))
                                .border_color(c(pal.accent))
                                .text_color(c(pal.accent_text)),
                            )
                            .child(Self::token_button(
                                "agents-claude-token-close",
                                &String::from(protected!("b2-agents-asks-done")),
                                false,
                                true,
                                cx,
                                |this, cx| this.close_claude_token_card(cx),
                            )),
                    ),
            );
        }
        let empty = card.paste.read(cx).state.buffer.text().is_empty();
        let ready = !empty && !card.saving;
        Some(
            sheet
                .child(muted(token::hint()))
                .child(step(String::from(protected!("b2-agents-asks-create-step"))))
                .child(
                    div()
                        .pl_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().flex().child(Self::token_button(
                            "agents-claude-token-terminal",
                            &String::from(protected!("b2-agents-asks-terminal")),
                            false,
                            true,
                            cx,
                            |this, cx| {
                                this.token_tab_open = true;
                                cx.emit(super::AgentsEvent::OpenTokenTerminal);
                            },
                        )))
                        .child(muted(String::from(protected!("b2-agents-asks-create-how")))),
                )
                .child(step(String::from(protected!("b2-agents-asks-paste-step"))))
                .child(
                    div()
                        .pl_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .child(String::from(protected!("b2-agents-asks-token"))),
                        )
                        .child(
                            crate::metrics::field_frame()
                                .w_full()
                                .relative()
                                // Typed or pasted by the person only; its value never leaves.
                                .semantics(
                                    Semantics::new(Role::TextInput)
                                        .name(String::from(protected!("b2-agents-asks-token")))
                                        .description(String::from(protected!(
                                            "b2-agents-asks-paste-here"
                                        )))
                                        .test_id("agents-claude-token-paste")
                                        .action(AxAction::Click)
                                        .effects(&[Effect::None])
                                        .secret()
                                        .reserved(Reserved::Secret),
                                )
                                .child(crate::field_hint::with_hint(
                                    &card.paste,
                                    String::from(protected!("b2-agents-asks-paste-here")),
                                    cx,
                                )),
                        )
                        .child(muted(String::from(protected!("b2-agents-asks-stored")))),
                )
                .child(self.existing_section(card, cx))
                .when_some(card.error.clone(), |d, e| {
                    d.child(
                        div()
                            .text_color(c(pal.status_text(crate::palette::Status::Error)))
                            .whitespace_normal()
                            .relative()
                            .semantics(
                                Semantics::new(Role::Status)
                                    .name(e.clone())
                                    .test_id("agents-claude-token-error"),
                            )
                            .child(e),
                    )
                })
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .justify_end()
                        .child(Self::token_button(
                            "agents-claude-token-close",
                            &String::from(protected!("b2-agents-asks-token-cancel")),
                            false,
                            true,
                            cx,
                            |this, cx| this.close_claude_token_card(cx),
                        ))
                        .child(
                            Self::token_button(
                                "agents-claude-token-save",
                                &String::from(if card.saving {
                                    protected!("b2-agents-asks-saving")
                                } else {
                                    protected!("b2-agents-asks-save")
                                }),
                                true,
                                ready,
                                cx,
                                |this, cx| this.save_claude_token(cx),
                            )
                            .when(empty, |d| {
                                d.tip_text(
                                    "agents-claude-token-save-tip",
                                    ferris_idea_ui::tooltip::Tip {
                                        title: String::from(protected!("b2-agents-asks-paste-tip")),
                                        shortcut: String::new(),
                                        details: Vec::new(),
                                    },
                                )
                            }),
                        ),
                ),
        )
    }
}
