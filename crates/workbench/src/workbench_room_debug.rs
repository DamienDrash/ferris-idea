//! Debugging together in the window (`SPEC-0323` v21 and v22, behaviours 95 and 96): the owner's choice
//! what others may do with their debug session, and the sessions others share, listed in the
//! Debug tool window and opened there. The session itself is in [`crate::room_debug`].

use ferris_idea_i18n::t;
use std::time::Duration;

use gpui::{Context, Window};
use serde_json::{Value, json};

use super::WorkbenchView;
use crate::room_debug::{SharedDebug, news, watch};

/// How long the host may take for a list or a change of the mode.
const LIMIT: Duration = Duration::from_secs(10);

impl WorkbenchView {
    /// `room.debug`: another member changed what others may do with their debug session.
    pub(super) fn room_debug_event(&mut self, params: &Value, cx: &mut Context<Self>) {
        let own = self.room_view().map(|v| v.own().to_owned());
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        if own.is_none() || params["client"].as_str() == own.as_deref() {
            return;
        }
        if let Some(note) = news(&mut r.room.debugs, params) {
            self.status = Some(note);
        }
        self.room_debug_show(cx);
        cx.notify();
    }

    /// Asks which sessions others share, after the window learned the room's state.
    pub(super) fn room_debug_load(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.remote_project.as_ref().map(|r| r.live.clone()) else {
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { live.host_call("dap.list", json!({}), LIMIT) });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = task.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(r) = this.remote_project.as_mut() {
                    r.room.debugs = answer["sessions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(SharedDebug::from_json)
                        .collect();
                }
                this.room_debug_show(cx);
            });
        })
        .detach();
    }

    /// Hands the Debug tool window what the room shares.
    pub(super) fn room_debug_show(&mut self, cx: &mut Context<Self>) {
        let in_room = self.room_view().is_some();
        let Some(r) = self.remote_project.as_ref() else {
            return;
        };
        let mut list = if in_room {
            r.room.debugs.clone()
        } else {
            Vec::new()
        };
        // The owner's "watch and control" counts only for a role that runs programs.
        let may_run = self.may_run_in_room();
        for s in &mut list {
            s.control &= may_run;
        }
        if let Some(v) = &self.debug_view {
            v.update(cx, |v, cx| v.set_room(in_room, list, cx));
        }
    }

    /// The owner's choice `off`, `read` or `control` for the session in the Debug tool window.
    pub(super) fn room_debug_share(
        &mut self,
        session: String,
        mode: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.remote_project.as_ref().map(|r| r.live.clone()) else {
            return;
        };
        let params = json!({ "session": session, "mode": mode });
        let task = cx
            .background_executor()
            .spawn(async move { live.host_call("dap.share", params, LIMIT) });
        cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(_) => {
                        if let Some(v) = &this.debug_view {
                            v.update(cx, |v, cx| v.set_shared_mode(&session, mode, cx));
                        }
                    }
                    Err(e) => {
                        this.status = Some(t!("d2-debug-cannot-share", why = e.message.as_str()))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens another member's session in the Debug tool window. A session of this window that
    /// still goes is never ended for it.
    pub(super) fn room_debug_watch(
        &mut self,
        shared: SharedDebug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((live, stand_in)) = self
            .remote_project
            .as_ref()
            .map(|r| (r.live.clone(), r.stand_in.clone()))
        else {
            return;
        };
        let view = self.ensure_debug_view(window, cx);
        if view.read(cx).own_session_goes() {
            self.status = Some(t!("d2-debug-stop-own"));
            cx.notify();
            return;
        }
        let title = shared.title();
        let task = cx
            .background_executor()
            .spawn(async move { watch(&live, &shared, &stand_in) });
        cx.spawn(async move |this, cx| {
            let watched = task.await;
            let _ = this.update(cx, |this, cx| {
                match watched {
                    Ok(c) => {
                        // A session started meanwhile stays; dropping the controller ends watching.
                        if !view.read(cx).own_session_goes() {
                            view.update(cx, |v, cx| v.show_shared(&title, c, cx));
                        }
                    }
                    Err(e) => {
                        this.status = Some(t!("d2-debug-cannot-watch", why = e.message.as_str()))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
