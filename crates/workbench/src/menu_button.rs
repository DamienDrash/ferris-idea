//! The click of a button that opens a menu (`SPEC-0061` v33 behaviour 82).
//!
//! A menu closes at a press outside it, and its own button is outside it. The click that ends that
//! press found the menu closed and opened it again, so a second click never closed a menu. Whether
//! the menu was open is therefore asked when the button is pressed, not when it is clicked.

use std::cell::Cell;

use gpui::{App, ClickEvent, StatefulInteractiveElement, Window};

thread_local! {
    /// Whether the menu of the button pressed last was open at the press.
    static OPEN_AT_PRESS: Cell<bool> = const { Cell::new(false) };
}

/// A button whose menu closes at a press outside it (`on_mouse_down_out`).
pub(crate) trait MenuButton: StatefulInteractiveElement + Sized {
    /// `open_menu` at a click, but not at the click whose press closed the button's own menu;
    /// `open` says whether that menu is drawn now. A key that presses the button always gets
    /// through, since no press has closed anything then.
    fn on_menu_click(
        self,
        open: bool,
        open_menu: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        // While the press goes down, so that nothing on the button can keep it back.
        self.capture_any_mouse_down(move |_, _, _| OPEN_AT_PRESS.set(open))
            .on_click(move |e, window, cx| {
                let closed_it = matches!(e, ClickEvent::Mouse(_)) && OPEN_AT_PRESS.take();
                if closed_it {
                    // Nor does the click go on to what lies around the button.
                    cx.stop_propagation();
                } else {
                    open_menu(e, window, cx);
                }
            })
    }
}

impl<E: StatefulInteractiveElement> MenuButton for E {}
