//! The answer place (`SPEC-0061` v27 behaviour 74): what an action did, or why it was refused, stands
//! from the left of the status bar until it is dismissed or the next action begins (`SPEC-0070` v16
//! behaviour 4d), with at most one button that has a key.

use ferris_idea_i18n::t;
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_ui::tooltip::Tip;
use ferris_idea_uidriver::security::{effects_of_action, reserved_action};
use gpui::{App, ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px};

use super::{Area, WorkbenchView, c};
use crate::icon_images::icon;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::status_note_model::{AnswerButton, Kind, StatusAnswer};
use crate::tips::Tipped;

/// The action that presses the button of the answer.
pub(super) const PRESS_ANSWER: &str = "FerrisIDEA.PressAnswer";

/// Height of a line of the sentence.
const LINE: f32 = 16.;

/// Whether action `id` starts, writes or changes something, so that the answer before it is over.
/// One whose effect is not declared (Escape to the editor) does not count: an answer rather stays too
/// long than goes too soon. Pressing the button needs the answer itself.
fn is_next(id: &str) -> bool {
    let shows = ToolWindow::ALL.into_iter().any(|w| w.action() == id) || id.contains("Completion");
    !shows
        && id != PRESS_ANSWER
        && effects_of_action(id).is_some_and(|e| e.iter().any(|e| *e != Effect::None))
}

/// `said` with what pressing its button does, the action `id`: a program may press only what
/// it may do itself, and never "Trust Project…" (`SPEC-0319` behaviour 35).
pub(crate) fn does(said: Semantics, id: &str) -> Semantics {
    let effects = effects_of_action(id);
    let reserved = match &effects {
        None => Some(Reserved::Decision),
        Some(e) if e.contains(&Effect::Trust) => Some(Reserved::Trust),
        Some(_) => reserved_action(id),
    };
    let said = said.effects(&effects.unwrap_or_default());
    match reserved {
        Some(why) => said.reserved(why),
        None => said,
    }
}

/// The button of an answer, `key` beside its label.
pub(super) fn answer_button(test_id: String, button: &AnswerButton, key: String) -> Stateful<Div> {
    let p = Palette::current();
    let said = Semantics::new(Role::Button)
        .name(button.label.clone())
        .test_id(test_id.clone())
        .action(AxAction::Click);
    let label = div()
        .flex()
        .items_center()
        .gap_2()
        .whitespace_nowrap()
        .text_color(c(p.ui_text))
        .child(button.label.clone())
        .when(!key.is_empty(), |d| {
            d.child(div().text_xs().text_color(c(p.ui_muted)).child(key))
        });
    crate::metrics::button(gpui::SharedString::from(test_id), label, false)
        .map(crate::welcome_view::stop)
        .flex_none()
        .min_w_0()
        .h(px(22.))
        .px(px(8.))
        .semantics(does(said, &button.action))
}

impl WorkbenchView {
    /// The answer in the status bar, if one stands: not a passing hint, and not a success while
    /// Success Notes is off. A kind that was only guessed never hides an answer.
    pub(super) fn shown_answer(&self, cx: &App) -> Option<StatusAnswer> {
        let answer = self.status_answer()?;
        if self.status_is_passing_hint() {
            return None;
        }
        let success = answer.kind == Kind::Info
            && answer.button.is_none()
            && self.notifications.was_given(&answer);
        let shown = !success || crate::appearance::ide_settings(cx).appearance.success_notes;
        shown.then_some(answer)
    }

    /// The next action begins: the answer before it is over.
    pub(super) fn next_action(&mut self) {
        self.status = None;
        self.notifications.over();
    }

    /// A document was saved: the answer that stood before is over. One that has not been drawn yet
    /// belongs to what saved the document, such as the start it was saved for.
    pub(super) fn document_saved(&mut self) {
        if self.notifications.is_drawn(self.status_answer().as_ref()) {
            self.next_action();
        }
    }

    /// A file opened: a note that something is under way ("Looking for …") is over, an answer
    /// stands on.
    pub(super) fn progress_over(&mut self) {
        self.status.take_if(|note| note.ends_with('…'));
    }

    /// Carries out a workbench action by id; returns whether it is one (behaviour 6 of SPEC-0059,
    /// also used by Search Everywhere, SPEC-0067). The answer before it goes, unless it does not
    /// apply.
    pub(super) fn run_action(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let before = self.status.take_if(|_| is_next(id));
        let ran = self.carry_out(id, window, cx);
        if before.is_some() {
            if ran {
                self.notifications.shown_again();
            } else if self.status.is_none() {
                self.status = before;
            }
        }
        ran
    }

    /// Presses the button of the answer, from wherever the keyboard is.
    pub(super) fn press_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(button) = self.shown_answer(cx).and_then(|a| a.button) {
            self.dismiss_answer(window, cx);
            self.menu_action(&button.action, window, cx);
        }
    }

    /// Dismisses the answer; the focus leaves a button that goes with it.
    pub(super) fn dismiss_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focused_area(window, cx) == Some(Area::Status) {
            self.focus_active(window, cx);
        }
        self.next_action();
        cx.notify();
    }

    /// `answer` to a start that was refused; "Trust Project…" is its button when that is the
    /// reason. It only opens the trust question (`SPEC-0278` v9 behaviour 7a).
    pub(super) fn answer_refused_start(&mut self, why: String, cx: &mut Context<Self>) {
        let answer = StatusAnswer::failure(why);
        let answer = if self.in_safe_mode() {
            answer.with_button(
                ferris_idea_i18n::protected!("answer-trust").to_string(),
                "TrustProject",
            )
        } else {
            answer
        };
        self.set_answer(answer, cx);
    }

    /// Switches the notes on success off or on and saves that.
    pub(super) fn toggle_success_notes(&mut self, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.success_notes = !s.appearance.success_notes;
        if let Err(e) = crate::appearance::set_ide_settings(s, cx) {
            self.set_answer(
                StatusAnswer::failure(t!("e4-settings-not-saved", why = e.to_string())),
                cx,
            );
        }
        cx.refresh_windows();
    }

    /// The answer in the place of the path: icon, sentence, button and cross. The sentence has as
    /// many lines as the bar holds, so the bar keeps its height.
    pub(super) fn answer_place(&self, answer: StatusAnswer, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let room = p.metrics.status.height - p.metrics.status.top_border;
        let lines = if room >= 2. * LINE { 2 } else { 1 };
        let dismiss = ferris_idea_i18n::t!("answer-dismiss");
        let button = answer.button.as_ref().map(|b| {
            answer_button(
                "answer-button".into(),
                b,
                crate::keymaps::label(PRESS_ANSWER),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.press_answer(window, cx)))
        });
        div()
            .flex()
            .flex_shrink_1()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(div().flex_none().child(icon(match answer.kind {
                Kind::Error => "status/error",
                Kind::Info => "status/info",
            })))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink_1()
                    .text_color(c(p.ui_text))
                    .line_height(px(LINE))
                    .whitespace_normal()
                    .text_ellipsis()
                    .line_clamp(lines)
                    .child(crate::crate_words::said(&answer.text))
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(crate::crate_words::said(&answer.text))
                            .test_id("answer"),
                    ),
            )
            .children(button)
            .child(
                crate::metrics::header_button("answer-dismiss")
                    .map(crate::welcome_view::stop)
                    .size(px(22.))
                    .tip_text("answer-dismiss", Tip::plain(dismiss.clone()))
                    .child(icon("general/closeSmall"))
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(dismiss)
                            .test_id("answer-dismiss")
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.dismiss_answer(window, cx);
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0070 AK-15 (behaviour 4d): what only shows or moves leaves the answer.
    #[test]
    fn the_next_action_is_one_that_does_something() {
        for id in [
            "Run",
            "Debug",
            "SaveAll",
            "CheckinProject",
            "Vcs.Push",
            "ReformatCode",
        ] {
            assert!(is_next(id), "{id}");
        }
        for id in [
            "ActivateTerminalToolWindow",
            "ActivateRunToolWindow",
            "FerrisIDEA.AiChat",
            "FerrisIDEA.NextArea",
            PRESS_ANSWER,
            "GotoFile",
            "FocusEditor",
            "Find",
            "NextTab",
            "CodeCompletion",
        ] {
            assert!(!is_next(id), "{id}");
        }
    }

    /// SPEC-0061 AK-47: no program presses "Trust Project…" or a button of unknown effect.
    #[test]
    fn a_button_is_as_reserved_as_its_action() {
        let said = |action: &str| {
            let button = AnswerButton {
                label: "x".into(),
                action: action.into(),
            };
            let said = does(Semantics::new(Role::Button), &button.action);
            (said.effects.unwrap(), said.reserved)
        };
        assert_eq!(
            said("TrustProject"),
            (vec![Effect::Trust], Some(Reserved::Trust))
        );
        assert_eq!(said("No.Such"), (vec![], Some(Reserved::Decision)));
        assert_eq!(said("Run"), (vec![Effect::Run], None));
    }
}
