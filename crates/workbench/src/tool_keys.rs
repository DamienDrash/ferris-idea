//! The keyboard focus of the buttons of a tool window (`SPEC-0319` v15 behaviour 56f, section "Who can
//! answer by keyboard alone"): each button drawn is a stop of Tab in the order it is drawn, Enter and
//! Space press it as a click does, and what only the person decides takes no key of a program, no
//! held key, none within [`KEY_SETTLE`] after the content changed, none where a program moved the focus to
//! the button and none on a system that does not say who sent it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use ferris_idea_i18n::protected;
use gpui::{
    Context, Div, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    ScrollHandle, Styled, Window, canvas, div, px,
};

use crate::ai_chat_view::KEY_SETTLE;
use crate::dialog_keys::{Control, DialogKey, press};
use crate::palette::Palette;

/// What a press of a button does in its view.
pub(crate) type Press<V> = Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>)>;

struct Stop<V> {
    control: Control,
    /// `None`: a field, whose keys are its own but Tab and Escape.
    press: Option<Press<V>>,
}

/// What a key does in the tool window.
pub(crate) enum ToolKey<V> {
    /// Not one of the buttons'.
    Pass,
    /// Taken; the view draws again.
    Taken,
    /// It is not surely the person's, and the button is one that only the person presses.
    Refused(NotYours),
    /// Presses the button.
    Press(Press<V>),
}

/// Why a key does not press a button that only the person presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotYours {
    /// A program sent the key.
    Program,
    /// The system does not say who sent it.
    NoOrigin,
    /// A program moved the focus to the button, so the person's key was meant for something else.
    Led,
}

impl NotYours {
    /// What the window says.
    pub fn text(self) -> String {
        String::from(match self {
            Self::Program => protected!("person-keys-program"),
            Self::NoOrigin => protected!("person-keys-no-origin"),
            Self::Led => protected!("person-keys-led"),
        })
    }

    /// What a dialog says, which Escape would close.
    pub fn text_in_dialog(self) -> String {
        match self {
            Self::Led => protected!("person-keys-led-tab").into(),
            other => other.text(),
        }
    }
}

/// The buttons of a tool window and the one with the focus.
pub(crate) struct ToolKeys<V> {
    handles: RefCell<HashMap<String, FocusHandle>>,
    stops: RefCell<Vec<Stop<V>>>,
    /// The button with the focus, as the frame being drawn found it.
    focused: RefCell<Option<String>>,
    changed: Option<Instant>,
    /// A program's Tab moved the focus to where it is.
    led: Cell<bool>,
    /// Tab moved the focus: the button scrolls into view once.
    show: Rc<Cell<bool>>,
    /// Of the part of the window that scrolls.
    pub scroll: ScrollHandle,
}

impl<V: 'static> ToolKeys<V> {
    pub fn new() -> Self {
        Self {
            handles: RefCell::default(),
            stops: RefCell::default(),
            focused: RefCell::default(),
            changed: None,
            led: Cell::default(),
            show: Rc::default(),
            scroll: ScrollHandle::new(),
        }
    }

    /// The content changed: a key pressed for what was shown before decides nothing now.
    pub fn content_changed(&mut self) {
        self.changed = Some(Instant::now());
    }

    /// Before the buttons are drawn.
    pub fn begin(&self, window: &Window) {
        self.stops.borrow_mut().clear();
        let handles = self.handles.borrow();
        let on = handles.iter().find(|(_, h)| h.is_focused(window));
        self.focused.replace(on.map(|(id, _)| id.clone()));
    }

    /// Whether the button `id` has the focus.
    pub fn on(&self, id: &str) -> bool {
        self.focused.borrow().as_deref() == Some(id)
    }

    /// `button` as the next stop `control`, inside a frame that shows the focus. `scrolls`: it lies in
    /// the part that [`Self::scroll`] moves.
    pub fn stop(
        &self,
        control: Control,
        scrolls: bool,
        press: Press<V>,
        button: impl IntoElement,
        cx: &mut Context<V>,
    ) -> Div {
        let id = control.id.clone();
        self.stops.borrow_mut().push(Stop {
            control,
            press: Some(press),
        });
        let handle = (self.handles.borrow_mut())
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let frame = div()
            .relative()
            .flex_none()
            .track_focus(&handle)
            .child(button);
        self.framed(&id, scrolls, frame)
    }

    /// `field`, which has the focus `handle`, as the next stop.
    pub fn field(&self, id: &str, handle: FocusHandle, field: impl IntoElement) -> Div {
        self.stops.borrow_mut().push(Stop {
            control: Control::button(id),
            press: None,
        });
        self.handles.borrow_mut().insert(id.to_owned(), handle);
        let frame = div().relative().flex_1().min_w_0().child(field);
        self.framed(id, true, frame)
    }

    fn framed(&self, id: &str, scrolls: bool, frame: Div) -> Div {
        if !self.on(id) {
            return frame;
        }
        let outline = div()
            .absolute()
            .inset_0()
            .border_2()
            .rounded(px(6.))
            .border_color(crate::workbench_view::c(Palette::current().focus_outline()));
        let frame = frame.child(outline);
        match scrolls && self.show.get() {
            true => frame.child(self.shown(&self.scroll)),
            false => frame,
        }
    }

    /// Scrolls the button around it into view.
    /// `scroll` moves the part it lies in.
    pub fn shown(&self, scroll: &ScrollHandle) -> impl IntoElement + use<V> {
        let (show, scroll) = (self.show.clone(), scroll.clone());
        canvas(
            move |bounds, window, cx| {
                if !show.take() {
                    return;
                }
                let view = window.content_mask().bounds;
                let above = view.top() - bounds.top();
                let below = bounds.bottom() - view.bottom();
                let by = match () {
                    () if above > px(0.) => above,
                    () if below > px(0.) => -below,
                    () => return,
                };
                let mut at = scroll.offset();
                at.y += by;
                scroll.set_offset(at);
                window.defer(cx, |window, _| window.refresh());
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// After the buttons were drawn: a focused button that has gone gives the focus to `window_focus`.
    pub fn end(&self, window_focus: &FocusHandle, window: &mut Window, cx: &mut Context<V>) {
        let stops = self.stops.borrow();
        self.handles.borrow_mut().retain(|id, handle| {
            let drawn = stops.iter().any(|s| &s.control.id == id);
            if !drawn && handle.is_focused(window) {
                window.focus(window_focus, cx);
            }
            drawn
        });
    }

    /// Reads a key while the focus is on `window_focus` or on a button.
    pub fn key(
        &self,
        event: &KeyDownEvent,
        window_focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> ToolKey<V> {
        let k = &event.keystroke;
        let m = &k.modifiers;
        if m.platform || m.control || m.alt {
            return ToolKey::Pass;
        }
        let stops = self.stops.borrow();
        let handles = self.handles.borrow();
        let focused = |s: &Stop<V>| handles[&s.control.id].is_focused(window);
        let at = stops.iter().position(focused);
        let n = stops.len();
        match k.key.as_str() {
            "tab" if n > 0 && (at.is_some() || window_focus.is_focused(window)) => {
                let next = match (at, m.shift) {
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                    (None, false) => 0,
                    (None, true) => n - 1,
                };
                self.show.set(true);
                self.led.set(crate::semantics::key_of_a_program());
                window.focus(&handles[&stops[next].control.id], cx);
                ToolKey::Taken
            }
            "escape" if at.is_some() => {
                window.focus(window_focus, cx);
                ToolKey::Taken
            }
            "enter" | "space" => {
                let Some((stop, does)) = at
                    .map(|i| &stops[i])
                    .and_then(|s| Some((s, s.press.clone()?)))
                else {
                    return ToolKey::Pass;
                };
                if m.shift {
                    return ToolKey::Taken;
                }
                let settled = self.changed.is_none_or(|t| t.elapsed() >= KEY_SETTLE);
                let program = crate::semantics::key_of_a_program();
                let enter = k.key == "enter";
                let decides = stop.control.decides;
                match press(&stop.control, enter, event.is_held, settled, program) {
                    DialogKey::Press(_) if decides && crate::semantics::key_without_origin() => {
                        ToolKey::Refused(NotYours::NoOrigin)
                    }
                    DialogKey::Press(_) if decides && self.led.get() => {
                        ToolKey::Refused(NotYours::Led)
                    }
                    DialogKey::Press(_) => ToolKey::Press(does),
                    DialogKey::Refused(why) => ToolKey::Refused(why),
                    _ => ToolKey::Taken,
                }
            }
            _ => ToolKey::Pass,
        }
    }
}
