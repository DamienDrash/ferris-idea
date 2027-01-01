//! The fixed shortcut that leads back from a language of the person's own (`SPEC-0369` behaviour
//! 37): Ctrl+Alt+Shift+0, on macOS ⌃⌥⇧0, in every window, dialogs and the terminal included,
//! because it is taken before any view sees the key. No keymap can give it to an action
//! (`ferris_idea_ui::keymap`), so a person who can read nothing any more finds it where the help says.

use ferris_idea_ui::keymap::EventStrokes;
use gpui::{App, KeystrokeEvent, Window};

/// Takes the shortcut in every window, and the menu entry of the same meaning. Called before anything else that looks at keys, so an open
/// menu does not swallow it.
pub fn install(cx: &mut App) {
    cx.intercept_keystrokes(|event, window, cx| {
        // The page that records a shortcut still gets the key, and refuses it.
        if ferris_idea_i18n::own_in_use().is_some() && is_it(event, window, cx) {
            cx.stop_propagation();
            super::leave(cx);
        }
    })
    .detach();
    // The last entry of the View menu, in the system's menu bar and in the window's.
    cx.on_action(|_: &crate::menu_bar::BundledLanguage, cx| cx.defer(super::leave));
}

/// Whether the key is the digit 0 with the three modifiers, whatever the layout types there.
fn is_it(event: &KeystrokeEvent, window: &Window, cx: &App) -> bool {
    let (key, m) = (&event.keystroke.key, &event.keystroke.modifiers);
    if !m.control || !m.alt || m.platform || m.function {
        return false;
    }
    // Toolkits name the character Shift types and leave Shift out of the key; the window still
    // knows that it is held.
    let shift = m.shift || window.modifiers().shift;
    let equivalents = cx.keyboard_mapper().get_key_equivalents();
    let strokes = EventStrokes::of(key, true, true, m.shift, false, equivalents);
    strokes.is_way_back() || (shift && shift_zero_types(key, equivalents.is_some()))
}

/// Whether `key` is what Shift and the digit 0 type on a layout the toolkit does not describe:
/// `0` on French, Belgian and Czech ones, `=` on German, Nordic, Spanish, Italian and Turkish
/// ones. A US keyboard types `+` with Shift on its `=` key, so this takes nothing else.
fn shift_zero_types(key: &str, described: bool) -> bool {
    key == "0" || key == "equal" || (key == "=" && !described)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digit_is_found_on_layouts_the_toolkit_does_not_describe() {
        for key in ["0", "=", "equal"] {
            assert!(shift_zero_types(key, false), "{key}");
        }
        for key in ["9", ")", "+", "ß", "-"] {
            assert!(!shift_zero_types(key, false), "{key}");
        }
        assert!(
            !shift_zero_types("=", true),
            "the layout says what = stands for"
        );
    }
}
