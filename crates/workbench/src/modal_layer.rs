//! The layer a dialog lies on (`SPEC-0388` behaviour 1a): it covers the whole window, so a press or
//! the wheel beside the dialog reaches nothing under it, and the keys stay with the dialog. A press
//! beside the dialog does not close it, because that would throw away what was typed and not applied.

use gpui::{App, FocusHandle, KeyDownEvent, SharedString, Stateful, Window, div, prelude::*, px};

use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};

/// `dialog` centred `top` below the window's top on a layer of its own. `scope` holds the focus while
/// any part of the dialog has it; when none has, a press beside the dialog gives it to `focus`.
pub(crate) fn modal_layer(
    id: &'static str,
    top: f32,
    scope: &FocusHandle,
    focus: &FocusHandle,
    dialog: impl IntoElement,
) -> Stateful<gpui::Div> {
    let (scope, focus) = (scope.clone(), focus.clone());
    div()
        .id(id)
        .absolute()
        .inset_0()
        .occlude()
        .on_any_mouse_down(move |_, window: &mut Window, cx: &mut App| {
            if !scope.contains_focused(window, cx) {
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
                .bottom_0()
                .flex()
                .items_start()
                .justify_center()
                .child(dialog),
        )
}

/// A button at the foot of a dialog, found by `id` in the semantic tree; `primary` for the one that
/// Enter presses, else the one that leaves the dialog without doing anything.
pub(crate) fn dialog_button(
    id: &'static str,
    label: impl Into<SharedString>,
    primary: bool,
) -> Stateful<gpui::Div> {
    let label = label.into();
    crate::metrics::button(id, label.clone(), primary)
        .flex_none()
        .relative()
        .semantics(
            Semantics::new(Role::Button)
                .name(label)
                .test_id(id)
                .action(AxAction::Click)
                .effects(&[if primary { Effect::Write } else { Effect::None }]),
        )
}

/// Gives the focus back to `focus` and sends `event`, pressed while the focus was elsewhere, there
/// again; `true` when it is on its way. What a key may decide depends on where it came from
/// (`SPEC-0376` behaviour 14a), so that is kept: a program's key comes back as one, and a held key
/// is not sent, because it would look like a fresh one; its next repeat arrives by itself.
pub(crate) fn return_key(
    event: &KeyDownEvent,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    window.focus(focus, cx);
    if event.is_held {
        return false;
    }
    let program =
        crate::semantics::is_synthesized() || gpui::key_origin() == gpui::KeyOrigin::Program;
    let key = event.keystroke.clone();
    window.defer(cx, move |window, cx| {
        if program {
            crate::semantics::synthesizing(|| window.dispatch_keystroke(key, cx));
        } else {
            window.dispatch_keystroke(key, cx);
        }
    });
    true
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use gpui::{Context, Keystroke, TestAppContext, VisualTestContext};

    /// A part with the focus handle `dialog` in a part with `below`: keys outside `dialog` go back
    /// to it; `got` is what arrives there, with "held" and "program".
    struct Two {
        below: FocusHandle,
        dialog: FocusHandle,
        got: Vec<(String, bool, bool)>,
    }

    impl Render for Two {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .track_focus(&self.below)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    if !this.dialog.is_focused(window) {
                        return_key(e, &this.dialog.clone(), window, cx);
                    }
                }))
                .child(
                    div()
                        .size_full()
                        .track_focus(&self.dialog)
                        .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, _| {
                            let program = crate::semantics::is_synthesized();
                            this.got.push((e.keystroke.key.clone(), e.is_held, program));
                        })),
                )
        }
    }

    /// `SPEC-0275` AK-57: a key that comes back is still a held key or a program's key.
    #[gpui::test]
    fn a_returned_key_keeps_where_it_came_from(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, cx| Two {
            below: cx.focus_handle(),
            dialog: cx.focus_handle(),
            got: Vec::new(),
        });
        let two = window.root(cx).unwrap();
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        let enter = Keystroke::parse("enter").unwrap();
        let held = KeyDownEvent {
            keystroke: enter.clone(),
            is_held: true,
            prefer_character_input: false,
        };
        let mut arrives = |send: &dyn Fn(&mut VisualTestContext)| {
            two.update_in(cx, |t, window, cx| {
                t.got.clear();
                window.focus(&t.below, cx);
            });
            cx.run_until_parked();
            send(cx);
            cx.run_until_parked();
            let back = two.update_in(cx, |t, window, _| t.dialog.is_focused(window));
            assert!(back, "the focus is back");
            two.read_with(cx, |t, _| t.got.clone())
        };
        let key = |held, program| ("enter".to_owned(), held, program);
        assert_eq!(
            arrives(&|cx| cx.simulate_keystrokes("enter")),
            [key(false, false)]
        );
        // The first repeat only brings the focus back, the second one is a repeat still.
        assert!(arrives(&|cx| cx.simulate_event(held.clone())).is_empty());
        assert_eq!(
            arrives(&|cx| {
                cx.simulate_event(held.clone());
                cx.simulate_event(held.clone());
            }),
            [key(true, false)]
        );
        assert_eq!(
            arrives(&|cx| cx.update(|window, cx| {
                crate::semantics::synthesizing(|| window.dispatch_keystroke(enter.clone(), cx));
            })),
            [key(false, true)]
        );
    }
}
