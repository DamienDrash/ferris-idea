//! The keyboard in a dialog of buttons and checkboxes (`SPEC-0376` behaviour 14a): Tab order, the
//! focus frame, and which key presses what. A decision needs a key the person pressed on purpose:
//! never key repeat, never one meant for the step before, never one a program sent, and none where a
//! program moved the focus.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, Window, div};
use gpui::{ParentElement, Styled, px};

use crate::ai_chat_view::KEY_SETTLE;
use crate::palette::Palette;
use crate::semantics;
use crate::tool_keys::NotYours;

/// One control of the dialog, in the order it is seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Control {
    /// Its test id.
    pub id: String,
    /// A checkbox: Space only.
    pub check: bool,
    /// Decides something only the person may (effect `trust`).
    pub decides: bool,
}

impl Control {
    pub fn button(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            check: false,
            decides: false,
        }
    }

    pub fn check(id: impl Into<String>) -> Self {
        Self {
            check: true,
            ..Self::button(id)
        }
    }

    pub fn decides(self, decides: bool) -> Self {
        Self { decides, ..self }
    }
}

/// What a key does in the dialog.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DialogKey {
    /// Not the dialog's.
    Pass,
    /// Taken; nothing else happens.
    Taken,
    /// Escape.
    Close,
    /// Presses the control.
    Press(String),
    /// It is not surely the person's, and the control decides.
    Refused(NotYours),
}

/// What Space or Enter does on `control`.
pub(crate) fn press(
    control: &Control,
    enter: bool,
    held: bool,
    settled: bool,
    program: bool,
) -> DialogKey {
    if held || !settled || (enter && control.check) {
        DialogKey::Taken
    } else if control.decides && program {
        DialogKey::Refused(NotYours::Program)
    } else {
        DialogKey::Press(control.id.clone())
    }
}

/// The keyboard focus of an open dialog.
#[derive(Default)]
pub(crate) struct DialogKeys {
    handles: HashMap<String, FocusHandle>,
    focused: Option<String>,
    stage: Option<String>,
    changed: Option<Instant>,
    /// A program moved the focus to where it is, or pressed what moved it there. Only the person's own
    /// Tab or click ends it.
    led: Rc<Cell<bool>>,
}

impl DialogKeys {
    /// For a dialog that another one opens: the key that pressed there presses nothing here.
    pub fn after_a_press() -> Self {
        Self {
            changed: Some(Instant::now()),
            ..Self::default()
        }
    }

    /// The control with the focus, as last drawn.
    pub fn focused(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    /// Follows the dialog, before it is drawn and before a key is read: a new `stage` that `asks`,
    /// the first one, and a focused control that has gone put the focus on `first`.
    pub fn sync(
        &mut self,
        stage: &str,
        asks: bool,
        controls: &[Control],
        first: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        for c in controls {
            self.handles
                .entry(c.id.clone())
                .or_insert_with(|| cx.focus_handle());
        }
        let opened = self.stage.is_none();
        let new = self.stage.as_deref() != Some(stage);
        if new {
            self.stage = Some(stage.to_owned());
            if !opened {
                self.changed = Some(Instant::now());
            }
        }
        let gone = self.focused.as_ref().is_some_and(|f| {
            !controls.iter().any(|c| &c.id == f) && self.handles[f].is_focused(window)
        });
        if (opened || (new && asks) || gone)
            && let Some(h) = self.handles.get(first)
        {
            window.focus(h, cx);
        }
        self.focused = self.at(controls, window).map(|i| controls[i].id.clone());
    }

    /// Follows controls inside a tool window, before they are drawn and before a key is read: unlike a
    /// dialog they never take the focus themselves. Answers whether the focused one has gone.
    pub fn follow(&mut self, controls: &[Control], window: &Window, cx: &mut App) -> bool {
        for c in controls {
            self.handles
                .entry(c.id.clone())
                .or_insert_with(|| cx.focus_handle());
        }
        let gone = self.focused.as_ref().is_some_and(|f| {
            !controls.iter().any(|c| &c.id == f) && self.handles[f].is_focused(window)
        });
        self.focused = self.at(controls, window).map(|i| controls[i].id.clone());
        gone
    }

    /// The focus came to a control that decides: a key right after was meant for something else.
    pub fn wait(&mut self) {
        self.changed = Some(Instant::now());
    }

    fn at(&self, controls: &[Control], window: &Window) -> Option<usize> {
        controls.iter().position(|c| {
            self.handles
                .get(&c.id)
                .is_some_and(|h| h.is_focused(window))
        })
    }

    /// Puts the focus on the control `id`, once it was followed.
    pub fn focus(&self, id: &str, window: &mut Window, cx: &mut App) {
        if let Some(h) = self.handles.get(id) {
            window.focus(h, cx);
        }
    }

    /// Reads a key; Tab moves the focus here.
    pub fn key(
        &mut self,
        e: &KeyDownEvent,
        controls: &[Control],
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> DialogKey {
        let (k, m) = (&e.keystroke, &e.keystroke.modifiers);
        if k.key == "escape" {
            return DialogKey::Close;
        }
        if m.platform || m.control || m.alt {
            return DialogKey::Pass;
        }
        let at = self.at(controls, window);
        match k.key.as_str() {
            "tab" => {
                let n = controls.len();
                let next = match (at, m.shift) {
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                    (None, false) => 0,
                    (None, true) => n - 1,
                };
                self.led.set(semantics::key_of_a_program());
                window.focus(&self.handles[&controls[next].id], cx);
                DialogKey::Taken
            }
            "space" | "enter" => {
                let Some(i) = at.filter(|_| !m.shift) else {
                    return DialogKey::Taken;
                };
                let settled = self.changed.is_none_or(|t| t.elapsed() >= KEY_SETTLE);
                let program = semantics::key_of_a_program();
                match press(&controls[i], k.key == "enter", e.is_held, settled, program) {
                    DialogKey::Press(_) if controls[i].decides && self.led.get() => {
                        DialogKey::Refused(NotYours::Led)
                    }
                    pressed @ DialogKey::Press(_) => {
                        self.led.set(program || self.led.get());
                        pressed
                    }
                    other => other,
                }
            }
            _ => DialogKey::Pass,
        }
    }

    /// `control` inside the frame that shows the focus; a click on it moves the focus there.
    pub fn framed(&self, id: &str, control: impl IntoElement) -> gpui::Div {
        let on = self.focused() == Some(id);
        let frame = div()
            .border_2()
            .rounded(px(6.))
            .border_color(if on {
                crate::workbench_view::c(Palette::current().focus)
            } else {
                gpui::transparent_black()
            })
            .child(control);
        let led = self.led.clone();
        match self.handles.get(id) {
            Some(h) => frame
                .track_focus(h)
                .capture_any_mouse_down(move |_, _, _| led.set(semantics::is_made_here())),
            None => frame,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0376 AK-13 without a window: what Space and Enter press.
    #[test]
    fn only_a_fresh_key_of_the_person_decides() {
        let decide = Control::button("match").decides(true);
        let yes = || DialogKey::Press("match".into());
        for enter in [true, false] {
            assert_eq!(press(&decide, enter, false, true, false), yes());
            assert_eq!(press(&decide, enter, true, true, false), DialogKey::Taken);
            assert_eq!(press(&decide, enter, false, false, false), DialogKey::Taken);
            assert_eq!(
                press(&decide, enter, false, true, true),
                DialogKey::Refused(NotYours::Program)
            );
        }
        // What decides nothing takes a program's keys, too; Enter ticks no checkbox.
        let close = Control::button("close");
        assert_eq!(
            press(&close, true, false, true, true),
            DialogKey::Press("close".into())
        );
        let check = Control::check("qr");
        assert_eq!(press(&check, true, false, true, false), DialogKey::Taken);
        assert_eq!(
            press(&check, false, false, true, false),
            DialogKey::Press("qr".into())
        );
    }
}
