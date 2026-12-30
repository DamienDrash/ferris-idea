//! The rest of a double click on something that acted at the first click and closed (`SPEC-0067` v18
//! behaviour 4): the second press would reach what lies under the list that has just gone.

use std::cell::Cell;

use gpui::{
    App, ClickEvent, DispatchPhase, IntoElement, MouseDownEvent, Styled, Window, WindowId, canvas,
};

thread_local! {
    /// The window in which a click has acted; its next press belongs to that click if the system
    /// counts it as one more of the same (its double-click time and distance).
    static ACTED: Cell<Option<WindowId>> = const { Cell::new(None) };
}

/// `click` has acted, and what was clicked may be gone: further presses of it do nothing.
pub(crate) fn swallow_rest(click: &ClickEvent, window: &Window) {
    if matches!(click, ClickEvent::Mouse(_)) {
        ACTED.set(Some(window.window_handle().window_id()));
    }
}

/// Keeps the rest of such a click from everything in the window. The first child of the window, so
/// it is asked first.
pub(crate) fn guard() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| window.on_mouse_event(keep_back),
    )
    .absolute()
    .size_0()
}

fn keep_back(press: &MouseDownEvent, phase: DispatchPhase, window: &mut Window, cx: &mut App) {
    if phase != DispatchPhase::Capture {
        return;
    }
    if press.click_count < 2 {
        ACTED.set(None);
    } else if ACTED.get() == Some(window.window_handle().window_id()) {
        window.prevent_default();
        cx.stop_propagation();
    }
}
