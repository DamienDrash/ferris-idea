//! The keyboard path for Allow once and the sign-in methods (`SPEC-0363` behaviour 30, the owner's
//! decision Q1 of 2026-12-01): what a key on a focused control with `Effect::Trust` does under the
//! setting "Approve with the keyboard".
//!
//! - **Pointer only** (the default): no key presses them; a key says so.
//! - **Space twice**: Space arms (the control must have been shown and focused for 1 s), a second
//!   Space within 2 s presses; never Enter, never key repeat; Escape disarms.
//! - **System check**: Space (after the same second) opens the operating system's presence check.
//!
//! In every setting a key the UI driver delivered (synthesised, `SPEC-0319` v13 behaviour 56e) or
//! one the platform marks as posted by a program (`gpui::KeyOrigin::Program`) does nothing.

use std::time::{Duration, Instant};

use ferris_idea_core::KeyboardApproval;

/// How long a control must have been shown and focused before Space counts.
pub const SETTLE: Duration = Duration::from_secs(1);

/// How long an armed control waits for the second Space.
pub const ARMED_FOR: Duration = Duration::from_secs(2);

/// What a key on a focused Trust control does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing; the sentence says why (shown and announced), `None` for keys the control ignores.
    Nothing(Option<&'static str>),
    /// Arm it: "Press Space again to allow" for 2 s.
    Arm,
    /// Press it.
    Press,
    /// Open the system's presence check; only a confirmed check presses it.
    AskSystem,
    /// Disarm it (Escape).
    Disarm,
}

/// One key down on a focused Trust control.
#[derive(Debug, Clone, Copy)]
pub struct Key<'a> {
    /// The key's name as gpui writes it (`space`, `enter`, `escape`, …).
    pub key: &'a str,
    /// Whether a modifier was held.
    pub modified: bool,
    /// Key repeat.
    pub held: bool,
    /// Delivered by the UI driver.
    pub synthetic: bool,
    /// Where the platform says it came from.
    pub origin: gpui::KeyOrigin,
}

/// The sentence for a key under Pointer only.
pub const POINTER_ONLY: &str = "Allow needs a click. Keys cannot approve in this setting.";
/// The sentence for a key a program sent.
pub const NOT_FROM_KEYBOARD: &str =
    "Keys sent by a program cannot approve; press Space on the keyboard or click.";
/// The sentence for Enter under the keyboard settings.
pub const NOT_ENTER: &str = "Enter never approves. Press Space twice or click.";
/// The sentence for Space too soon after the control appeared.
pub const TOO_SOON: &str = "Allow is not active yet: wait a moment, then press Space.";

/// What `key` does on a control focused (and shown) since `since`, armed at `armed`, at `now`.
pub fn verdict(
    setting: KeyboardApproval,
    key: Key<'_>,
    since: Instant,
    armed: Option<Instant>,
    now: Instant,
) -> Verdict {
    if key.key == "escape" && armed.is_some() {
        return Verdict::Disarm;
    }
    if !matches!(key.key, "space" | "enter") {
        return Verdict::Nothing(None);
    }
    if key.synthetic || key.origin == gpui::KeyOrigin::Program {
        return Verdict::Nothing(Some(NOT_FROM_KEYBOARD));
    }
    if setting == KeyboardApproval::Pointer {
        return Verdict::Nothing(Some(POINTER_ONLY));
    }
    if key.key == "enter" || key.modified {
        return Verdict::Nothing(Some(NOT_ENTER));
    }
    if key.held {
        return Verdict::Nothing(None);
    }
    if now.saturating_duration_since(since) < SETTLE {
        return Verdict::Nothing(Some(TOO_SOON));
    }
    match setting {
        KeyboardApproval::SystemCheck => Verdict::AskSystem,
        _ => match armed {
            Some(at) if now.saturating_duration_since(at) < ARMED_FOR => Verdict::Press,
            _ => Verdict::Arm,
        },
    }
}

/// What the line under Allow once says of the keyboard path (behaviour 29).
pub fn hint(setting: KeyboardApproval) -> &'static str {
    match setting {
        KeyboardApproval::Pointer => "Only you can approve: click to allow.",
        KeyboardApproval::SpaceTwice => "Only you can approve: click, or press Space twice.",
        KeyboardApproval::SystemCheck => {
            "Only you can approve: click, or press Space and confirm with the system check."
        }
    }
}

/// Where this platform cannot tell keys a program posted from the keyboard's, the setting says
/// so (behaviour 30).
pub fn platform_note() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        None
    } else if cfg!(target_os = "windows") {
        Some(
            "Windows does not tell Ferris IDEA whether a key came from the keyboard or from \
             another program; keys of Ferris IDEA's own UI driver are refused.",
        )
    } else {
        Some(
            "On Wayland Ferris IDEA cannot tell keys from the keyboard from keys another program \
             sent (on X11 it can); keys of Ferris IDEA's own UI driver are refused.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str) -> Key<'_> {
        Key {
            key: k,
            modified: false,
            held: false,
            synthetic: false,
            origin: gpui::KeyOrigin::Keyboard,
        }
    }

    /// `SPEC-0363` AK-19 without a window: Pointer only never presses; Space twice arms after a
    /// second and presses within two; Enter, key repeat, the driver's and a program's keys never
    /// press; Escape disarms; System check asks.
    #[test]
    fn keys_press_only_as_the_setting_says() {
        use KeyboardApproval::*;
        let t0 = Instant::now();
        let late = t0 + Duration::from_millis(1100);
        assert_eq!(
            verdict(Pointer, key("space"), t0, None, late),
            Verdict::Nothing(Some(POINTER_ONLY))
        );
        assert_eq!(
            verdict(
                SpaceTwice,
                key("space"),
                t0,
                None,
                t0 + Duration::from_millis(500)
            ),
            Verdict::Nothing(Some(TOO_SOON))
        );
        assert_eq!(
            verdict(SpaceTwice, key("space"), t0, None, late),
            Verdict::Arm
        );
        let armed = Some(late);
        let soon = late + Duration::from_millis(300);
        assert_eq!(
            verdict(SpaceTwice, key("space"), t0, armed, soon),
            Verdict::Press
        );
        assert_eq!(
            verdict(SpaceTwice, key("space"), t0, armed, late + ARMED_FOR),
            Verdict::Arm,
            "too late: arms again"
        );
        assert_eq!(
            verdict(SpaceTwice, key("enter"), t0, armed, soon),
            Verdict::Nothing(Some(NOT_ENTER))
        );
        let held = Key {
            held: true,
            ..key("space")
        };
        assert_eq!(
            verdict(SpaceTwice, held, t0, armed, soon),
            Verdict::Nothing(None)
        );
        let driver = Key {
            synthetic: true,
            ..key("space")
        };
        assert_eq!(
            verdict(SpaceTwice, driver, t0, armed, soon),
            Verdict::Nothing(Some(NOT_FROM_KEYBOARD))
        );
        let posted = Key {
            origin: gpui::KeyOrigin::Program,
            ..key("space")
        };
        assert_eq!(
            verdict(SystemCheck, posted, t0, None, late),
            Verdict::Nothing(Some(NOT_FROM_KEYBOARD))
        );
        assert_eq!(
            verdict(SpaceTwice, key("escape"), t0, armed, soon),
            Verdict::Disarm
        );
        assert_eq!(
            verdict(SystemCheck, key("space"), t0, None, late),
            Verdict::AskSystem
        );
    }
}
