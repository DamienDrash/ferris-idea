//! `SPEC-0061` AK-42 (v23, behaviour 72): when a window on Windows takes back the keyboard focus. The
//! rule of the vendored toolkit is plain Rust; its crate builds for Windows only, so it is tested here.

#[path = "../../../../vendor/gpui-0.3/gpui_platform_windows/src/focus_rule.rs"]
mod focus_rule;

use focus_rule::{FocusState, focus_is_missing};

/// Of all sixteen states only one takes the focus: in front, enabled, not minimized, without it.
#[test]
fn only_a_window_in_front_without_the_focus_takes_it() {
    for bits in 0..16u8 {
        let state = FocusState {
            foreground: bits & 1 != 0,
            enabled: bits & 2 != 0,
            minimized: bits & 4 != 0,
            has_focus: bits & 8 != 0,
        };
        assert_eq!(focus_is_missing(state), bits == 0b0011, "{bits:04b}");
    }
}
