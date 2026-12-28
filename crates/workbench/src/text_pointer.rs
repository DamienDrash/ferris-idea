//! The mouse pointer over text (`SPEC-0061` v32 behaviour 80): what paints its own text (the editor
//! and every field made of it, the terminal) says here which pointer its parts have. A later part
//! lies over an earlier one, as in the window.

use std::cell::RefCell;

use gpui::{CursorStyle, Hitbox, Window};

thread_local! {
    /// The parts said while places are recorded ([`crate::hit_targets`]), for the window tests: the
    /// toolkit tells the pointer to the system only.
    static SAID: RefCell<Vec<(Hitbox, CursorStyle)>> = const { RefCell::new(Vec::new()) };
}

/// The pointer has the shape `style` over `hitbox`. Called while the frame is painted.
pub(crate) fn over(window: &mut Window, hitbox: &Hitbox, style: CursorStyle) {
    window.set_cursor_style(style, hitbox);
    if crate::hit_targets::recording() {
        SAID.with(|s| s.borrow_mut().push((hitbox.clone(), style)));
    }
}

/// The shape said for the place the pointer is at; `None` where no text is drawn or something lies
/// over it. A hitbox of an earlier frame is never under the pointer.
pub fn shown(window: &Window) -> Option<CursorStyle> {
    SAID.with(|s| {
        let said = s.borrow();
        let last = said.iter().rev().find(|(h, _)| h.is_hovered(window));
        last.map(|(_, style)| *style)
    })
}
