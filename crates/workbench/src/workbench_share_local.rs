//! Sharing a project of this computer from its window (`SPEC-0323` v29 behaviours 107 to 113): what the
//! Share dialog does there, and how the window follows a sharing until it ends, whoever ends it. The
//! room and the listener are `ferris_idea_remote::share`; guests come in through the dialog of
//! [`super::pair_device`].

use ferris_idea_i18n::protected;
use ferris_idea_remote::accept::{ACCESS_OFF, AccessState};
use ferris_idea_remote::local::LOCAL;
use ferris_idea_remote::share::{ShareError, Sharing};
use ferris_idea_session::room::access::Role as GuestRole;
use gpui::{AnyElement, Context, Window, div, prelude::*};

use super::{WorkbenchView, status_widget};
use crate::pair_device_model::{PairBridge, PairModel, Step};
use crate::room_share_model::LocalShare;
use crate::semantics::{Annotated, AxAction, Role, Semantics};
use crate::tips::Tipped;

/// What the window saw of its sharing last.
#[derive(Default)]
pub(crate) struct SharingSeen {
    /// The listener's questions, and whether guests get a QR symbol; set while it is shared.
    console: Option<(PairBridge, bool)>,
    /// The guests who are here and whether somebody waits, at the last look.
    last: Option<(Vec<String>, bool)>,
}

/// The guest behind a person of the room.
fn fingerprint_of(person: &str) -> Option<&str> {
    let rest = person.strip_prefix("device:")?;
    rest.split(':').next().filter(|fp| !fp.is_empty())
}

impl WorkbenchView {
    /// Whether the window's project is one of this computer, served by the window itself.
    pub(super) fn shares_locally(&self) -> bool {
        self.remote_live().is_some_and(|l| l.host() == LOCAL)
    }

    /// The project as the Share dialog shows it; `None` for one that another machine serves.
    pub(super) fn local_share(&self) -> Option<LocalShare> {
        if !self.shares_locally() {
            return None;
        }
        let on = self.remote_access_state().filter(|a| a.shared);
        Some(LocalShare {
            at: on.map(|a| (a.addr.to_string(), a.network)),
            waiting: self.guest_waits(),
        })
    }

    fn sharing_seen(&mut self) -> Option<&mut SharingSeen> {
        Some(&mut self.remote_project.as_mut()?.room.sharing)
    }

    fn guest_waits(&self) -> bool {
        let seen = self.remote_project.as_ref().map(|r| &r.room.sharing);
        let console = seen.and_then(|s| s.console.as_ref());
        console.is_some_and(|(bridge, _)| bridge.waiting())
    }

    /// The listener is on: its questions come to `bridge` for as long as it is.
    pub(super) fn sharing_began(&mut self, bridge: PairBridge, qr: bool) {
        if let Some(seen) = self.sharing_seen() {
            seen.console = Some((bridge, qr));
        }
        self.room_ask_again();
    }

    /// Looks at the sharing: who came or went, whether somebody waits, and whether it has ended, here or
    /// by `serve --access-off` (behaviour 112).
    pub(super) fn follow_sharing(&mut self, cx: &mut Context<Self>) {
        let on = self.remote_access_state().filter(|a| a.shared);
        let waits = self.guest_waits();
        let now = on.map(|a| (a.devices, waits));
        let Some(seen) = self.sharing_seen().filter(|s| s.last != now) else {
            return;
        };
        let turned = seen.last.is_some() != now.is_some();
        let ended = turned && now.is_none();
        if ended {
            seen.console = None;
        }
        seen.last = now;
        if ended {
            self.end_guest_dialog();
            self.status = Some(protected!("share-over").into());
        }
        if turned {
            self.room_ask_again();
        }
        self.share_refresh(cx);
        cx.notify();
    }

    /// *Invite Someone…*: a new code for one more guest, or the digits of one who waits
    /// (behaviour 108).
    pub fn share_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(live), Some((bridge, qr))) = (
            self.remote_live(),
            self.sharing_seen().and_then(|s| s.console.clone()),
        ) else {
            return;
        };
        let mut model = PairModel::for_guests();
        model.qr = qr;
        model.listening = self.remote_access_state().map(|a| a.addr);
        if let Some(question) = bridge.take_question() {
            model.ask(question);
        } else {
            bridge.clear();
            let made = live.with(|l| l.sharing().map(|s| s.invite(qr)));
            model.step = match made.unwrap_or(Err(ShareError::NotShared)) {
                Ok(()) => Step::Waiting,
                Err(e) => Step::Ended(e.to_string()),
            };
        }
        self.close_share_dialog(window, cx);
        self.show_pair_dialog(model, bridge, window, cx);
        self.pair_poll_loop(cx);
    }

    /// *Stop Sharing*: ends everything at once and asks nothing (behaviour 112).
    pub fn share_stop(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.remote_live() {
            live.with(|l| l.stop_access(ACCESS_OFF));
        }
        self.follow_sharing(cx);
        self.tell_held_address(cx);
        cx.notify();
    }

    /// Gives the guest `person` the role `role`, device and room in one step (behaviour 111).
    pub(super) fn share_local_role(&mut self, person: &str, role: &str, cx: &mut Context<Self>) {
        let role = match role {
            "runner" => GuestRole::Runner,
            "editor" => GuestRole::Editor,
            _ => GuestRole::Viewer,
        };
        self.share_local_call(person, cx, move |s, fp| s.set_role(fp, role));
    }

    /// Sends the guest `person` out; a new code lets the device in again (behaviour 111).
    pub(super) fn share_local_remove(&mut self, person: &str, cx: &mut Context<Self>) {
        self.share_local_call(person, cx, |s, fp| s.dismiss(fp));
    }

    /// `change` for the guest behind `person`, in the background; then the dialog asks again.
    fn share_local_call(
        &mut self,
        person: &str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&Sharing, &str) -> Result<(), ShareError> + Send + 'static,
    ) {
        let (Some(live), Some(fp)) = (self.remote_live(), fingerprint_of(person)) else {
            return;
        };
        let fp = fp.to_owned();
        let task = cx.background_executor().spawn(async move {
            live.with(|l| l.sharing().map(|s| change(s, &fp)))
                .unwrap_or(Err(ShareError::NotShared))
        });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                this.share_failed(done.err().map(|e| e.to_string()));
                this.share_refresh(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The mark in the status bar for as long as the project is shared (behaviour 111).
    pub(super) fn sharing_widget(&self, on: &AccessState, cx: &mut Context<Self>) -> AnyElement {
        const ID: &str = "sharing-status";
        let text = String::from(if self.guest_waits() {
            protected!("share-status-waiting")
        } else {
            protected!("share-status", guests = on.devices.len())
        });
        let at = on.addr.to_string();
        div()
            .id(ID)
            .relative()
            .semantics(
                Semantics::new(Role::Button)
                    .name(text.clone())
                    .test_id(ID)
                    .action(AxAction::Click),
            )
            // A name of its own: the tooltip's mark would take the button's place in the tree.
            .tip_text(
                "sharing-status-tip",
                ferris_idea_ui::tooltip::Tip::plain(String::from(protected!(
                    "share-status-tip",
                    address = at.as_str()
                ))),
            )
            .map(status_widget)
            .on_click(cx.listener(|this, _, window, cx| this.open_share_dialog(window, cx)))
            .child(text)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::fingerprint_of;

    #[test]
    fn only_a_device_is_a_guest() {
        assert_eq!(fingerprint_of("device:ab12"), Some("ab12"));
        assert_eq!(fingerprint_of("device:ab12:eve: x"), Some("ab12"));
        for other in ["ssh:eve@10.0.0.7", "device:", "device", "owner"] {
            assert_eq!(fingerprint_of(other), None, "{other}");
        }
    }
}
