//! The room's part of the Debug tool window (`SPEC-0323` v21 and v22, behaviours 95 and 96): who may watch
//! or steer the session shown, and the sessions others share.

use ferris_idea_i18n::{protected, t};
use gpui::{Context, KeyDownEvent, Window, div, prelude::*, px};

use super::{DebugState, DebugView, DebugViewEvent};
use crate::debug_model::{Command, Controller};
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::palette::Palette;
use crate::room_debug::SharedDebug;
use crate::semantics::{Annotated, AxAction, Role, Semantics};
use crate::workbench_view::c;

/// What the tool window knows of the room.
#[derive(Default)]
pub(super) struct RoomPart {
    /// The window is in a room.
    in_room: bool,
    /// The sessions others share.
    others: Vec<SharedDebug>,
    /// The host's id of the window's own session, and what others may do with it.
    pub(super) own: Option<(String, &'static str)>,
    /// The session shown is another member's.
    pub(super) watching: bool,
    /// The keyboard in the strip (`SPEC-0323` v28 behaviour 106).
    keys: DialogKeys,
}

impl RoomPart {
    /// The strip's controls as they are seen.
    fn controls(&self) -> Vec<Control> {
        if !self.in_room {
            return Vec::new();
        }
        let own = MODES.iter().filter(|_| self.own.is_some());
        let others = (0..self.others.len()).map(|i| format!("debug-watch-shared-{i}"));
        own.map(|(_, id, _)| (*id).to_owned())
            .chain(others)
            .map(Control::button)
            .collect()
    }
}

/// The choices of the owner: mode, control, text.
// not-shown-from: the modes on the wire and their test ids; the buttons say `share_mode_word`
const MODES: [(&str, &str, &str); 3] = [
    ("off", "debug-share-off", "Off"),
    ("read", "debug-share-read", "Watch"),
    ("control", "debug-share-control", "Watch and control"),
];
// not-shown-to-here

impl DebugView {
    /// Whether the window is in a room, and what others share there.
    pub(crate) fn set_room(
        &mut self,
        in_room: bool,
        others: Vec<SharedDebug>,
        cx: &mut Context<Self>,
    ) {
        self.room.in_room = in_room;
        self.room.others = others;
        cx.notify();
    }

    /// The host took the owner's choice for `session`.
    pub(crate) fn set_shared_mode(
        &mut self,
        session: &str,
        mode: &'static str,
        cx: &mut Context<Self>,
    ) {
        if let Some(own) = self.room.own.as_mut().filter(|o| o.0 == session) {
            own.1 = mode;
        }
        cx.notify();
    }

    /// Whether a session of this window is going (not one it only watches).
    pub(crate) fn own_session_goes(&self) -> bool {
        self.active() && !self.room.watching
    }

    /// Shows another member's session through `controller`.
    pub(crate) fn show_shared(
        &mut self,
        title: &str,
        controller: Controller,
        cx: &mut Context<Self>,
    ) {
        if let Some(old) = self.controller.take() {
            old.send(Command::Stop);
        }
        title.clone_into(&mut self.name);
        self.console = format!("{}\n", t!("d2-debug-watching", title = title));
        self.echo = None;
        self.set_frames(Vec::new());
        self.vars = Default::default();
        self.results.clear();
        self.threads.clear();
        // Rerun would start a session of this window in its place.
        self.last = None;
        self.state = DebugState::Running;
        self.room.watching = true;
        self.room.own = None;
        self.controller = Some(controller);
        self.poll(cx);
        cx.notify();
    }

    /// What others may do with the session shown (`off`, `read`, `control`); `None` when it is
    /// not shareable (window tests).
    pub fn shared_mode(&self) -> Option<&'static str> {
        self.room.own.as_ref().map(|o| o.1)
    }

    /// The rows of the sessions others share (window tests).
    pub fn shared_rows(&self) -> Vec<String> {
        self.room.others.iter().map(SharedDebug::label).collect()
    }

    /// The strip follows the focus; when the control that had it goes, the tool window keeps it.
    pub(super) fn sync_room_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let controls = self.room.controls();
        if self.room.keys.follow(&controls, window, cx) {
            window.focus(&self.focus, cx);
        }
    }

    /// Tab from the tool window into the strip and through it; Space and Enter press.
    pub(super) fn on_room_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_room_keys(window, cx);
        let controls = self.room.controls();
        let inside = self.room.keys.focused().is_some();
        if controls.is_empty() || !(inside || self.focus.is_focused(window)) {
            return;
        }
        if !inside && event.keystroke.key != "tab" {
            return;
        }
        match self.room.keys.key(event, &controls, window, cx) {
            // Escape leaves the tool window, as everywhere in it.
            DialogKey::Pass | DialogKey::Close => return,
            DialogKey::Taken | DialogKey::Refused(_) => {}
            DialogKey::Press(id) => self.press_room(&id, cx),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// What a click on the strip's control `id` and a key do.
    fn press_room(&mut self, id: &str, cx: &mut Context<Self>) {
        let mode = MODES.iter().find(|(_, m, _)| *m == id);
        if let (Some((mode, ..)), Some((session, _))) = (mode, &self.room.own) {
            cx.emit(DebugViewEvent::Share(session.clone(), mode));
        }
        let row = id.strip_prefix("debug-watch-shared-");
        if let Some(shared) = row
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| self.room.others.get(i))
        {
            cx.emit(DebugViewEvent::WatchShared(shared.clone()));
        }
    }

    /// The strip above the tabs; nothing outside a room.
    pub(super) fn room_strip(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        if !self.room.in_room {
            return Vec::new();
        }
        let p = Palette::current();
        let row = || {
            div()
                .h(px(30.))
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .px_3()
                .border_b_1()
                .border_color(c(p.separator))
        };
        let button = |id: &str, text: &str, name: &str, on: bool| {
            let pressed = id.to_owned();
            let element = gpui::SharedString::from(id.to_owned());
            let control = crate::metrics::button(element, text.to_owned(), on)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(name)
                        .test_id(id)
                        .focused(self.room.keys.focused() == Some(id))
                        .action(AxAction::Click),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.press_room(&pressed, cx);
                }));
            self.room.keys.framed(id, control)
        };
        let mut out = Vec::new();
        if let Some((_, mode)) = &self.room.own {
            let mut choices = row().child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(protected!("d2-others-may").to_string()),
            );
            for (m, id, _) in MODES {
                let text = crate::room_term::share_mode_word(m);
                choices = choices.child(button(id, &text, &text, m == *mode));
            }
            out.push(choices.into_any_element());
        }
        for (i, s) in self.room.others.iter().enumerate() {
            let name = t!("d2-debug-open-of", name = s.by.as_str());
            let id = format!("debug-watch-shared-{i}");
            out.push(
                row()
                    .child(div().flex_1().min_w_0().text_ellipsis().child(s.label()))
                    .child(button(&id, &t!("d2-debug-open"), &name, false))
                    .into_any_element(),
            );
        }
        out
    }
}
