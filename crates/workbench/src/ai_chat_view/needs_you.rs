//! What tells the person that a session needs them (`SPEC-0363` behaviours 16–21, 66): the count
//! (header and stripe badge), the banner naming the oldest other session with Go to, F2 / ⇧F2,
//! the system notifications through `ferris_idea_core::ai_notify`, and the number of open inbox
//! items for "Open inbox (N)". Only sessions that need the person count; inbox items that block no
//! session raise nothing here. No agent event moves the focus: only F2, Go to or a click do.

use ferris_idea_i18n::t;
use std::sync::Arc;

use ferris_idea_core::ai_inbox;
use ferris_idea_core::ai_notify::{self, Availability, Notifier};
use ferris_idea_core::ai_sessions::{self as sessions, Say};
use gpui::{AnyElement, Context, Window, div, prelude::*, px};

use super::{AiChatEvent, AiChatView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The next session that needs the person (behaviour 18); F2 with the focus in the window.
pub const AI_NEXT_NEEDS_YOU: &str = "FerrisIDEA.AiNextNeedsYou";
/// The previous one; ⇧F2 with the focus in the window.
pub const AI_PREVIOUS_NEEDS_YOU: &str = "FerrisIDEA.AiPreviousNeedsYou";

/// "1 session needs you", "2 sessions need you".
pub fn needs_you_words(n: usize) -> String {
    t!("ai-sessions-need-you", n = n)
}

/// What the window tells the person outside its own frame (behaviours 16, 19, 20, 59).
pub(super) struct Telling {
    notifier: Arc<dyn Notifier>,
    notify: ai_notify::Notify,
    settings: ai_notify::Settings,
    /// The project window has the focus (set by the workbench on activation).
    focused: bool,
    /// The count when last told to the workbench.
    counted: usize,
    /// Open inbox items when last read, `None` before the first read.
    inbox_open: Option<usize>,
    inbox_reading: bool,
}

impl Default for Telling {
    fn default() -> Self {
        Telling {
            notifier: ai_notify::system(),
            notify: ai_notify::Notify::default(),
            // On by default (owner decision Q2); the settings section changes them.
            settings: ai_notify::Settings::default(),
            focused: true,
            counted: 0,
            inbox_open: None,
            inbox_reading: false,
        }
    }
}

impl AiChatView {
    /// The number the header and the stripe show (behaviour 16): 0 with one session only
    /// (behaviour 5).
    pub fn needs_you_count(&self) -> usize {
        if self.several() { self.needs_you() } else { 0 }
    }

    /// Posts through `notifier` instead of the system's (tests: a recording notifier).
    pub fn set_notifier(&mut self, notifier: Arc<dyn Notifier>) {
        self.telling.notifier = notifier;
    }

    /// Whether the project window has the focus; notifications are posted only without it.
    pub fn set_ide_focused(&mut self, focused: bool) {
        self.telling.focused = focused;
    }

    /// Whether the project window has the focus, so that the person sees the session shown.
    pub(super) fn ide_focused(&self) -> bool {
        self.telling.focused
    }

    /// Whether notifications reach the person here, with the reason when not.
    pub fn notify_availability(&self) -> Availability {
        self.telling.notifier.availability()
    }

    /// The open inbox items as last read, for "Open inbox (N)".
    pub fn inbox_open(&self) -> Option<usize> {
        self.telling.inbox_open
    }

    /// The number of open items the inbox counted when it read its sources.
    pub fn set_inbox_open(&mut self, n: usize, cx: &mut Context<Self>) {
        if self.telling.inbox_open != Some(n) {
            self.telling.inbox_open = Some(n);
            cx.notify();
        }
    }

    /// Reads the inbox off the UI thread for the switcher's "Open inbox (N)".
    pub(super) fn read_inbox_count(&mut self, cx: &mut Context<Self>) {
        if self.telling.inbox_reading {
            return;
        }
        self.telling.inbox_reading = true;
        let root = self.root.clone();
        let grant = crate::inbox_view::grant_file(cx);
        let task = cx
            .background_executor()
            .spawn(async move { crate::inbox_view::read(&root, grant.as_deref()).open_count() });
        cx.spawn(async move |this, cx| {
            let n = task.await;
            let _ = this.update(cx, |v, cx| {
                v.telling.inbox_reading = false;
                v.set_inbox_open(n, cx);
            });
        })
        .detach();
    }

    /// After each look: notifications for needs that began while the project window is not
    /// focused (one per session, replaced and withdrawn), the workbench told when the count
    /// changed, and the inbox's open requests handed on.
    pub(super) fn tell(&mut self, say: &Say, cx: &mut Context<Self>) {
        let t = &mut self.telling;
        // Settings › AI Sessions, read at each look, so a change holds at once (behaviour 72).
        if let Some(set) = cx.try_global::<crate::appearance::CurrentIdeSettings>() {
            let set = &set.0.ai.sessions;
            t.settings = ai_notify::Settings {
                needs_me: set.notify_needs_me,
                turn_end: set.notify_turn_end,
            };
        }
        t.notify.update(
            &self.latest,
            t.focused,
            &t.settings,
            say,
            t.notifier.as_ref(),
        );
        let n = self.needs_you();
        if n != self.telling.counted {
            self.telling.counted = n;
            cx.emit(AiChatEvent::NeedsYou);
        }
        for target in ai_inbox::take_opens(&self.root) {
            cx.emit(AiChatEvent::OpenTarget(target));
        }
    }

    /// F2 / ⇧F2, Go to, the status bar entry (behaviours 18, 19): shows the next (previous)
    /// session that needs the person, oldest wait first and wrapping, with the focus on its dock.
    /// `false` when none needs the person.
    pub fn go_to_needs_you(
        &mut self,
        forward: bool,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) -> bool {
        match sessions::next_needs_you(&self.latest, Some(&self.shown), forward) {
            Some(id) => {
                self.show_session(&id, window, cx);
                true
            }
            None => false,
        }
    }

    /// The banner under the header while a session other than the shown one needs the person
    /// (behaviour 17): the oldest of them by its sentence, the number of others, Go to.
    pub(super) fn needs_you_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.several() {
            return None;
        }
        let mut others: Vec<_> = self
            .latest
            .iter()
            .filter(|s| s.needs_you && s.id != self.shown)
            .collect();
        others.sort_by_key(|s| s.since);
        let oldest = others.first()?;
        let say = self.say();
        let text = match others.len() - 1 {
            0 => crate::ai_words::sentence(oldest, &say),
            more => t!(
                "ai-sessions-and-more",
                sentence = crate::ai_words::sentence(oldest, &say),
                n = more
            ),
        };
        let p = Palette::current();
        let key = crate::keymaps::label(AI_NEXT_NEEDS_YOU);
        let go = if key.is_empty() {
            t!("ai-sessions-go")
        } else {
            t!("ai-sessions-go-key", key = key.as_str())
        };
        Some(
            div()
                .flex_none()
                .w_full()
                .min_w_0()
                .px_3()
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .border_b_1()
                .border_color(c(p.separator))
                .relative()
                .semantics(
                    Semantics::new(Role::Status)
                        .name(text.clone())
                        .test_id("ai-needs-you-banner"),
                )
                .child(crate::icon_images::icon(oldest.status.icon()))
                .child(div().flex_1().min_w_0().truncate().child(text))
                .child(
                    crate::metrics::button("ai-needs-you-go", go, false)
                        .flex_none()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(t!("ai-sessions-go"))
                                .test_id("ai-needs-you-go")
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                            this.go_to_needs_you(true, Some(window), cx);
                        })),
                )
                .into_any_element(),
        )
    }

    /// The note in ⋯ when system notifications do not reach the person (behaviour 20), until the
    /// settings section shows it beside "Notify when a session needs me".
    pub(super) fn notify_note(&self) -> Option<AnyElement> {
        let reason = crate::crate_words::said(self.notify_availability().reason()?);
        let p = Palette::current();
        let text = t!("ai-sessions-notifications", reason = reason);
        Some(
            div()
                .px_3()
                .py_1()
                .max_w(px(360.))
                .text_xs()
                .text_color(c(p.ui_dim))
                .relative()
                .semantics(
                    Semantics::new(Role::Status)
                        .name(text.clone())
                        .test_id("ai-more-notify-note"),
                )
                .child(text)
                .into_any_element(),
        )
    }
}
