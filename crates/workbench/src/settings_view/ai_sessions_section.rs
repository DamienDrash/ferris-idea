//! Settings › Tools › AI Assistant › Sessions and agents (`SPEC-0363` behaviour 72): the
//! notification switches, "Approve with the keyboard" (behaviour 30) and "Show No sign of life
//! after" (behaviour 11). The section keeps a draft: Apply takes it, Revert drops it (the pattern
//! of `SPEC-0138` behaviour 13). A keyboard choice other than Pointer only, and Apply while the
//! draft holds one, carry `Effect::Trust`: only the person switches the keyboard path on.

use ferris_idea_ai::presence_check;
use ferris_idea_core::{AiSessionSettings, KeyboardApproval, NO_SIGN_OF_LIFE_SECS};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::SettingsView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// Steps of "Show No sign of life after".
const SECONDS_STEP: u64 = 15;

impl SettingsView {
    /// The section's values as shown: the draft, else what is saved.
    pub fn ai_sessions_shown(&self) -> AiSessionSettings {
        self.ai_sessions_draft
            .clone()
            .unwrap_or_else(|| self.ide.ai.sessions.clone())
    }

    /// Changes the section's draft (nothing is saved before Apply).
    pub fn change_ai_sessions(
        &mut self,
        change: impl FnOnce(&mut AiSessionSettings),
        cx: &mut Context<Self>,
    ) {
        let mut d = self.ai_sessions_shown();
        change(&mut d);
        d.no_sign_of_life_secs = d
            .no_sign_of_life_secs
            .clamp(NO_SIGN_OF_LIFE_SECS.0, NO_SIGN_OF_LIFE_SECS.1);
        self.ai_sessions_draft = (d != self.ide.ai.sessions).then_some(d);
        cx.notify();
    }

    /// Apply: saves the draft.
    pub fn apply_ai_sessions(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.ai_sessions_draft.take() {
            self.change_ide(|s| s.ai.sessions = d, cx);
        }
        cx.notify();
    }

    /// Revert: drops the draft.
    pub fn revert_ai_sessions(&mut self, cx: &mut Context<Self>) {
        self.ai_sessions_draft = None;
        cx.notify();
    }

    /// The section, drawn at the end of the AI Assistant page.
    pub(super) fn ai_sessions_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let d = self.ai_sessions_shown();
        let pending = self.ai_sessions_draft.is_some();
        let system = presence_check::system().availability();
        let check = |id: &'static str, label: &'static str, on: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .relative()
                .semantics(
                    Semantics::new(Role::CheckBox)
                        .name(label)
                        .checked(on)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .child(if on { "☑" } else { "☐" })
                .child(label)
        };
        let mut keyboard = div().flex().flex_wrap().items_center().gap_2();
        for k in KeyboardApproval::ALL {
            let offered = k != KeyboardApproval::SystemCheck || system.is_available();
            let id = format!("settings-ai-keyboard-{}", k.id());
            let chosen = d.keyboard_approval == k;
            keyboard = keyboard.child(
                crate::metrics::button(gpui::SharedString::from(id.clone()), k.label(), chosen)
                    .when(!offered, |b| b.opacity(0.5))
                    .relative()
                    .semantics(
                        Semantics::new(Role::RadioButton)
                            .name(k.label())
                            .checked(chosen)
                            .enabled(offered)
                            .test_id(id)
                            .action(AxAction::Click)
                            // Switching the keyboard path on is the person's act (behaviour 30).
                            .effects(&[if k == KeyboardApproval::Pointer {
                                Effect::None
                            } else {
                                Effect::Trust
                            }]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        if offered {
                            this.change_ai_sessions(|s| s.keyboard_approval = k, cx);
                        }
                    })),
            );
        }
        let mut notes = vec![
            "Pointer only: Allow once and Sign in need a click. Space twice: Space arms a focused \
             Allow once after a second, a second Space within 2 seconds allows; Enter never does. \
             System check: Space opens the system's own check (Touch ID, Windows Hello, polkit)."
                .to_owned(),
        ];
        if let presence_check::PresenceAvailability::Unavailable(why) = &system {
            notes.push(format!("System check is not offered: {why}"));
        }
        if let Some(n) = crate::ai_chat_view::keyboard_platform_note() {
            notes.push(n.to_owned());
        }
        let secs = d.no_sign_of_life_secs;
        let step = |id: &'static str, label: &'static str, by: i64| {
            crate::metrics::button(id, label, false)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.change_ai_sessions(
                        |s| {
                            s.no_sign_of_life_secs =
                                (s.no_sign_of_life_secs as i64 + by).max(0) as u64;
                        },
                        cx,
                    )
                }))
        };
        let trust_apply = pending && d.keyboard_approval != KeyboardApproval::Pointer;
        div()
            .mt_2()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .relative()
                    .semantics(
                        Semantics::new(Role::Heading)
                            .name("Sessions and agents")
                            .test_id("settings-ai-sessions"),
                    )
                    .child("Sessions and agents"),
            )
            .child(
                check(
                    "settings-ai-notify-needs-me",
                    "Notify when a session needs me",
                    d.notify_needs_me,
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.change_ai_sessions(|s| s.notify_needs_me = !s.notify_needs_me, cx)
                })),
            )
            .child(
                check(
                    "settings-ai-notify-turn-end",
                    "Notify when a turn ends",
                    d.notify_turn_end,
                )
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.change_ai_sessions(|s| s.notify_turn_end = !s.notify_turn_end, cx)
                })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .child("Approve with the keyboard"),
                    )
                    .child(keyboard),
            )
            .children(notes.into_iter().enumerate().map(|(i, n)| {
                // Wrapped to the page's width (hand test 223).
                div()
                    .w_full()
                    .min_w_0()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(n.clone())
                            .test_id(format!("settings-ai-keyboard-note-{i}")),
                    )
                    .child(n)
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .child("Show No sign of life after"),
                    )
                    .child(step(
                        "settings-ai-silence-less",
                        "−",
                        -(SECONDS_STEP as i64),
                    ))
                    .child(
                        div()
                            .relative()
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(format!("{secs} s"))
                                    .test_id("settings-ai-silence"),
                            )
                            .child(format!("{secs} s")),
                    )
                    .child(step("settings-ai-silence-more", "+", SECONDS_STEP as i64)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        crate::metrics::button("settings-ai-sessions-apply", "Apply", pending)
                            .when(!pending, |b| b.opacity(0.5))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Button)
                                    .name("Apply")
                                    .enabled(pending)
                                    .test_id("settings-ai-sessions-apply")
                                    .action(AxAction::Click)
                                    .effects(&[if trust_apply {
                                        Effect::Trust
                                    } else {
                                        Effect::None
                                    }]),
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.apply_ai_sessions(cx)
                            })),
                    )
                    .child(
                        crate::metrics::button("settings-ai-sessions-revert", "Revert", false)
                            .when(!pending, |b| b.opacity(0.5))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Button)
                                    .name("Revert")
                                    .enabled(pending)
                                    .test_id("settings-ai-sessions-revert")
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.revert_ai_sessions(cx)
                            })),
                    )
                    .when(pending, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Status)
                                        .name("not applied")
                                        .test_id("settings-ai-sessions-pending"),
                                )
                                .child("not applied"),
                        )
                    }),
            )
            .child(div().h(px(4.)))
            .into_any_element()
    }
}
