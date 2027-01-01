//! The Notifications tool window in the workbench (`SPEC-0061` v17 behaviour 64): the notes the
//! status bar showed in this project window, newest first, with their repeats, and Clear All.
//!
//! The log itself is [`ferris_idea_core::notifications`]; the window records a note there when it
//! first shows it, the MCP tool `notifications` reads it.

use ferris_idea_core::notifications::{Kind, Notification, NotificationRegistry};
use ferris_idea_i18n::t;
use gpui::{Context, KeyDownEvent, ScrollHandle, Window, div, prelude::*, px};

use super::spoken::Urgency;
use super::{WorkbenchView, answer, c};
use crate::icon_images::icon;
use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::status_note_model::StatusAnswer;
use crate::tips::{Tipped, declared};

/// Whether informational notes are kept (`SPEC-0337` behaviour 3); failures always are.
fn keeps_info(cx: &gpui::App) -> bool {
    crate::appearance::ide_settings(cx).notifications.log_info
}

/// What the window says without notifications.
pub fn empty() -> String {
    t!("e4-no-notifications")
}

/// The state of the Notifications tool window in the workbench.
#[derive(Default)]
pub(super) struct NotificationsState {
    /// Whether the window is shown.
    pub(super) shown: bool,
    /// The status note last recorded, so a note is recorded once per showing.
    logged: Option<StatusAnswer>,
    /// The answer last given as data (SPEC-0070 v15 behaviour 4e). It describes the status note as
    /// long as that note is its sentence; any other note is a plain one.
    given: Option<StatusAnswer>,
    /// An answer was given since the last frame, perhaps with the words of the one before.
    anew: bool,
    /// The log of an earlier window of the same project was dropped (a new window starts empty).
    started: bool,
    /// The highlighted row by its text and time; the newest one while it is not in the list.
    selected: Option<(String, std::time::SystemTime)>,
    /// Where the list is scrolled to.
    scroll: ScrollHandle,
}

impl NotificationsState {
    /// The place of the highlighted row in `list`.
    fn row(&self, list: &[Notification]) -> usize {
        list.iter()
            .position(|n| {
                self.selected
                    .as_ref()
                    .is_some_and(|(text, time)| n.text == *text && n.time == *time)
            })
            .unwrap_or(0)
    }

    /// Whether the kind of `answer` was given as data, not guessed.
    pub(super) fn was_given(&self, answer: &StatusAnswer) -> bool {
        self.given.as_ref() == Some(answer)
    }

    /// Whether `answer` was on the screen already.
    pub(super) fn is_drawn(&self, answer: Option<&StatusAnswer>) -> bool {
        self.logged.as_ref() == answer
    }

    /// No answer stands any more.
    pub(super) fn over(&mut self) {
        self.given = None;
        self.shown_again();
    }

    /// The next answer counts as shown anew, also with the words of the last one.
    pub(super) fn shown_again(&mut self) {
        self.logged = None;
    }
}

impl WorkbenchView {
    /// Shows `answer` as the status note; its kind is what the caller says, not what the words of
    /// the sentence look like (SPEC-0070 v15 behaviour 4e).
    pub fn set_answer(&mut self, answer: impl Into<StatusAnswer>, cx: &mut Context<Self>) {
        let answer = answer.into();
        self.status = Some(answer.text.clone());
        self.notifications.given = Some(answer);
        self.notifications.anew = true;
        cx.notify();
    }

    /// Shows `answer` as the status note. A failure keeps its kind in every language; an outcome is a
    /// plain sentence, which the switch Success Notes never hides.
    pub(super) fn say_answer(&mut self, answer: StatusAnswer) {
        self.status = Some(answer.text.clone());
        if answer.kind == Kind::Error {
            self.notifications.given = Some(answer);
            self.notifications.anew = true;
        }
    }

    /// Shows `text` as the status note: something did not happen, and why.
    pub(super) fn say_failure(&mut self, text: String) {
        self.say_answer(StatusAnswer::failure(text));
    }

    /// As [`Self::say_failure`], held in front of the problem at the caret until the user moves on.
    pub(super) fn hold_failure(&mut self, text: String, cx: &mut Context<Self>) {
        self.hold_status(text.clone(), cx);
        self.say_failure(text);
    }

    /// The status note with its kind and button (SPEC-0070 v15 behaviour 4e).
    pub fn status_answer(&self) -> Option<StatusAnswer> {
        self.status_note().map(|note| self.answer_of(note))
    }

    /// The answer behind the status note `note`: as given, else judged by its words. A refusal in safe
    /// mode gets the window's words and "Trust Project…", which only asks (`SPEC-0278` v10 behaviour 5).
    pub(super) fn answer_of(&self, note: &str) -> StatusAnswer {
        let mut answer = match &self.notifications.given {
            Some(given) if given.text == note => given.clone(),
            _ => note.into(),
        };
        if let Some(words) = crate::trust_model::window_words(note) {
            answer.kind = Kind::Error;
            answer.text = words;
            if answer.button.is_none() {
                answer = answer.with_button(
                    ferris_idea_i18n::protected!("answer-trust").to_string(),
                    "TrustProject",
                );
            }
        }
        answer
    }

    /// Records the status note when it is new (SPEC-0061 v17 behaviour 64): once per showing, a
    /// passing hint not at all. Called on every frame; notes are set in many places and each is
    /// drawn before it can be seen.
    pub(super) fn log_status_note(&mut self, cx: &gpui::App) {
        if !self.notifications.started {
            self.notifications.started = true;
            NotificationRegistry::global().clear(&self.root);
        }
        // What was given for an earlier note says nothing about a later one with the same words.
        let given = &mut self.notifications.given;
        if given.as_ref().map(|a| &a.text) != self.status.as_ref() {
            *given = None;
        }
        let note = self.status_answer();
        let anew = std::mem::take(&mut self.notifications.anew);
        if anew || note != self.notifications.logged {
            self.speak_answer(cx);
        }
        if note == self.notifications.logged {
            return;
        }
        if let Some(StatusAnswer { kind, text, button }) = &note
            && !self.status_is_passing_hint()
        {
            let kind = *kind;
            // Settings › Notifications (SPEC-0337 behaviour 3): informational notes may be left
            // out; a failure is always kept.
            if kind == Kind::Error || keeps_info(cx) {
                let log = NotificationRegistry::global();
                log.record_with(&self.root, text, kind, button.clone());
            }
        }
        self.notifications.logged = note;
    }

    /// A screen reader speaks the answer that is shown now, once and whole, however much of it the
    /// status bar holds (`SPEC-0319` v20 behaviour 45e): a refusal at once, an outcome after what
    /// is being read.
    fn speak_answer(&mut self, cx: &gpui::App) {
        if let Some(answer) = self.shown_answer(cx) {
            let urgency = match answer.kind {
                Kind::Error => Urgency::Assertive,
                Kind::Info => Urgency::Polite,
            };
            self.announcer.say(answer.text, urgency);
        }
    }

    /// The notifications of this window, newest first (MCP, tests).
    pub fn notifications(&self) -> Vec<Notification> {
        NotificationRegistry::global().list(&self.root)
    }

    /// Clear All (behaviour 64): empties the list.
    pub fn clear_notifications(&mut self, cx: &mut Context<Self>) {
        NotificationRegistry::global().clear(&self.root);
        cx.notify();
    }

    /// Shows the Notifications window with the keyboard focus on it as a whole, or hides it and
    /// focuses the editor (SPEC-0061 v25 behaviour 64).
    pub(super) fn toggle_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notifications.shown = !self.notifications.shown;
        if self.notifications.shown {
            window.focus(&self.notifications_focus, cx);
        } else {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Clear All in the row below the header.
    pub(super) fn notifications_clear_button(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        crate::metrics::header_button("notifications-clear-all")
            .tip(declared!(OTHER_TOOL_WINDOWS, "notifications-clear-all"))
            .child(icon("general/delete"))
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                this.clear_notifications(cx);
            }))
            .into_any_element()
    }

    /// The keys of the list (SPEC-0061 v27 behaviour 64): Up, Down, Home and End move the highlighted
    /// row, Return presses its button.
    pub(super) fn notifications_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let list = self.notifications();
        if event.keystroke.modifiers.modified() || list.is_empty() {
            return;
        }
        let at = self.notifications.row(&list);
        let to = match event.keystroke.key.as_str() {
            "up" => at.saturating_sub(1),
            "down" => (at + 1).min(list.len() - 1),
            "home" => 0,
            "end" => list.len() - 1,
            "enter" => {
                cx.stop_propagation();
                if let Some(button) = &list[at].button {
                    self.menu_action(&button.action, window, cx);
                }
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        self.notifications.selected = Some((list[to].text.clone(), list[to].time));
        self.notifications.scroll.scroll_to_item(to);
        cx.notify();
    }

    /// What the content of the window is: Return does what the button of the highlighted row does.
    pub(super) fn notifications_semantics(&self) -> Semantics {
        let said = Semantics::new(Role::Group)
            .name(t!("e4-notifications"))
            .test_id("notifications-content")
            .handles_keys(&["enter"]);
        let list = self.notifications();
        match list.get(self.notifications.row(&list)) {
            Some(Notification {
                button: Some(b), ..
            }) => answer::does(said, &b.action),
            _ => said.effects(&[crate::semantics::Effect::None]),
        }
    }

    /// The list: per notification its icon, its text, the time and the repeats.
    pub(super) fn notifications_body(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let list = self.notifications();
        if list.is_empty() {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(c(p.ui_muted))
                .child(empty())
                .into_any_element();
        }
        let zone = crate::git_log_model::LocalZone::system();
        let selected = self.notifications.row(&list);
        let focused = self.notifications_focus.is_focused(window);
        let rows = list.into_iter().enumerate().map(|(i, n)| {
            let meta = row_meta(&n, &zone);
            let this = (n.text.clone(), n.time);
            let button = n.button.as_ref().map(|b| {
                let action = b.action.clone();
                answer::answer_button(format!("notification-button-{i}"), b, String::new())
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.menu_action(&action, window, cx);
                    }))
            });
            div()
                .id(("notification", i))
                .flex()
                .gap_2()
                .px(px(12.))
                .py(px(6.))
                .border_b_1()
                .border_color(c(p.separator))
                .when(focused && i == selected, |d| d.bg(c(p.tree_selection)))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |view, _, _, cx| {
                        view.notifications.selected = Some(this.clone());
                        cx.notify();
                    }),
                )
                .semantics(
                    Semantics::new(Role::ListItem)
                        .name(crate::crate_words::said(&n.text))
                        .test_id(format!("notification-{i}"))
                        .selected(i == selected)
                        .announced(focused && i == selected),
                )
                .child(div().flex_none().pt(px(2.)).child(icon(match n.kind {
                    Kind::Error => "status/error",
                    Kind::Info => "status/info",
                })))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_color(c(p.ui_text))
                                .child(crate::crate_words::said(&n.text)),
                        )
                        .child(div().text_xs().text_color(c(p.ui_muted)).child(meta)),
                )
                .children(button)
        });
        div()
            .id("notifications-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.notifications.scroll)
            .flex()
            .flex_col()
            .children(rows)
            .into_any_element()
    }
}

/// The line below a notification's text: the local time of its last showing and its repeats.
pub fn row_meta(n: &Notification, zone: &crate::git_log_model::LocalZone) -> String {
    let time = n.unix_time() as i64;
    let local = (time + zone.offset_at(time)).rem_euclid(86_400);
    let clock = format!("{:02}:{:02}", local / 3600, local % 3600 / 60);
    if n.count > 1 {
        format!("{clock} · ×{}", n.count)
    } else {
        clock
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    /// SPEC-0061 AK-v17b: the time in the zone and the repeats.
    #[test]
    fn a_row_shows_its_time_and_repeats() {
        let n = Notification {
            text: "Saved".into(),
            kind: Kind::Info,
            button: None,
            count: 1,
            time: SystemTime::UNIX_EPOCH + Duration::from_secs(13 * 3600 + 5 * 60 + 9),
        };
        let utc = crate::git_log_model::LocalZone::Fixed(0);
        assert_eq!(row_meta(&n, &utc), "13:05");
        let plus_one = crate::git_log_model::LocalZone::Fixed(3600);
        assert_eq!(
            row_meta(&Notification { count: 3, ..n }, &plus_one),
            "14:05 · ×3"
        );
    }
}
