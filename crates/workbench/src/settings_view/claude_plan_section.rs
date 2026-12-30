//! Settings › Tools › AI Assistant › Claude (`SPEC-0368` behaviours 1–3 and 8–12): the switch
//! between the Anthropic API key (the default) and the person's own Claude plan through their
//! installed Claude Code, the first switch's confirmation, the status block, the guided install
//! (the command typed into a terminal, not run) and Sign in… / Sign out (Anthropic's own flow in
//! a terminal, started by the person's click). The switch and the confirmation carry
//! `Effect::Trust`: only the person changes how Claude is used.

use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_ai::{claude_plan, setup};
use ferris_idea_core::ClaudeBackend;
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{SettingsEvent, SettingsView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// How often the install and sign-in terminals are watched, and for how long (behaviours 10, 12).
const WATCH_EVERY: Duration = Duration::from_secs(3);
const WATCH_FOR: Duration = Duration::from_secs(600);

impl SettingsView {
    /// The file that names the Claude Agent's sign-in token, beside the settings file.
    fn claude_token_file(&self, cx: &gpui::App) -> Option<PathBuf> {
        crate::appearance::ide_settings_file(cx).and_then(|f| {
            f.parent()
                .map(|d| d.join(crate::claude_token::ASSIGNMENT_FILE))
        })
    }

    /// The state of Claude and its features (`SPEC-0368` v2.5 behaviour 3): the one function of
    /// the settings, the latest check, the token assigned for this project and the system.
    pub(super) fn claude_state(&self, cx: &gpui::App) -> setup::Setup {
        self.claude_state_with(cx).0
    }

    /// [`Self::claude_state`] with whether a token is needed and assigned for this project.
    fn claude_state_with(&self, cx: &gpui::App) -> (setup::Setup, bool, bool) {
        let status = claude_plan::latest(&self.ide.ai.claude_program);
        let assigned = self
            .claude_token_file(cx)
            .as_deref()
            .and_then(crate::claude_token::assigned)
            .is_some();
        let needed = setup::TOKEN_REQUIRED && crate::claude_token::source(cx).is_some();
        let state = setup::state(
            &self.ide.ai,
            status.as_ref().map(|s| &s.check),
            if assigned {
                setup::TokenState::Assigned
            } else {
                setup::TokenState::Missing
            },
            needed,
            self.ai_key_stored == Some(true),
        );
        (state, needed, assigned)
    }

    /// How Claude is used now (`SPEC-0368` behaviour 1).
    pub fn claude_backend(&self) -> ClaudeBackend {
        self.ide.ai.claude_backend()
    }

    /// The switch (behaviour 1): API key ↔ My Claude plan. The first switch to the plan asks
    /// first (behaviour 3); the answer is remembered.
    pub fn toggle_claude_backend(&mut self, cx: &mut Context<Self>) {
        match self.claude_backend() {
            ClaudeBackend::Plan => self.set_claude_backend(ClaudeBackend::ApiKey, cx),
            ClaudeBackend::ApiKey if self.ide.ai.claude_plan_confirmed => {
                self.set_claude_backend(ClaudeBackend::Plan, cx)
            }
            ClaudeBackend::ApiKey => {
                self.claude_confirming = true;
                self.claude_answer_plan = false;
                cx.notify();
            }
        }
    }

    /// The answer to the first switch's question: Use my Claude plan, or Keep the API key.
    pub fn confirm_claude_plan(&mut self, use_plan: bool, cx: &mut Context<Self>) {
        self.claude_confirming = false;
        if use_plan {
            self.set_claude_backend(ClaudeBackend::Plan, cx);
        } else {
            cx.notify();
        }
    }

    /// Whether the keys answer the first switch's question: it is shown and its row is selected.
    fn claude_question_has_keys(&self) -> bool {
        self.claude_confirming
            && self.page == crate::settings_model::Page::Ai
            && self.selected == 7
            && self.key_zone() == super::key_zones::KeyZone::Page
    }

    /// The question by keyboard alone (behaviour 1): Keep the API key has the keys first, so a
    /// repeated Enter changes nothing. `false`: the key is not the question's.
    pub(super) fn claude_question_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if !self.claude_question_has_keys() {
            return false;
        }
        match key {
            "left" => self.claude_answer_plan = true,
            "right" => self.claude_answer_plan = false,
            "enter" | "space" => self.confirm_claude_plan(self.claude_answer_plan, cx),
            "escape" => self.confirm_claude_plan(false, cx),
            _ => return false,
        }
        true
    }

    fn set_claude_backend(&mut self, backend: ClaudeBackend, cx: &mut Context<Self>) {
        let before = self.ide.clone();
        self.change_ide(
            |s| {
                s.ai.claude_backend = Some(backend);
                // Only reached for the plan once its question is answered (behaviour 3).
                s.ai.claude_plan_confirmed |= backend == ClaudeBackend::Plan;
            },
            cx,
        );
        let note = match backend {
            ClaudeBackend::Plan => {
                "Claude: My Claude plan — Claude Code runs with your own sign-in"
            }
            ClaudeBackend::ApiKey => "Claude: API key — Claude Code is never started for an answer",
        };
        self.say_of_change(&before, note.into());
        if backend == ClaudeBackend::Plan {
            self.check_claude(cx);
        }
        cx.notify();
    }

    /// Finds and checks Claude Code and its sign-in in the background (behaviours 8, 9, 11;
    /// Check again).
    pub fn check_claude(&mut self, cx: &mut Context<Self>) {
        let configured = self.ide.ai.claude_program.clone();
        self.claude_checking = true;
        let task = cx
            .background_executor()
            .spawn(async move { claude_plan::check_now(&configured) });
        cx.spawn(async move |this, cx| {
            let _ = task.await;
            let _ = this.update(cx, |this, cx| {
                this.claude_checking = false;
                this.claude_seen = claude_plan::generation();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Redraws while a watch of behaviours 10 and 12 runs, whenever its check changed.
    fn follow_claude_watch(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let end = std::time::Instant::now() + WATCH_FOR;
            while std::time::Instant::now() < end {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let gone = this
                    .update(cx, |this, cx| {
                        let now = claude_plan::generation();
                        if now != this.claude_seen {
                            this.claude_seen = now;
                            cx.notify();
                        }
                    })
                    .is_err();
                if gone {
                    break;
                }
            }
        })
        .detach();
    }

    /// The program now, found again (cheap: no process runs).
    fn claude_program(&self) -> Option<PathBuf> {
        claude_plan::find(&self.ide.ai.claude_program)
            .ok()
            .map(|p| p.path)
    }

    /// Sign in… (behaviour 12): `claude auth login` runs in a new terminal tab of the project,
    /// Anthropic's own flow in Anthropic's program; the state is checked every 3 s meanwhile.
    pub fn claude_sign_in(&mut self, cx: &mut Context<Self>) {
        let Some(program) = self.claude_program() else {
            self.claude_installing = true;
            cx.notify();
            return;
        };
        claude_plan::watch(self.ide.ai.claude_program.clone(), WATCH_EVERY, WATCH_FOR);
        self.follow_claude_watch(cx);
        cx.emit(SettingsEvent::RunInTerminal(claude_plan::sign_in_command(
            &program,
        )));
    }

    /// Sign out (behaviour 12): `claude auth logout` the same way.
    pub fn claude_sign_out(&mut self, cx: &mut Context<Self>) {
        if let Some(program) = self.claude_program() {
            claude_plan::watch(self.ide.ai.claude_program.clone(), WATCH_EVERY, WATCH_FOR);
            cx.emit(SettingsEvent::RunInTerminal(claude_plan::sign_out_command(
                &program,
            )));
        }
    }

    /// Open in terminal (behaviour 10): the install way's command typed into a new terminal tab,
    /// not run; the program is looked for every 3 s meanwhile.
    pub fn claude_install(&mut self, way: usize, cx: &mut Context<Self>) {
        let Some(w) = claude_plan::install_ways().get(way) else {
            return;
        };
        self.claude_installing = false;
        claude_plan::watch(self.ide.ai.claude_program.clone(), WATCH_EVERY, WATCH_FOR);
        self.follow_claude_watch(cx);
        cx.emit(SettingsEvent::TypeInTerminal(w.command.to_owned()));
    }

    /// Update in terminal: `claude update` typed, not run (behaviour 33, `version_too_old`).
    pub fn claude_update(&mut self, cx: &mut Context<Self>) {
        if let Some(program) = self.claude_program() {
            claude_plan::watch(self.ide.ai.claude_program.clone(), WATCH_EVERY, WATCH_FOR);
            cx.emit(SettingsEvent::TypeInTerminal(claude_plan::update_command(
                &program,
            )));
        }
    }

    /// Whether the first switch's question is shown (tests).
    pub fn claude_confirming(&self) -> bool {
        self.claude_confirming
    }

    /// The Claude row and, with the plan, the status block (behaviours 1, 3, 8–12).
    pub(super) fn claude_section(&self, selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let backend = self.claude_backend();
        let segment = |id: &'static str, label: &'static str, on: bool, to: ClaudeBackend| {
            crate::metrics::button(id, label, on)
                .relative()
                .semantics(
                    Semantics::new(Role::RadioButton)
                        .name(label)
                        .checked(on)
                        .test_id(id)
                        .action(AxAction::Click)
                        // Only the person switches how Claude is used (behaviour 1).
                        .effects(&[Effect::Trust]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.selected = 7;
                    if this.claude_backend() != to {
                        this.toggle_claude_backend(cx);
                    }
                }))
        };
        let value = match backend {
            ClaudeBackend::ApiKey => "API key",
            ClaudeBackend::Plan => "My Claude plan",
        };
        let mut block = div().flex().flex_col().gap_1().child(
            div()
                .id(("settings-ai", 7usize))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .rounded(px(4.))
                .when(selected, |d| d.child(self.row_in_view()))
                .relative()
                .semantics(
                    Semantics::new(Role::ListItem)
                        .name("Claude")
                        .value(value)
                        .test_id("settings-ai-7")
                        .announced(
                            selected
                                && self.key_zone() == super::key_zones::KeyZone::Page
                                && !self.claude_question_has_keys(),
                        )
                        .action(AxAction::Click)
                        .effects(&[Effect::Trust]),
                )
                .child(
                    div()
                        .w(px(132.))
                        .flex_none()
                        .text_color(c(p.ui_muted))
                        .child(super::setting_label("ai.claude_backend", "", p)),
                )
                .child(segment(
                    "settings-ai-claude-plan",
                    "My Claude plan",
                    backend == ClaudeBackend::Plan,
                    ClaudeBackend::Plan,
                ))
                .child(segment(
                    "settings-ai-claude-api-key",
                    "Anthropic API key",
                    backend == ClaudeBackend::ApiKey,
                    ClaudeBackend::ApiKey,
                ))
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.selected = 7;
                    this.toggle_claude_backend(cx);
                })),
        );
        let line = |id: String, text: String, warn: bool| {
            div()
                .text_xs()
                .text_color(c(if warn { p.ui_text } else { p.ui_muted }))
                .relative()
                .semantics(Semantics::new(Role::Label).name(text.clone()).test_id(id))
                .child(text)
        };
        // The answer of the question that has the keys.
        let answer = self
            .claude_question_has_keys()
            .then_some(if self.claude_answer_plan {
                "settings-ai-claude-confirm-plan"
            } else {
                "settings-ai-claude-confirm-keep"
            });
        let button = |id: &'static str, label: &'static str, effect: Effect| {
            crate::metrics::button(id, label, false)
                .relative()
                .when(answer == Some(id), |d| {
                    d.child(super::key_zones::focus_outline())
                })
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .announced(answer == Some(id))
                        .action(AxAction::Click)
                        .effects(&[effect]),
                )
        };
        if self.claude_confirming {
            block = block.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(c(p.separator))
                    .rounded(px(4.))
                    .child(line(
                        "settings-ai-claude-confirm-text".into(),
                        claude_plan::PLAN_NOTE.into(),
                        true,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(
                                    "settings-ai-claude-confirm-plan",
                                    "Use my Claude plan",
                                    Effect::Trust,
                                )
                                .on_click(cx.listener(
                                    |this, _: &gpui::ClickEvent, _, cx| {
                                        this.confirm_claude_plan(true, cx)
                                    },
                                )),
                            )
                            .child(
                                button(
                                    "settings-ai-claude-confirm-keep",
                                    "Keep the API key",
                                    Effect::None,
                                )
                                .on_click(cx.listener(
                                    |this, _: &gpui::ClickEvent, _, cx| {
                                        this.confirm_claude_plan(false, cx)
                                    },
                                )),
                            ),
                    ),
            );
        }
        // v2.5 behaviour 3: a headline, one line per feature, the sentence, one primary button
        // (the state's next step) and Details; computed by the one function of the settings,
        // the checked status, the token state and the system.
        let plan = backend == ClaudeBackend::Plan;
        let status = claude_plan::latest(&self.ide.ai.claude_program);
        let (state, needed, assigned) = self.claude_state_with(cx);
        let headline = match &state.headline {
            _ if plan && self.claude_checking && status.is_none() => {
                Some("Checking Claude Code…".to_owned())
            }
            Some(h) => Some(h.clone()),
            None if plan => Some("Not checked yet.".to_owned()),
            None => None,
        };
        if let Some(h) = headline {
            block = block.child(line("settings-ai-claude-headline".into(), h, false));
        }
        for (id, name, feature) in [
            ("settings-ai-claude-chat", "Chat", &state.chat),
            ("settings-ai-claude-agent", "Claude Agent", &state.agent),
        ] {
            if let Some(l) = feature {
                block = block.child(
                    div()
                        .flex()
                        .gap_2()
                        .text_xs()
                        .child(div().w(px(80.)).text_color(c(p.ui_muted)).child(name))
                        .child(
                            div()
                                .text_color(c(match l.state {
                                    setup::LineState::Needs => p.ui_muted,
                                    _ => p.ui_muted,
                                }))
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(l.text.clone())
                                        .value(l.state.id())
                                        .test_id(id),
                                )
                                .child(l.text.clone()),
                        ),
                );
            }
        }
        if plan {
            block = block.child(line(
                "settings-ai-claude-note".into(),
                claude_plan::PLAN_NOTE.into(),
                false,
            ));
        }
        let mut actions = div().flex().flex_wrap().gap_2();
        match state.next {
            Some(setup::NextStep::Install) => {
                actions = actions.child(
                    button(
                        "settings-ai-claude-install",
                        "Install Claude Code…",
                        Effect::None,
                    )
                    .on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.claude_installing = !this.claude_installing;
                            cx.notify();
                        },
                    )),
                )
            }
            Some(setup::NextStep::Update) => {
                actions = actions.child(
                    button(
                        "settings-ai-claude-update",
                        "Update in Terminal",
                        Effect::None,
                    )
                    .on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.claude_update(cx)),
                    ),
                )
            }
            // Anthropic's own sign-in runs in the terminal, by the person's click.
            Some(next @ (setup::NextStep::SignIn | setup::NextStep::SignInWithPlan)) => {
                actions = actions.child(
                    button("settings-ai-claude-sign-in", next.label(), Effect::Trust).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.claude_sign_in(cx)),
                    ),
                )
            }
            Some(next @ (setup::NextStep::Connect | setup::NextStep::ReplaceToken)) => {
                actions = actions.child(
                    button("settings-ai-claude-connect", next.label(), Effect::None).on_click(
                        cx.listener(|_, _: &gpui::ClickEvent, _, cx| {
                            cx.emit(SettingsEvent::ConnectClaudeAgent)
                        }),
                    ),
                )
            }
            Some(setup::NextStep::CheckAgain) => {
                actions = actions.child(
                    button("settings-ai-claude-check", "Check again", Effect::None).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.check_claude(cx)),
                    ),
                )
            }
            None => {}
        }
        let check_is_primary = state.next == Some(setup::NextStep::CheckAgain);
        // With a token assigned: no primary button, Replace Token… and Remove Token beside.
        if plan && needed && assigned {
            actions = actions
                .child(
                    button(
                        "settings-ai-claude-replace-token",
                        "Replace Token…",
                        Effect::None,
                    )
                    .on_click(cx.listener(|_, _: &gpui::ClickEvent, _, cx| {
                        cx.emit(SettingsEvent::ConnectClaudeAgent)
                    })),
                )
                .child(
                    crate::metrics::button(
                        "settings-ai-claude-remove-token",
                        "Remove Token",
                        false,
                    )
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name("Remove Token")
                            .test_id("settings-ai-claude-remove-token")
                            .action(AxAction::Click)
                            .effects(&[Effect::Trust])
                            // Only the person removes the Claude Agent's token.
                            .reserved(crate::semantics::Reserved::Decision),
                    )
                    .on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, _, cx| {
                            if let Some(f) = this.claude_token_file(cx) {
                                this.note = Some(match crate::claude_token::assign(&f, None) {
                                    Ok(()) => {
                                        "The Claude Agent has no sign-in token for this project."
                                            .into()
                                    }
                                    Err(e) => format!("The sign-in token was not removed: {e}"),
                                });
                            }
                            cx.notify();
                        },
                    )),
                );
        }
        let details = self.claude_details;
        actions = actions.child(
            div()
                .id("settings-ai-claude-details")
                .text_xs()
                .cursor_pointer()
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name("Details")
                        .test_id("settings-ai-claude-details")
                        .expanded(details)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(if details {
                    "Details ▾"
                } else {
                    "Details ▸"
                })
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.claude_details = !this.claude_details;
                    cx.notify();
                })),
        );
        block = block.child(actions);
        // Details: the program's path and version, the sign-in, Sign out and Check again.
        if details {
            let reason = status.as_ref().and_then(|s| s.check.reason());
            let lines: Vec<String> = match &status {
                Some(s) => s.lines.clone(),
                None => vec!["Not checked yet".into()],
            };
            let mut more = div().flex().flex_col().gap_1().pl_3();
            for (i, l) in lines.into_iter().enumerate() {
                more = more.child(line(
                    format!("settings-ai-claude-status-{i}"),
                    l,
                    reason.is_some(),
                ));
            }
            let mut buttons = div().flex().flex_wrap().gap_2();
            if reason.is_none() && status.is_some() {
                buttons = buttons.child(
                    button("settings-ai-claude-sign-out", "Sign out", Effect::Trust).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.claude_sign_out(cx)),
                    ),
                );
            }
            if !check_is_primary {
                buttons = buttons.child(
                    button("settings-ai-claude-check", "Check again", Effect::None).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.check_claude(cx)),
                    ),
                );
            }
            block = block.child(more.child(buttons));
        }
        if self.claude_installing {
            let mut sheet = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(4.))
                .child(line(
                    "settings-ai-claude-install-text".into(),
                    format!(
                        "Anthropic's ways to install Claude Code ({}). Open in terminal types the \
                         command into a new terminal tab; read it and press Return to run it.",
                        claude_plan::SETUP_PAGE
                    ),
                    false,
                ));
            for (i, w) in claude_plan::install_ways().iter().enumerate() {
                let id = format!("settings-ai-claude-install-{i}");
                sheet = sheet.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().w(px(120.)).child(w.name))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .child(w.command),
                        )
                        .child(
                            crate::metrics::button(
                                gpui::SharedString::from(id.clone()),
                                "Open in terminal",
                                false,
                            )
                            .relative()
                            .semantics(
                                Semantics::new(Role::Button)
                                    .name(format!("Open in terminal: {}", w.name))
                                    .test_id(id)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, _, cx| this.claude_install(i, cx),
                            )),
                        ),
                );
            }
            block = block.child(sheet);
        }
        block.into_any_element()
    }
}
