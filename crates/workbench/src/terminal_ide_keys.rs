//! Which keys the terminal leaves to the IDE on Linux and Windows (`SPEC-0062` v6 behaviour 8). On
//! macOS the ⌘ shortcuts are the IDE's and every other key is the shell's.

use ferris_idea_ui::keymap::{EventStrokes, Keymap};
use ferris_idea_ui::tool_windows::ToolWindow;

/// The searches and the ways out of a tool window, beside the action of every tool window.
const LEAVE: &[&str] = &[
    "SearchEverywhere",
    "GotoAction",
    "GotoClass",
    "GotoFile",
    "GotoSymbol",
    "TextSearchAction",
    "FindInPath",
    "ReplaceInPath",
    "RecentFiles",
    "RecentLocations",
    "Switcher", // not-shown: action id
    "JumpToLastWindow",
    "HideActiveWindow",
    "HideAllWindows",
    "FerrisIDEA.NextArea",
    "FerrisIDEA.PreviousArea",
    "FerrisIDEA.Overview",
];

/// Whether a shell or a program in it needs the key, whatever the keymap binds to it: typed
/// characters, Ctrl or Alt with a character (Alt with a digit is the tool windows'), Ctrl+Alt with
/// one (AltGr), the function keys, Escape and Tab alone, and the keys that move and edit.
fn shells(k: &gpui::Keystroke) -> bool {
    let m = &k.modifiers;
    let mut chars = k.key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match (m.control, m.alt, m.shift) {
            (true, false, true) | (true, true, true) => false,
            (false, true, _) => !c.is_ascii_digit(),
            _ => true,
        };
    }
    match k.key.as_str() {
        "escape" => !m.shift || m.control || m.alt,
        "tab" => !m.control,
        "pagedown" | "pageup" => !(m.control && m.alt),
        key if key.starts_with('f') => !(m.control || m.alt),
        _ => true,
    }
}

/// Whether the IDE takes the key from the terminal: `keymap` binds it to an action that opens or
/// leaves a tool window or a search, and no shell needs it.
pub(crate) fn takes<S: std::hash::BuildHasher>(
    k: &gpui::Keystroke,
    equivalents: Option<&std::collections::HashMap<char, char, S>>,
    keymap: &Keymap,
) -> bool {
    let m = &k.modifiers;
    let Some(stroke) = EventStrokes::of(&k.key, m.control, m.alt, m.shift, m.platform, equivalents)
        .resolve(keymap)
    else {
        return false;
    };
    // Alt+Shift with a digit arrives as the character the layout types there (v5).
    let digit = m.alt && !m.control && stroke.key.chars().all(|c| c.is_ascii_digit());
    (digit || !shells(k))
        && keymap
            .actions_for(&stroke, None)
            .iter()
            .any(|a| LEAVE.contains(a) || ToolWindow::ALL.into_iter().any(|w| w.action() == *a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_ui::keymap::KeymapFile;

    fn takes(key: &str, keymap: &Keymap) -> bool {
        let none = None::<&std::collections::HashMap<char, char>>;
        super::takes(
            &gpui::Keystroke::parse(key.to_owned().leak()).unwrap(),
            none,
            keymap,
        )
    }

    /// SPEC-0062 AK-10: the keys of tool windows and searches are the IDE's.
    #[test]
    fn the_ide_takes_what_opens_or_leaves_a_window() {
        let keymap = Keymap::bundled_default();
        for digit in 0..=9 {
            assert!(takes(&format!("alt-{digit}"), &keymap), "Alt+{digit}");
        }
        for key in [
            "alt-f12",
            "ctrl-shift-a",
            "ctrl-shift-n",
            "ctrl-shift-f",
            "ctrl-shift-r",
            "ctrl-shift-e",
            "ctrl-alt-shift-n",
            "ctrl-tab",
            "ctrl-shift-tab",
            "ctrl-shift-f12",
            "ctrl-shift-y",
            "shift-escape",
        ] {
            assert!(takes(key, &keymap), "{key}");
        }
    }

    /// SPEC-0062 v5 AK-12: Notifications, AI Chat and Database, whatever character Shift gives.
    #[test]
    fn the_ide_takes_shift_and_the_digits_of_three_windows() {
        let keymap = Keymap::bundled_default();
        for key in ["alt-shift-1", "alt-!", "alt-@", "alt-#", "alt-\"", "alt-§"] {
            assert!(takes(key, &keymap), "{key}");
        }
        // Other characters with Alt stay the shell's, also zoom's Alt+Shift+0.
        for key in ["alt-$", "alt-)", "alt-.", "alt-<", "alt-shift-f"] {
            assert!(!takes(key, &keymap), "{key}");
        }
    }

    /// SPEC-0062 v6 AK-13: the keys of the next and previous area leave, Page Down alone does not.
    #[test]
    fn the_ide_takes_the_keys_of_the_areas() {
        let keymap = Keymap::bundled_default();
        for key in ["pagedown", "pageup"] {
            assert!(takes(&format!("ctrl-alt-{key}"), &keymap), "{key}");
            for other in ["", "shift-", "ctrl-", "alt-", "ctrl-shift-"] {
                assert!(!takes(&format!("{other}{key}"), &keymap), "{other}{key}");
            }
        }
    }

    /// AK-10: what a shell needs stays its own, also where the keymap binds it (Ctrl+N is Go to
    /// Class, Ctrl+E Recent Files, F12 Jump to Last Tool Window).
    #[test]
    fn a_shell_keeps_its_keys() {
        let keymap = Keymap::bundled_default();
        for c in 'a'..='z' {
            for key in [format!("ctrl-{c}"), format!("alt-{c}"), c.to_string()] {
                assert!(!takes(&key, &keymap), "{key}");
            }
        }
        for n in 1..=12 {
            assert!(!takes(&format!("f{n}"), &keymap), "F{n}");
            assert!(!takes(&format!("shift-f{n}"), &keymap), "Shift+F{n}");
        }
        for key in [
            "escape",
            "tab",
            "shift-tab",
            "enter",
            "alt-enter",
            "backspace",
            "up",
            "alt-right",
            "ctrl-left",
            "alt-home",
            "ctrl-alt-q",
            "1",
            "ctrl-2",
        ] {
            assert!(!takes(key, &keymap), "{key}");
        }
        // An action that neither opens nor leaves a window does not take a key from the shell.
        assert!(!takes("ctrl-shift-u", &keymap));
    }

    /// AK-10: the keymap in use decides, not the bundled key.
    #[test]
    fn a_changed_shortcut_is_followed() {
        let mut user = KeymapFile::read_user(None);
        let a = Keymap::bundled_default().shortcuts("GotoFile").to_vec();
        user.set_action("GotoFile", Some(Vec::new()));
        user.set_action("GotoAction", Some(a));
        let keymap = Keymap::bundled_default().with_overrides(&user);
        assert!(takes("ctrl-shift-n", &keymap));
        assert!(!takes("ctrl-shift-a", &keymap));
    }
}
