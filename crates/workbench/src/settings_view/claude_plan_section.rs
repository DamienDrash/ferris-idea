//! Settings › Tools › AI Assistant › Claude (`SPEC-0368` behaviours 1–3 and 8–12): the switch
//! between the Anthropic API key (the default) and the person's own Claude plan through their
//! installed Claude Code, the first switch's confirmation, the status block, the guided install
//! (the command typed into a terminal, not run) and Sign in… / Sign out (Anthropic's own flow in
//! a terminal, started by the person's click). The switch and the confirmation carry
//! `Effect::Trust`: only the person changes how Claude is used.

use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_ai::claude_plan;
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
                cx.notify();
            }
        }
    }

    /// The answer to the first switch's question: Use my Claude plan, or Keep the API key.
    pub fn confirm_claude_plan(&mut self, use_plan: bool, cx: &mut Context<Self>) {
        self.claude_confirming = false;
        if use_plan {
            self.change_ide(|s| s.ai.claude_plan_confirmed = true, cx);
            self.set_claude_backend(ClaudeBackend::Plan, cx);
        } else {
            cx.notify();
        }
    }

    fn set_claude_backend(&mut self, backend: ClaudeBackend, cx: &mut Context<Self>) {
        self.change_ide(|s| s.ai.claude_backend = Some(backend), cx);
        self.note = Some(match backend {
            ClaudeBackend::Plan => {
                "Claude: My Claude plan — Claude Code runs with your own sign-in".into()
            }
            ClaudeBackend::ApiKey => {
                "Claude: API key — Claude Code is never started for an answer".into()
            }
        });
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
                .when(selected, |d| d.bg(c(p.tree_selection_inactive)))
                .relative()
                .semantics(
                    Semantics::new(Role::ListItem)
                        .name("Claude")
                        .value(value)
                        .test_id("settings-ai-7")
                        .action(AxAction::Click)
                        .effects(&[Effect::Trust]),
                )
                .child(div().w(px(80.)).text_color(c(p.ui_muted)).child("Claude"))
                .child(segment(
                    "settings-ai-claude-api-key",
                    "API key",
                    backend == ClaudeBackend::ApiKey,
                    ClaudeBackend::ApiKey,
                ))
                .child(segment(
                    "settings-ai-claude-plan",
                    "My Claude plan",
                    backend == ClaudeBackend::Plan,
                    ClaudeBackend::Plan,
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_dim))
                        .child("Enter switches"),
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.selected = 7;
                    this.toggle_claude_backend(cx);
                })),
        );
        let line = |id: String, text: String, warn: bool| {
            div()
                .text_xs()
                .text_color(c(if warn { p.ui_muted } else { p.ui_dim }))
                .relative()
                .semantics(Semantics::new(Role::Label).name(text.clone()).test_id(id))
                .child(text)
        };
        let button = |id: &'static str, label: &'static str, effect: Effect| {
            crate::metrics::button(id, label, false)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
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
        if backend != ClaudeBackend::Plan {
            return block.into_any_element();
        }
        block = block.child(line(
            "settings-ai-claude-note".into(),
            claude_plan::PLAN_NOTE.into(),
            false,
        ));
        let status = claude_plan::latest(&self.ide.ai.claude_program);
        let reason = status.as_ref().and_then(|s| s.check.reason());
        let lines: Vec<String> = match &status {
            _ if self.claude_checking && status.is_none() => vec!["Checking Claude Code…".into()],
            Some(s) => s.lines.clone(),
            None => vec!["Not checked yet".into()],
        };
        for (i, l) in lines.into_iter().enumerate() {
            block = block.child(line(
                format!("settings-ai-claude-status-{i}"),
                l,
                reason.is_some(),
            ));
        }
        let code = reason.as_ref().map(|r| r.code());
        let mut actions = div().flex().flex_wrap().gap_2();
        if code == Some("not_installed") {
            actions = actions.child(
                button(
                    "settings-ai-claude-install",
                    "Install Claude Code…",
                    Effect::None,
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.claude_installing = !this.claude_installing;
                    cx.notify();
                })),
            );
        }
        if code == Some("version_too_old") {
            actions = actions.child(
                button(
                    "settings-ai-claude-update",
                    "Update in terminal",
                    Effect::None,
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.claude_update(cx))),
            );
        }
        if matches!(code, Some("not_signed_in" | "not_a_plan")) {
            actions = actions.child(
                // Anthropic's own sign-in runs in the terminal, by the person's click.
                button("settings-ai-claude-sign-in", "Sign in…", Effect::Trust).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.claude_sign_in(cx)),
                ),
            );
        }
        if code.is_none() && status.is_some() {
            actions = actions.child(
                button("settings-ai-claude-sign-out", "Sign out", Effect::Trust).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.claude_sign_out(cx)),
                ),
            );
        }
        actions = actions.child(
            button("settings-ai-claude-check", "Check again", Effect::None)
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.check_claude(cx))),
        );
        block = block.child(actions);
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
