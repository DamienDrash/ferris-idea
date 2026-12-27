//! Secondary clicks on GPUI elements (`SPEC-0275` behaviour 2): the right button, a two-finger
//! click on a trackpad and, on macOS, a Control-click all open the context menu.
//!
//! GPUI 0.2 on macOS already turns a Control-click into a right click before elements see it and
//! reports the trackpad's secondary click as the right button; the primary-button handler here
//! covers a Control-click that reaches the window untranslated (events posted by other programs).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    App, FocusHandle, InteractiveElement, MouseButton, MouseDownEvent, ParentElement, Styled,
    Window, canvas, point, px,
};

use crate::context_menu::{Button, is_secondary_click};

/// The toolkit's button in the menu model's terms.
pub fn button(b: MouseButton) -> Button {
    match b {
        MouseButton::Left => Button::Primary,
        MouseButton::Right => Button::Secondary,
        _ => Button::Other,
    }
}

/// Whether `e` opens a context menu.
pub fn is_secondary(e: &MouseDownEvent) -> bool {
    is_secondary_click(
        button(e.button),
        e.modifiers.control,
        cfg!(target_os = "macos"),
    )
}

/// Runs `f` on a secondary click on `el`; the click goes no further.
pub fn on_secondary_click<E: InteractiveElement>(
    el: E,
    f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> E {
    let f = Rc::new(f);
    let g = f.clone();
    el.on_mouse_down(MouseButton::Right, move |e, window, cx| {
        cx.stop_propagation();
        f(e, window, cx)
    })
    .on_mouse_down(MouseButton::Left, move |e, window, cx| {
        if is_secondary(e) {
            cx.stop_propagation();
            g(e, window, cx)
        }
    })
}

type Menu = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;
/// What holds the keyboard focus for a selected row, the click that opens its menu, and the menu.
type Row = (FocusHandle, MouseDownEvent, Menu);

thread_local! {
    /// The selected rows with a context menu in the last frame of each window.
    static ROWS: RefCell<HashMap<u64, Vec<Row>>> = RefCell::default();
}

/// Forgets the rows of the last frame; called when the project window draws a new one.
pub fn begin_frame(window: &Window) {
    ROWS.with_borrow_mut(|r| r.remove(&crate::semantics::window_id(window)));
}

/// [`on_secondary_click`] for a row of a list or tree that holds the keyboard as `focus`: while the
/// row is `selected`, the context menu key does what a secondary click on it does (`SPEC-0275` v27
/// behaviour 50).
pub fn on_row_menu<E: InteractiveElement + ParentElement + Styled>(
    row: E,
    selected: bool,
    focus: &FocusHandle,
    f: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> E {
    let menu: Menu = Rc::new(f);
    let clicked = menu.clone();
    let row = on_secondary_click(row, move |e, window, cx| clicked(e, window, cx));
    if !selected {
        return row;
    }
    let focus = focus.clone();
    row.relative().child(
        canvas(
            move |b, window, _| {
                // Below the row, inside what of the list can be seen.
                let mask = window.content_mask().bounds;
                let at = point(b.left() + px(24.), b.bottom());
                let press = MouseDownEvent {
                    button: MouseButton::Right,
                    position: at.min(&mask.bottom_right()).max(&mask.origin),
                    click_count: 1,
                    ..Default::default()
                };
                let window = crate::semantics::window_id(window);
                ROWS.with_borrow_mut(|r| r.entry(window).or_default().push((focus, press, menu)));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

/// Opens the context menu of the selected row whose list has the keyboard focus, then calls `then`;
/// whether there is one.
pub fn open_row_menu(
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut App) + 'static,
) -> bool {
    let found = ROWS.with_borrow(|r| {
        r.get(&crate::semantics::window_id(window))?
            .iter()
            .rev()
            .find(|(focus, _, _)| focus.is_focused(window))
            .map(|(_, press, menu)| (press.clone(), menu.clone()))
    });
    let Some((press, menu)) = found else {
        return false;
    };
    // The key is still being handled by the view that owns the row.
    window.defer(cx, move |window, cx| {
        menu(&press, window, cx);
        // A list may ask the project window for its menu by an event, which goes first.
        cx.defer(then);
    });
    true
}

#[cfg(test)]
mod tests {
    use crate::context_menu::{Button, is_secondary_click};

    /// SPEC-0275 v20 AK-44: on the Mac a Control-click with the primary button is a secondary
    /// click, so the editor's primary handler leaves it to the menu; elsewhere Control-click stays
    /// a primary click (Go to Declaration).
    #[test]
    fn a_control_click_is_no_primary_click_on_the_mac() {
        assert!(is_secondary_click(Button::Primary, true, true));
        assert!(!is_secondary_click(Button::Primary, true, false));
        assert!(!is_secondary_click(Button::Primary, false, true));
        assert!(is_secondary_click(Button::Secondary, false, false));
    }
}
