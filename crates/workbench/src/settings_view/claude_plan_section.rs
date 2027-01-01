//! Settings › Tools › AI Assistant › Claude (`SPEC-0368` behaviours 1–3 and 8–12): the switch
//! between the Anthropic API key (the default) and the person's own Claude plan through their
//! installed Claude Code, the first switch's confirmation, the status block, the guided install
//! (the command typed into a terminal, not run) and Sign in… / Sign out (Anthropic's own flow in
//! a terminal, started by the person's click). The switch and the confirmation carry
//! `Effect::Trust`: only the person changes how Claude is used.

use ferris_idea_i18n::{Protected, protected, t};
use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_ai::{claude_plan, setup};
use ferris_idea_core::ClaudeBackend;
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::ai_buttons::AiButton;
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
    pub(super) fn claude_state_with(&self, cx: &gpui::App) -> (setup::Setup, bool, bool) {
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
            "enter" | "space" if self.claude_answer_plan && self.not_the_persons_key() => {}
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
            ClaudeBackend::Plan => protected!("settings-claude-now-plan"),
            ClaudeBackend::ApiKey => protected!("settings-claude-now-key"),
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

    /// Remove Token: the Claude Agent has none for this project afterwards.
    pub(super) fn remove_claude_token(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.claude_token_file(cx) {
            self.note = Some(match crate::claude_token::assign(&f, None) {
                Ok(()) => protected!("settings-claude-no-token").to_string(),
                Err(e) => {
                    protected!("settings-claude-token-stays", why = e.to_string()).to_string()
                }
            });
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
        let segment = |id: &'static str, label: String, on: bool, to: ClaudeBackend| {
            crate::metrics::button(id, label.clone(), on)
                // Never narrower than its word: the choice moves to the next line instead.
                .flex_none()
                .debug_selector(move || id.into())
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
            ClaudeBackend::ApiKey => protected!("settings-claude-api-key").to_string(),
            ClaudeBackend::Plan => protected!("settings-part-my-claude-plan").to_string(),
        };
        let mut block = div().flex().flex_col().gap_1().child(
            div()
                .id(("settings-ai", 7usize))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .px_2()
                .rounded(px(4.))
                .when(selected, |d| d.child(self.row_in_view()))
                .relative()
                .semantics(
                    Semantics::new(Role::ListItem)
                        .name(protected!("settings-part-claude"))
                        .value(value)
                        .test_id("settings-ai-7")
                        .announced(
                            selected
                                && self.key_zone() == super::key_zones::KeyZone::Page
                                && !self.claude_question_has_keys()
                                && self.focused_ai_button().is_none(),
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
                    protected!("settings-part-my-claude-plan").to_string(),
                    backend == ClaudeBackend::Plan,
                    ClaudeBackend::Plan,
                ))
                .child(segment(
                    "settings-ai-claude-api-key",
                    protected!("settings-part-anthropic-api-key").to_string(),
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
        let button = |id: &'static str, label: Protected, effect: Effect| {
            crate::metrics::button(id, label.to_string(), false)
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
                        protected!("settings-claude-plan-note").to_string(),
                        true,
                    ))
                    .children(crate::language::own_words())
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button(
                                    "settings-ai-claude-confirm-plan",
                                    protected!("settings-claude-use-plan"),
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
                                    protected!("settings-claude-keep-key"),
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
        let state = self.claude_state(cx);
        let headline = match &state.headline {
            _ if plan && self.claude_checking && status.is_none() => {
                Some(t!("settings-claude-checking"))
            }
            Some(h) => Some(crate::crate_words::said(h)),
            None if plan => Some(t!("settings-claude-unchecked-line")),
            None => None,
        };
        if let Some(h) = headline {
            block = block.child(line("settings-ai-claude-headline".into(), h, false));
        }
        for (id, name, feature) in [
            (
                "settings-ai-claude-chat",
                t!("settings-part-chat"),
                &state.chat,
            ),
            (
                "settings-ai-claude-agent",
                t!("settings-claude-agent-name"),
                &state.agent,
            ),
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
                                        .name(crate::crate_words::said(&l.text))
                                        .value(l.state.id())
                                        .test_id(id),
                                )
                                .child(crate::crate_words::said(&l.text)),
                        ),
                );
            }
        }
        if plan {
            block = block.child(line(
                "settings-ai-claude-note".into(),
                protected!("settings-claude-plan-note").to_string(),
                false,
            ));
        }
        // The next step first; Sign out and Check again stand under Details, the install ways in
        // their sheet.
        let buttons = self.claude_buttons(cx);
        let under = |b: &AiButton| match b {
            AiButton::SignOut => true,
            AiButton::Check => state.next != Some(setup::NextStep::CheckAgain),
            _ => false,
        };
        let mut actions = div().flex().flex_wrap().gap_2();
        for b in &buttons {
            if !under(b) && !matches!(b, AiButton::Way(_)) {
                actions = actions.child(self.ai_button(*b, cx));
            }
        }
        block = block.child(actions);
        // Details: the program's path and version, the sign-in, Sign out and Check again.
        if self.claude_details {
            let reason = status.as_ref().and_then(|s| s.check.reason());
            let lines: Vec<String> = match &status {
                Some(s) => s.lines.clone(),
                None => vec![t!("settings-claude-unchecked")],
            };
            let mut more = div().flex().flex_col().gap_1().pl_3();
            for (i, l) in lines.into_iter().enumerate() {
                more = more.child(line(
                    format!("settings-ai-claude-status-{i}"),
                    l,
                    reason.is_some(),
                ));
            }
            let mut below = div().flex().flex_wrap().gap_2();
            for b in buttons.iter().filter(|b| under(b)) {
                below = below.child(self.ai_button(*b, cx));
            }
            block = block.child(more.child(below));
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
                    t!("settings-claude-install", page = claude_plan::SETUP_PAGE),
                    false,
                ));
            for (i, w) in claude_plan::install_ways().iter().enumerate() {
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
                        .child(self.ai_button(AiButton::Way(i), cx)),
                );
            }
            block = block.child(sheet);
        }
        block.into_any_element()
    }
}
