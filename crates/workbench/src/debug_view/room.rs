//! The room's part of the Debug tool window (`SPEC-0323` v21 and v22, behaviours 95 and 96): who may watch
//! or steer the session shown, and the sessions others share.

use gpui::{Context, div, prelude::*, px};

use super::{DebugState, DebugView, DebugViewEvent};
use crate::debug_model::{Command, Controller};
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
}

/// The choices of the owner: mode, control, text.
const MODES: [(&str, &str, &str); 3] = [
    ("off", "debug-share-off", "Off"),
    ("read", "debug-share-read", "Watch"),
    ("control", "debug-share-control", "Watch and control"),
];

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
        self.console = format!("Watching {title}\n");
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
        let mut out = Vec::new();
        if let Some((session, mode)) = &self.room.own {
            let mut choices = row().child(
                div()
                    .text_color(c(p.ui_muted))
                    .child("Others in the room may"),
            );
            for (m, id, text) in MODES {
                let session = session.clone();
                choices = choices.child(
                    crate::metrics::button(id, text, m == *mode)
                        .relative()
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(text)
                                .test_id(id)
                                .action(AxAction::Click),
                        )
                        .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                            cx.emit(DebugViewEvent::Share(session.clone(), m));
                        })),
                );
            }
            out.push(choices.into_any_element());
        }
        for (i, s) in self.room.others.iter().enumerate() {
            let shared = s.clone();
            let name = format!("Open the debug session of {}", s.by);
            out.push(
                row()
                    .child(div().flex_1().min_w_0().text_ellipsis().child(s.label()))
                    .child(
                        crate::metrics::button(("debug-watch-shared", i), "Open", false)
                            .relative()
                            .semantics(
                                Semantics::new(Role::Button)
                                    .name(name)
                                    .test_id(format!("debug-watch-shared-{i}"))
                                    .action(AxAction::Click),
                            )
                            .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(DebugViewEvent::WatchShared(shared.clone()));
                            })),
                    )
                    .into_any_element(),
            );
        }
        out
    }
}
