//! Whose key moved the focus (`SPEC-0363` v1.17 behaviour 29): a program could move it to a button that
//! only the person presses and wait for the person's next Return or Space, which was meant for
//! something else. Such a key does nothing until the person moves the focus themselves.

use ferris_idea_core::KeyboardApproval;
use ferris_idea_i18n::protected;
use gpui::{AnyElement, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*};

use super::AiChatView;
use super::sessions::CLAUDE_START;
use crate::palette::Palette;
use crate::semantics::{self, Annotated, Role, Semantics};
use crate::workbench_view::c;

#[derive(Default)]
pub(super) struct Led {
    /// A program's key moved the focus to where it is.
    on: bool,
    /// A key of the person was refused for it: the window says so.
    said: bool,
}

fn presses(event: &KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
}

impl AiChatView {
    /// Whether the person's key is refused, because a program moved the focus to the button it is on.
    pub(super) fn led_refuses(
        &mut self,
        event: &KeyDownEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A program's own key is refused where it is read.
        if !self.led.on || !presses(event) || semantics::key_of_a_program() {
            return false;
        }
        let card = self.shown == CLAUDE_START;
        let agents = self.agents.as_ref();
        // Under Pointer only no key allows, and the dock says so.
        let refused = self.menu.on_person(window)
            || agents.is_some_and(|a| a.read(cx).on_person(card, window))
            || self.dock.on_trust(window) && self.keyboard_setting(cx) != KeyboardApproval::Pointer;
        if refused {
            self.led.said = true;
            cx.notify();
        }
        refused
    }

    /// After a key: whose it was, if it moved the focus from `before` or opened a list that takes it.
    pub(super) fn follow_focus(
        &mut self,
        before: Option<FocusHandle>,
        event: &KeyDownEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if window.focused(cx) == before && !self.menu.first {
            return;
        }
        // What the person's Return opened on a button a program chose is not the person's choice.
        self.led.on = semantics::key_of_a_program() || self.led.on && presses(event);
        if std::mem::take(&mut self.led.said) {
            cx.notify();
        }
    }

    /// Why the person's key did nothing, in the open list or dialog (`popup`) or in the window.
    pub(super) fn led_line(&self, popup: bool) -> Option<AnyElement> {
        if !self.led.said || self.popup.is_some() != popup {
            return None;
        }
        let said = String::from(protected!("person-keys-led-tab"));
        let line = crate::agents_view::text_block(said.clone())
            .relative()
            .semantics(Semantics::new(Role::Status).name(said).test_id("ai-led"))
            .text_xs()
            .text_color(c(Palette::current().ui_text));
        Some(
            div()
                .flex_none()
                .px_3()
                .py_1()
                .child(line)
                .into_any_element(),
        )
    }
}
