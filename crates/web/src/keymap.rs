//! The web client's shortcut table (`SPEC-0383` behaviours 20–24): one row per action with its
//! chord on macOS and elsewhere, each chord classified by whether a page may take it from the
//! browser. The page gets the table as a JSON data block at start.

use serde_json::{Value, json};

/// Whether a page can take a chord (behaviour 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// The browser lets the page take it.
    Caught,
    /// The browser keeps it outside fullscreen; Keyboard Lock in fullscreen catches it.
    Browser,
    /// The operating system keeps it.
    System,
}

impl Class {
    /// The name in the JSON block.
    pub fn name(self) -> &'static str {
        match self {
            Self::Caught => "caught",
            Self::Browser => "browser",
            Self::System => "system",
        }
    }
}

/// The platforms a chord differs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS: `Cmd` is the main modifier.
    Mac,
    /// Windows and Linux: `Ctrl` is the main modifier.
    Other,
}

/// Chords the browser keeps outside fullscreen (behaviour 20).
const BROWSER_MAC: &[&str] = &[
    "Cmd+W",
    "Cmd+T",
    "Cmd+N",
    "Cmd+Shift+N",
    "Cmd+Shift+T",
    "Cmd+Shift+W",
    "Ctrl+Tab",
    "Ctrl+Shift+Tab",
    "Cmd+Shift+[",
    "Cmd+Shift+]",
    "Cmd+Alt+Left",
    "Cmd+Alt+Right",
];
const BROWSER_OTHER: &[&str] = &[
    "Ctrl+W",
    "Ctrl+T",
    "Ctrl+N",
    "Ctrl+Shift+N",
    "Ctrl+Shift+T",
    "Ctrl+Shift+W",
    "Ctrl+Tab",
    "Ctrl+Shift+Tab",
    "Ctrl+PageUp",
    "Ctrl+PageDown",
    "Ctrl+F4",
];
/// Chords the operating system keeps.
const SYSTEM_MAC: &[&str] = &["Cmd+Q", "Cmd+Tab", "Cmd+H", "Cmd+M", "Cmd+Space"];
const SYSTEM_OTHER: &[&str] = &["Alt+Tab", "Alt+F4", "Ctrl+Alt+Delete"];

/// One action of the client with its chords, the IDE's chord first and, where the browser or the
/// system keeps it, a caught alternative.
pub struct Binding {
    /// The action the client runs.
    pub action: &'static str,
    /// Its name as shown.
    pub label: &'static str,
    /// Chords on macOS.
    pub mac: &'static [&'static str],
    /// Chords on Windows and Linux.
    pub other: &'static [&'static str],
}

/// The table (behaviour 24: only actions the client performs).
pub const BINDINGS: &[Binding] = &[
    Binding {
        action: "save",
        label: "Save",
        mac: &["Cmd+S"],
        other: &["Ctrl+S"],
    },
    Binding {
        action: "undo",
        label: "Undo",
        mac: &["Cmd+Z"],
        other: &["Ctrl+Z"],
    },
    Binding {
        action: "redo",
        label: "Redo",
        mac: &["Cmd+Shift+Z"],
        other: &["Ctrl+Shift+Z", "Ctrl+Y"],
    },
    Binding {
        action: "goto_file",
        label: "Go to File",
        mac: &["Cmd+Shift+O"],
        other: &["Ctrl+Shift+N", "Ctrl+Shift+O"],
    },
    Binding {
        action: "project",
        label: "Project",
        mac: &["Cmd+1"],
        other: &["Alt+1"],
    },
    Binding {
        action: "editor",
        label: "Editor",
        mac: &["Escape"],
        other: &["Escape"],
    },
    Binding {
        action: "close_editor",
        label: "Close Editor",
        mac: &["Cmd+W", "Ctrl+Shift+W"],
        other: &["Ctrl+F4", "Alt+Shift+W"],
    },
    Binding {
        action: "next_editor",
        label: "Next Editor",
        mac: &["Cmd+Shift+]", "Ctrl+Shift+]"],
        other: &["Alt+Right"],
    },
    Binding {
        action: "previous_editor",
        label: "Previous Editor",
        mac: &["Cmd+Shift+[", "Ctrl+Shift+["],
        other: &["Alt+Left"],
    },
    Binding {
        action: "fullscreen",
        label: "Fullscreen",
        mac: &["Ctrl+Cmd+F"],
        other: &["F11"],
    },
];

/// The class of `chord` on `platform`.
pub fn class(chord: &str, platform: Platform) -> Class {
    let (browser, system) = match platform {
        Platform::Mac => (BROWSER_MAC, SYSTEM_MAC),
        Platform::Other => (BROWSER_OTHER, SYSTEM_OTHER),
    };
    if system.contains(&chord) {
        Class::System
    } else if browser.contains(&chord) {
        Class::Browser
    } else {
        Class::Caught
    }
}

/// The table as the page's JSON block: per platform, per chord its action and class.
pub fn to_json() -> Value {
    let side = |platform: Platform| -> Value {
        BINDINGS
            .iter()
            .flat_map(|b| {
                let chords = if platform == Platform::Mac {
                    b.mac
                } else {
                    b.other
                };
                chords.iter().map(move |c| {
                    json!({"chord": c, "action": b.action, "label": b.label,
                        "class": class(c, platform).name()})
                })
            })
            .collect()
    };
    json!({"mac": side(Platform::Mac), "other": side(Platform::Other)})
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const PLATFORMS: [Platform; 2] = [Platform::Mac, Platform::Other];

    fn chords(b: &Binding, p: Platform) -> &'static [&'static str] {
        if p == Platform::Mac { b.mac } else { b.other }
    }

    /// `SPEC-0383` AK-3: one action per chord, every action reachable, alternatives that type no
    /// characters, no AltGr.
    #[test]
    fn spec0383_ak3_every_action_has_a_caught_chord_and_none_takes_text() {
        for p in PLATFORMS {
            let mut seen = HashSet::new();
            for b in BINDINGS {
                assert!(
                    chords(b, p).iter().any(|c| class(c, p) == Class::Caught),
                    "{} has no caught chord on {p:?}",
                    b.action
                );
                for c in chords(b, p) {
                    assert!(seen.insert(*c), "{c} twice on {p:?}");
                    let parts: Vec<&str> = c.split('+').collect();
                    let key = parts[parts.len() - 1];
                    let letter = key.len() == 1 && key.chars().all(|k| k.is_ascii_alphanumeric());
                    if p == Platform::Mac {
                        assert!(
                            !(parts.contains(&"Alt")
                                && !parts.contains(&"Cmd")
                                && !parts.contains(&"Ctrl")
                                && letter),
                            "{c} types a character on macOS"
                        );
                    } else {
                        assert!(
                            !(parts.contains(&"Ctrl") && parts.contains(&"Alt")),
                            "{c} is AltGr"
                        );
                        assert!(!parts.contains(&"Cmd"), "{c}");
                    }
                    if parts.len() == 1 {
                        assert!(
                            key == "Escape" || key.starts_with('F'),
                            "{c} is plain text input"
                        );
                    }
                }
            }
        }
        assert_eq!(class("Cmd+W", Platform::Mac), Class::Browser);
        assert_eq!(class("Ctrl+F4", Platform::Other), Class::Browser);
        assert_eq!(class("Cmd+Q", Platform::Mac), Class::System);
        assert_eq!(class("Cmd+S", Platform::Mac), Class::Caught);
    }

    #[test]
    fn spec0383_ak3_the_json_block_is_the_table() {
        let json = to_json();
        for p in PLATFORMS {
            let rows = json[if p == Platform::Mac { "mac" } else { "other" }]
                .as_array()
                .unwrap();
            let expected: usize = BINDINGS.iter().map(|b| chords(b, p).len()).sum();
            assert_eq!(rows.len(), expected);
            for row in rows {
                let chord = row["chord"].as_str().unwrap();
                assert_eq!(row["class"], class(chord, p).name());
            }
        }
    }
}
