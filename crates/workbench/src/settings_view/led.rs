//! The person's own keys (`SPEC-0388` v1.7 behaviour 48a): what only the person presses takes no key of a
//! program, and none of the person's where a program's key or click came last: it may have chosen the
//! control and wait for a Return meant for something else.

use ferris_idea_i18n::{Protected, protected};
use gpui::{Context, KeyDownEvent, MouseDownEvent, Window};

use super::SettingsView;
use crate::semantics;

/// Whose key or click came last.
#[derive(Default)]
pub(super) struct Led {
    /// A program's; only the person's own Tab, arrow, Escape or click ends it.
    on: bool,
    /// Why the last key was refused.
    refused: Option<Protected>,
}

impl Led {
    /// What the status line says until the next key or click.
    pub(super) fn refused(&self) -> Option<String> {
        self.refused.as_ref().map(ToString::to_string)
    }
}

impl SettingsView {
    /// Before any part of the dialog reads the key.
    pub(super) fn follow_keys(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.led.refused.take().is_some() {
            cx.notify();
        }
        if semantics::key_of_a_program() {
            self.led.on = true;
        } else if matches!(
            event.keystroke.key.as_str(),
            "tab" | "left" | "right" | "up" | "down" | "escape"
        ) {
            self.led.on = false;
        }
    }

    /// Before any part of the dialog gets the click.
    pub(super) fn follow_mouse(
        &mut self,
        _: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.led.on = semantics::is_made_here();
        if self.led.refused.take().is_some() {
            cx.notify();
        }
    }

    /// Asked where a key would press what only the person may: whether it is refused.
    pub(super) fn not_the_persons_key(&mut self) -> bool {
        self.led.refused = if semantics::key_of_a_program() {
            Some(protected!("rights-ai-person-only"))
        } else if self.led.on {
            Some(protected!("person-keys-led-tab"))
        } else {
            None
        };
        self.led.refused.is_some()
    }
}
