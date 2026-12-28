//! The permission the person's press gives the keyring service to run its own prompt (`SPEC-0008` v11
//! behaviour 21). It is made here and nowhere else, from the input being handled; the press of an
//! agent (the UI driver, `SPEC-0319`) or a key another program sent gives none.

use ferris_idea_database::KeyringPrompt;
use gpui::{ClickEvent, KeyDownEvent};

use crate::semantics;

fn unless(program: bool) -> KeyringPrompt {
    if program {
        KeyringPrompt::default()
    } else {
        KeyringPrompt::after_press()
    }
}

/// The permission of the click being handled, also one made with the keyboard.
pub(crate) fn of_click(event: &ClickEvent) -> KeyringPrompt {
    unless(if event.is_keyboard() {
        semantics::key_of_a_program()
    } else {
        semantics::is_synthesized()
    })
}

/// The permission of the key being handled; the repeats of a held key give none.
pub(crate) fn of_key(event: &KeyDownEvent) -> KeyringPrompt {
    unless(event.is_held || semantics::key_of_a_program())
}
