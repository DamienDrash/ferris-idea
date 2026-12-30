//! Settings › Tools › AI Assistant › Sessions and agents (`SPEC-0363` behaviour 72): the
//! notification switches, "Approve with the keyboard" (behaviour 30) and "Show No sign of life
//! after" (behaviour 11). Each is a row of the page and applies at once (`SPEC-0388` behaviours 17
//! and 68). A keyboard choice other than Pointer only lowers security: its row asks first, by
//! mouse and by key alike (`SPEC-0388` behaviours 48 and 51), and only the person can answer.

use ferris_idea_ai::presence_check;
use ferris_idea_core::{KeyboardApproval, NO_SIGN_OF_LIFE_SECS};
use ferris_idea_i18n::{protected, t};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

use super::options::Mark;
use super::{AI_OPTION_ROWS, SettingsView, key_zones, setting_label};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::Page;
use crate::settings_rows::label_of;
use crate::workbench_view::c;

/// Steps of "Show No sign of life after".
const SECONDS_STEP: i64 = 15;

/// The section's rows on the AI page, after its fields.
pub(crate) const NEEDS_ME_ROW: usize = AI_OPTION_ROWS + 5;
pub(crate) const TURN_END_ROW: usize = NEEDS_ME_ROW + 1;
pub(crate) const APPROVAL_ROW: usize = NEEDS_ME_ROW + 2;
pub(crate) const SILENCE_ROW: usize = NEEDS_ME_ROW + 3;

/// The question of "Approve with the keyboard": the choice asked about and whether "Turn on" has
/// the keys; "Keep off" has them first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ApprovalAsked {
    to: KeyboardApproval,
    turn_on: bool,
}

fn offered(k: KeyboardApproval) -> bool {
    k != KeyboardApproval::SystemCheck || presence_check::system().availability().is_available()
}

impl SettingsView {
    /// Space, Enter or a click on one of the two switches.
    pub(super) fn toggle_session_notice(&mut self, row: usize, cx: &mut Context<Self>) {
        self.change_ide(
            |s| {
                let on = match row {
                    NEEDS_ME_ROW => &mut s.ai.sessions.notify_needs_me,
                    _ => &mut s.ai.sessions.notify_turn_end,
                };
                *on = !*on;
            },
            cx,
        );
    }

    fn step_silence(&mut self, by: i64, cx: &mut Context<Self>) {
        self.change_ide(
            |s| {
                let to = s.ai.sessions.no_sign_of_life_secs as i64 + by * SECONDS_STEP;
                s.ai.sessions.no_sign_of_life_secs =
                    (to.max(0) as u64).clamp(NO_SIGN_OF_LIFE_SECS.0, NO_SIGN_OF_LIFE_SECS.1);
            },
            cx,
        );
    }

    /// Chooses `k`: back to Pointer only at once, anything else after the row's question.
    fn choose_approval(&mut self, k: KeyboardApproval, cx: &mut Context<Self>) {
        self.approval_asked = None;
        if !offered(k) || k == self.ide.ai.sessions.keyboard_approval {
            return;
        }
        if k == KeyboardApproval::Pointer {
            self.change_ide(|s| s.ai.sessions.keyboard_approval = k, cx);
        } else {
            self.approval_asked = Some(ApprovalAsked {
                to: k,
                turn_on: false,
            });
        }
    }

    /// The question's answers have the keys, not the row.
    pub(super) fn approval_answers_have_keys(&self) -> bool {
        self.approval_asked.is_some() && self.page == Page::Ai && self.selected == APPROVAL_ROW
    }

    fn answer_approval(&mut self, turn_on: bool, cx: &mut Context<Self>) {
        let Some(asked) = self.approval_asked.take() else {
            return;
        };
        if turn_on && offered(asked.to) {
            let before = self.ide.clone();
            self.change_ide(|s| s.ai.sessions.keyboard_approval = asked.to, cx);
            // The status line repeats what is exposed (SPEC-0388 behaviour 48).
            self.say_of_change(&before, protected!("rights-approval-exposes").to_string());
        }
    }

    /// A key on one of the section's rows; `false`: it is not theirs.
    pub(super) fn session_row_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if self.page != Page::Ai || self.misses() {
            return false;
        }
        if self.selected == APPROVAL_ROW
            && let Some(asked) = &mut self.approval_asked
        {
            match key {
                "left" => asked.turn_on = false,
                "right" => asked.turn_on = true,
                "enter" | "space" => {
                    let turn_on = asked.turn_on;
                    self.answer_approval(turn_on, cx);
                }
                "escape" => self.answer_approval(false, cx),
                // The row is left: nothing was switched.
                "up" | "down" => {
                    self.approval_asked = None;
                    return false;
                }
                _ => return false,
            }
            return true;
        }
        match (self.selected, key) {
            (NEEDS_ME_ROW | TURN_END_ROW, "enter" | "space") => {
                self.toggle_session_notice(self.selected, cx)
            }
            (APPROVAL_ROW, "left" | "right") => {
                let all: Vec<_> = (KeyboardApproval::ALL.into_iter())
                    .filter(|k| offered(*k))
                    .collect();
                let now = self.ide.ai.sessions.keyboard_approval;
                let at = all.iter().position(|k| *k == now).unwrap_or(0);
                let next = if key == "left" {
                    at.checked_sub(1)
                } else {
                    Some(at + 1)
                };
                if let Some(k) = next.and_then(|i| all.get(i)) {
                    self.choose_approval(*k, cx);
                }
            }
            (SILENCE_ROW, "left" | "-") => self.step_silence(-1, cx),
            (SILENCE_ROW, "right" | "+" | "=") => self.step_silence(1, cx),
            // Nothing to press on these rows themselves.
            (APPROVAL_ROW | SILENCE_ROW, "enter" | "space") => {}
            _ => return false,
        }
        true
    }

    /// A row of the section with a label and controls after it.
    fn session_row(
        &self,
        row: usize,
        key: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        div()
            .id(("settings-ai", row))
            .relative()
            .min_h(px(28.))
            .px_2()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .rounded(px(4.))
            .when(self.selected == row, |d| d.child(self.row_in_view()))
            .child(div().text_color(c(p.ui_muted)).child(setting_label(
                key,
                &self.label_query(),
                p,
            )))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                this.give_page_keys(row, window, cx);
                cx.notify();
            }))
    }

    /// The question under "Approve with the keyboard" while a choice waits for its answer.
    fn approval_question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let asked = self.approval_asked?;
        let p = Palette::current();
        let keys = self.approval_answers_have_keys() && self.key_zone() == key_zones::KeyZone::Page;
        let button = |id: &'static str, label: String, turn_on: bool| {
            let on = keys && asked.turn_on == turn_on;
            let node = Semantics::new(Role::Button)
                .name(label.clone())
                .test_id(id)
                .focused(on)
                .action(AxAction::Click);
            crate::metrics::button(id, label, false)
                .flex_none()
                .relative()
                .when(on, |d| d.child(key_zones::focus_outline()))
                .semantics(if turn_on {
                    node.effects(&[Effect::Trust]).reserved(Reserved::Settings)
                } else {
                    node.effects(&[Effect::None])
                })
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.give_page_keys(APPROVAL_ROW, window, cx);
                    this.answer_approval(turn_on, cx);
                    cx.notify();
                }))
        };
        let exposes = protected!("rights-approval-exposes").to_string();
        Some(
            div()
                .relative()
                .when(keys, |d| {
                    d.child(key_zones::row_in_view(
                        self.reveal_row.clone(),
                        self.page_scroll.clone(),
                        false,
                        px(0.),
                    ))
                })
                .px_2()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(crate::icon_images::icon("status/warning"))
                .child(
                    div()
                        .min_w_0()
                        .text_color(c(p.ui_text))
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(exposes.clone())
                                .test_id("settings-ai-approval-exposes"),
                        )
                        .child(exposes),
                )
                .child(button(
                    "settings-ai-approval-keep",
                    protected!("rights-keep-off").to_string(),
                    false,
                ))
                .child(button(
                    "settings-ai-approval-turn-on",
                    protected!("rights-turn-on", choice = asked.to.label()).to_string(),
                    true,
                ))
                .into_any_element(),
        )
    }

    /// The section, drawn at the end of the AI Assistant page.
    pub(super) fn ai_sessions_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let d = self.ide.ai.sessions.clone();
        let system = presence_check::system().availability();
        let mut keyboard = div().flex().flex_wrap().items_center().gap_2();
        for k in KeyboardApproval::ALL {
            let offered = offered(k);
            let id = format!("settings-ai-keyboard-{}", k.id());
            let chosen = d.keyboard_approval == k;
            keyboard = keyboard.child(
                crate::metrics::button(SharedString::from(id.clone()), k.label(), chosen)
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
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.give_page_keys(APPROVAL_ROW, window, cx);
                        this.choose_approval(k, cx);
                        cx.notify();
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
        let step = |id: &'static str,
                    label: &'static str,
                    name: String,
                    by: i64,
                    cx: &mut Context<Self>| {
            crate::metrics::button(id, label, false)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(name)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[Effect::Write]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.give_page_keys(SILENCE_ROW, window, cx);
                    this.step_silence(by, cx);
                    cx.notify();
                }))
        };
        let silence = label_of("ai.sessions.no_sign_of_life_secs");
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
            .child(self.option_row(
                ("settings-ai", NEEDS_ME_ROW),
                "settings-ai-notify-needs-me".into(),
                Mark::Check(d.notify_needs_me),
                label_of("ai.sessions.notify_needs_me"),
                cx,
            ))
            .child(self.option_row(
                ("settings-ai", TURN_END_ROW),
                "settings-ai-notify-turn-end".into(),
                Mark::Check(d.notify_turn_end),
                label_of("ai.sessions.notify_turn_end"),
                cx,
            ))
            .child(
                self.session_row(APPROVAL_ROW, "ai.sessions.keyboard_approval", cx)
                    .child(keyboard),
            )
            .children(self.approval_question(cx))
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
                self.session_row(SILENCE_ROW, "ai.sessions.no_sign_of_life_secs", cx)
                    .child(step(
                        "settings-ai-silence-less",
                        "−",
                        t!("settings-decrease", field = silence),
                        -1,
                        cx,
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
                    .child(step(
                        "settings-ai-silence-more",
                        "+",
                        t!("settings-increase", field = silence),
                        1,
                        cx,
                    )),
            )
            .child(div().h(px(4.)))
            .into_any_element()
    }
}
