//! The layer a dialog lies on (`SPEC-0388` behaviour 1a): it covers the whole window, so a press or
//! the wheel beside the dialog reaches nothing under it, and the keys stay with the dialog. A press
//! beside the dialog does not close it, because that would throw away what was typed and not applied.

use gpui::{App, FocusHandle, Stateful, Window, div, prelude::*, px};

/// `dialog`, whose focus is `focus`, centred `top` below the window's top on a layer of its own.
pub(crate) fn modal_layer(
    id: &'static str,
    top: f32,
    focus: &FocusHandle,
    dialog: impl IntoElement,
) -> Stateful<gpui::Div> {
    let focus = focus.clone();
    div()
        .id(id)
        .absolute()
        .inset_0()
        .occlude()
        .on_any_mouse_down(move |_, window: &mut Window, cx: &mut App| {
            if !focus.contains_focused(window, cx) {
                window.focus(&focus, cx);
            }
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .absolute()
                .top(px(top))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(dialog),
        )
}
