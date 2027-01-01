//! Sharing the project room from a remote project's window (`SPEC-0323` v6 behaviours 37–43):
//! the Share dialog (start the room, make an expiring link and copy it on a click, revoke links,
//! remove people), the Share button in the main toolbar and the room widget in the status bar.
//! The decisions are in [`crate::room_share_model`]; this module asks the backend, feeds the
//! model and draws what it says. The link's secret lives only in the open dialog.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferris_idea_i18n::{Protected, protected, t};
use ferris_idea_remote::ConnState;

use ferris_idea_session::{ErrorCode, RpcError};
use gpui::{
    AnyElement, ClipboardItem, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px,
};
use serde_json::{Value, json};

use super::{WorkbenchView, c, status_widget};
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::palette::Palette;
use crate::room_share_model::{
    Connection, Lifetime, PERSON_ROLES, ShareModel, ShareRole, Widget, remaining, role_button,
    role_word,
};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::Tipped;

/// How long one call of the dialog may take.
const SHARE_LIMIT: Duration = Duration::from_secs(10);

/// The open Share dialog.
pub(crate) struct ShareDialog {
    /// What it shows; the link made last lives only here.
    pub model: ShareModel,
    pub(super) focus: FocusHandle,
    keys: DialogKeys,
    /// A call is under way; buttons wait.
    busy: bool,
    /// What a link carries of the host, once worked out (`SPEC-0323` v7 behaviour 44).
    pub(super) origin: Option<super::room_join::LinkOrigin>,
}

/// Unix milliseconds now.
fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The connection as the room widget names it.
pub(super) fn connection_of(state: &ConnState) -> Connection {
    match state {
        ConnState::Connected { .. } => Connection::Connected,
        ConnState::Reconnecting { .. } => Connection::Reconnecting,
        ConnState::Disconnected { .. } | ConnState::Closed => Connection::Offline,
    }
}

fn reason(e: &RpcError) -> String {
    e.message.clone()
}

fn role_id(role: ShareRole) -> &'static str {
    match role {
        ShareRole::Viewer => "room-share-role-viewer",
        ShareRole::Editor => "room-share-role-editor",
    }
}

fn life_id(life: Lifetime) -> &'static str {
    match life {
        Lifetime::Hour => "room-share-life-hour",
        Lifetime::Day => "room-share-life-day",
        Lifetime::Week => "room-share-life-week",
        Lifetime::Month => "room-share-life-month",
    }
}

/// The controls as they are seen, for the keyboard (`SPEC-0323` v28 behaviour 105).
fn controls(m: &ShareModel) -> Vec<Control> {
    let mut ids: Vec<String> = Vec::new();
    let mut raises = std::collections::BTreeSet::new();
    let room = m.room_name().is_some();
    match m.local.as_ref().map(|l| l.at.is_some()) {
        // A project of this computer (v29 behaviour 107).
        Some(true) => ids.extend(["room-share-invite", "room-share-stop"].map(str::to_owned)),
        Some(false) => ids.push("room-share-project".into()),
        None if m.known() && !room => ids.push("room-share-start".into()),
        None => {}
    }
    if m.offers_links() {
        ids.extend(ShareRole::ALL.map(|r| role_id(r).to_owned()));
        ids.extend(Lifetime::ALL.map(|l| life_id(l).to_owned()));
        ids.push("room-share-create".into());
        ids.extend(m.fresh().map(|_| "room-share-copy".to_owned()));
        let links = m.links().iter();
        ids.extend(links.map(|l| format!("room-share-revoke-{}", l.id)));
    }
    for person in m.people().iter().filter(|_| room) {
        let Some(id) = person.id.as_deref() else {
            continue;
        };
        let key = m.row_key(id);
        if person.role_changes() {
            for (role, _) in PERSON_ROLES {
                let press = format!("room-share-person-{role}-{key}");
                if m.raises(id, role) {
                    raises.insert(press.clone());
                }
                ids.push(press);
            }
        }
        if person.removable && m.confirming() == Some(id) {
            ids.push(format!("room-share-remove-yes-{key}"));
            ids.push(format!("room-share-remove-keep-{key}"));
        } else if person.removable {
            ids.push(format!("room-share-remove-{key}"));
        }
        if person.role_changes() && m.asking_runner() == Some(id) {
            raises.insert(format!("room-share-runner-yes-{key}"));
            ids.push(format!("room-share-runner-yes-{key}"));
            ids.push(format!("room-share-runner-no-{key}"));
        }
    }
    if room {
        ids.push("room-share-history".into());
    }
    ids.push("room-share-close".into());
    // On this computer more rights are the person's to give (v29 behaviour 111); agents have the calls
    // of a host's room.
    let reserved = |id: &String| m.local.is_some() && raises.contains(id);
    ids.into_iter()
        .map(|id| {
            let decides = reserved(&id);
            Control::button(id).decides(decides)
        })
        .collect()
}

impl WorkbenchView {
    /// The Share dialog's model while it is open (window tests).
    pub fn share_model(&self) -> Option<&ShareModel> {
        Some(&self.remote_project.as_ref()?.room.share.as_ref()?.model)
    }

    /// File › Share Project…, the Share button and the room widget (behaviour 37).
    pub fn open_share_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A guest is being let in: that dialog stays, or its question would be declined.
        if self.guest_dialog_open() {
            return;
        }
        let local = self.local_share();
        let Some(r) = self.remote_project.as_mut() else {
            // A window without a backend, so without a project to share (behaviour 37).
            self.status = Some(protected!("share-needs-project").into());
            cx.notify();
            return;
        };
        let own = r
            .live
            .try_with(|l| l.session_ref().info.client.clone())
            .unwrap_or_default();
        let opened = r.room.share.is_none();
        if opened {
            let mut model = ShareModel::new(&own);
            model.local = local.clone();
            r.room.share = Some(ShareDialog {
                model,
                focus: cx.focus_handle(),
                keys: DialogKeys::default(),
                busy: false,
                origin: None,
            });
        }
        if opened {
            if let Some(d) = &r.room.share {
                window.focus(&d.focus, cx);
            }
            if local.is_none() {
                self.share_find_origin(cx);
            }
        }
        self.share_refresh(cx);
        cx.notify();
    }

    /// Closes the dialog and forgets the link shown in it (behaviour 39).
    pub fn close_share_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(r) = self.remote_project.as_mut() {
            r.room.share = None;
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    fn share_mut(&mut self) -> Option<&mut ShareDialog> {
        self.remote_project.as_mut()?.room.share.as_mut()
    }

    /// Shows why the last change failed; `None` after one that worked.
    pub(super) fn share_failed(&mut self, why: Option<String>) {
        if let Some(d) = self.share_mut() {
            d.model.error = why;
        }
    }

    /// Calls `method` on the backend in the background, then `then` with the answer while the
    /// dialog is still open.
    fn share_call(
        &mut self,
        method: &'static str,
        params: Value,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Result<Value, RpcError>, &mut Context<Self>) + 'static,
    ) {
        let Some(r) = self.remote_project.as_ref() else {
            return;
        };
        let live = r.live.clone();
        if let Some(d) = self.share_mut() {
            d.busy = true;
        }
        let task = cx
            .background_executor()
            .spawn(async move { live.host_call(method, params, SHARE_LIMIT) });
        cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(d) = this.share_mut() else {
                    return;
                };
                d.busy = false;
                then(this, answer, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks for the room's state, and for an admin its links (behaviour 37).
    pub(super) fn share_refresh(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.remote_project.as_ref() else {
            return;
        };
        if r.room.share.is_none() {
            return;
        }
        let live = r.live.clone();
        // The window's own backend has a room only while it is shared.
        if self.local_share().is_some_and(|l| l.at.is_none()) {
            if let Some(d) = self.share_mut() {
                d.model.set_no_room();
            }
            return;
        }
        let task = cx.background_executor().spawn(async move {
            let own = live.try_with(|l| l.session_ref().info.client.clone());
            let status = live.host_call("room.status", json!({}), SHARE_LIMIT);
            let admin = status.as_ref().is_ok_and(|s| {
                s["participants"].as_array().is_some_and(|list| {
                    list.iter().any(|p| {
                        own.as_deref().is_some_and(|o| p["client"] == o) && p["role"] == "admin"
                    })
                })
            });
            let links = admin.then(|| live.host_call("room.links", json!({}), SHARE_LIMIT));
            (own, status, links)
        });
        cx.spawn(async move |this, cx| {
            let (own, status, links) = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(d) = this.share_mut() else {
                    return;
                };
                let m = &mut d.model;
                if let Some(own) = own {
                    m.set_own(&own);
                }
                match status {
                    Ok(s) => {
                        m.set_status(&s);
                    }
                    Err(e) if e.code == ErrorCode::NotFound => m.set_no_room(),
                    Err(e) => m.error = Some(reason(&e)),
                }
                match links {
                    Some(Ok(l)) => m.set_links(&l, unix_ms()),
                    Some(Err(e)) => m.error = Some(reason(&e)),
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Start Room (behaviour 38).
    pub fn share_start_room(&mut self, cx: &mut Context<Self>) {
        let name = self
            .remote_project
            .as_ref()
            .map(|r| {
                r.live
                    .folder()
                    .rsplit(['/', '\\'])
                    .find(|s| !s.is_empty())
                    .unwrap_or("project")
                    .to_owned()
            })
            .unwrap_or_else(|| "project".into());
        self.share_call(
            "room.create",
            json!({ "name": name }),
            cx,
            |this, answer, cx| {
                match answer {
                    Ok(_) => {
                        if let Some(d) = this.share_mut() {
                            d.model.error = None;
                        }
                        this.room_ask_again();
                    }
                    Err(e) => {
                        if let Some(d) = this.share_mut() {
                            d.model.error = Some(reason(&e));
                        }
                    }
                }
                this.share_refresh(cx);
            },
        );
    }

    /// The role chosen for the next link.
    pub fn share_choose_role(&mut self, role: ShareRole, cx: &mut Context<Self>) {
        if let Some(d) = self.share_mut() {
            d.model.choice_role = role;
        }
        cx.notify();
    }

    /// The lifetime chosen for the next link.
    pub fn share_choose_lifetime(&mut self, life: Lifetime, cx: &mut Context<Self>) {
        if let Some(d) = self.share_mut() {
            d.model.choice_life = life;
        }
        cx.notify();
    }

    /// Create Link (behaviour 39): shown once, never copied by itself.
    pub fn share_create_link(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.share_mut() else {
            return;
        };
        if d.busy || !d.model.is_admin() {
            return;
        }
        let params = d.model.share_params();
        let folder = self
            .remote_project
            .as_ref()
            .map(|r| r.live.folder())
            .unwrap_or_default();
        self.share_call("room.share", params, cx, move |this, answer, cx| {
            if let Some(d) = this.share_mut() {
                match answer {
                    Ok(a) => {
                        d.model.set_fresh(&a);
                        // A link that leads to its host (v7 behaviour 44).
                        if let Some(o) = d.origin.clone() {
                            o.lead(&mut d.model, &folder);
                        }
                        d.model.error = None;
                    }
                    Err(e) => d.model.error = Some(reason(&e)),
                }
            }
            this.share_refresh(cx);
        });
    }

    /// Copy: the only way the link reaches the clipboard (behaviour 39).
    pub fn share_copy(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self
            .share_mut()
            .and_then(|d| d.model.fresh().map(|f| f.link.clone()))
        else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        if let Some(d) = self.share_mut() {
            d.model.note = Some(protected!("d2-room-copied").to_string());
        }
        cx.notify();
    }

    /// Revoke at a link in force (behaviour 40).
    pub fn share_revoke(&mut self, id: String, cx: &mut Context<Self>) {
        self.share_call(
            "room.revoke_link",
            json!({ "id": id }),
            cx,
            |this, answer, cx| {
                if let (Err(e), Some(d)) = (answer, this.share_mut()) {
                    d.model.error = Some(reason(&e));
                }
                this.share_refresh(cx);
            },
        );
    }

    /// The first click on Remove: the row asks (behaviour 41).
    pub fn share_ask_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(d) = self.share_mut() {
            d.model.ask_remove(id);
        }
        cx.notify();
    }

    /// Keep in the row.
    pub fn share_keep(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.share_mut() {
            d.model.keep();
        }
        cx.notify();
    }

    /// Remove in the row: the person leaves and cannot come back through a link.
    pub fn share_confirm_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(person) = self.share_mut().and_then(|d| d.model.confirm_remove(id)) else {
            return;
        };
        if self.shares_locally() {
            return self.share_local_remove(&person, cx);
        }
        self.share_call(
            "room.remove",
            json!({ "person": person }),
            cx,
            |this, answer, cx| {
                if let (Err(e), Some(d)) = (answer, this.share_mut()) {
                    d.model.error = Some(reason(&e));
                }
                this.share_refresh(cx);
            },
        );
    }

    /// A click on a role at a person (`SPEC-0323` v23 behaviour 97); Runner asks first.
    pub fn share_choose_person_role(
        &mut self,
        id: &str,
        role: &'static str,
        cx: &mut Context<Self>,
    ) {
        if self
            .share_mut()
            .is_some_and(|d| d.model.choose_person_role(id, role))
        {
            self.share_set_role(id, role, cx);
        }
        cx.notify();
    }

    /// Make Runner under the person's row.
    pub fn share_confirm_runner(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(person) = self.share_mut().and_then(|d| d.model.confirm_runner(id)) {
            self.share_set_role(&person, "runner", cx);
        }
        cx.notify();
    }

    /// Asks the host, which decides; the dialog then shows the role the host says.
    fn share_set_role(&mut self, person: &str, role: &'static str, cx: &mut Context<Self>) {
        if self.shares_locally() {
            return self.share_local_role(person, role, cx);
        }
        self.share_call(
            "room.set_role",
            json!({ "person": person, "role": role }),
            cx,
            |this, answer, cx| {
                if let Some(d) = this.share_mut() {
                    d.model.error = answer.err().map(|e| reason(&e));
                }
                this.share_refresh(cx);
            },
        );
    }

    fn share_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_share_keys(window, cx);
        let Some(d) = self.share_mut() else {
            return;
        };
        let controls = controls(&d.model);
        match d.keys.key(event, &controls, window, cx) {
            DialogKey::Pass => return,
            DialogKey::Taken => {}
            DialogKey::Refused(why) => self.status = Some(why.text_in_dialog()),
            DialogKey::Close => self.close_share_dialog(window, cx),
            DialogKey::Press(id) => self.share_press(&id, window, cx),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Follows the dialog with the keyboard focus (v28 behaviour 105): the refusing answer when a
    /// question opens, back to the control that asked when it is refused, else *Close*.
    pub(super) fn sync_share_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.share_model().is_none() {
            return;
        }
        let local = self.local_share();
        let Some(d) = self.share_mut() else {
            return;
        };
        d.model.local = local;
        let m = &d.model;
        let all = controls(m);
        let back = d.keys.focused().and_then(|f| {
            let removal = f.strip_prefix("room-share-remove-keep-");
            let runner = f.strip_prefix("room-share-runner-no-");
            removal
                .map(|k| format!("room-share-remove-{k}"))
                .or(runner.map(|k| format!("room-share-person-runner-{k}")))
        });
        let (stage, first) = match (
            m.confirming().map(|i| m.row_key(i)),
            m.asking_runner().map(|i| m.row_key(i)),
        ) {
            (Some(k), _) => (format!("remove {k}"), format!("room-share-remove-keep-{k}")), // not-shown: a key of the controls, no text
            (None, Some(k)) => (format!("runner {k}"), format!("room-share-runner-no-{k}")), // not-shown: a key of the controls, no text
            (None, None) => (String::new(), back.unwrap_or_default()),
        };
        let asks = !stage.is_empty();
        let first = match all.iter().any(|x| x.id == first) {
            true => first,
            false => "room-share-close".to_owned(),
        };
        d.keys.sync(&stage, asks, &all, &first, window, cx);
    }

    /// Presses the control `id`: what a click on it and a key do.
    fn share_press(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rest) = id.strip_prefix("room-share-") else {
            return;
        };
        match rest {
            "start" => return self.share_start_room(cx),
            "project" => {
                self.close_share_dialog(window, cx);
                return self.open_guest_dialog(window, cx);
            }
            "invite" => return self.share_invite(window, cx),
            "stop" => return self.share_stop(cx),
            "create" => return self.share_create_link(cx),
            "copy" => return self.share_copy(cx),
            "history" => return self.open_room_history(window, cx),
            "close" => return self.close_share_dialog(window, cx),
            _ => {}
        }
        if let Some(role) = ShareRole::ALL.into_iter().find(|r| role_id(*r) == id) {
            return self.share_choose_role(role, cx);
        }
        if let Some(life) = Lifetime::ALL.into_iter().find(|l| life_id(*l) == id) {
            return self.share_choose_lifetime(life, cx);
        }
        if let Some(link) = rest.strip_prefix("revoke-") {
            return self.share_revoke(link.to_owned(), cx);
        }
        if rest.starts_with("remove-keep-") || rest.starts_with("runner-no-") {
            return self.share_keep(cx);
        }
        let person = |key: &str| self.share_model()?.person_at(key);
        if let Some(who) = rest.strip_prefix("remove-yes-").and_then(person) {
            self.share_confirm_remove(&who, cx);
        } else if let Some(who) = rest.strip_prefix("remove-").and_then(person) {
            self.share_ask_remove(&who, cx);
        } else if let Some(who) = rest.strip_prefix("runner-yes-").and_then(person) {
            self.share_confirm_runner(&who, cx);
        } else if let Some((role, who)) = PERSON_ROLES.into_iter().find_map(|(role, _)| {
            let key = rest.strip_prefix("person-")?.strip_prefix(role)?;
            Some((role, person(key.strip_prefix('-')?)?))
        }) {
            self.share_choose_person_role(&who, role, cx);
        }
    }

    /// The Share button at the left of the avatars, on every remote project (behaviour 37).
    pub(super) fn share_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.remote_project.as_ref()?;
        let p = Palette::current();
        Some(
            div()
                .id("room-share-button")
                .h(px(22.))
                .px(px(7.))
                .mr(px(4.))
                .rounded(px(4.))
                .flex()
                .items_center()
                .text_size(px(12.))
                .hover(|s| s.bg(c(p.toolbar_hover)))
                .children(crate::title_bar::control())
                .tip_text(
                    "room-share-button",
                    ferris_idea_ui::tooltip::Tip::plain(t!("frame-share-tip")),
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_share_dialog(window, cx)))
                .child(t!("frame-share"))
                .into_any_element(),
        )
    }

    /// The room widget of the status bar (behaviour 43).
    pub(super) fn room_widget(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let r = self.remote_project.as_ref()?;
        let view = r.room.view.as_ref()?;
        let w = Widget::of(view, connection_of(&r.live.state()));
        let p = Palette::current();
        let dot = match w.connection {
            Connection::Connected => p.success_text,
            Connection::Reconnecting => p.accent,
            Connection::Offline => p.error_text,
        };
        Some(
            div()
                .id("room-state-widget")
                .tip_text(
                    "room-state-widget",
                    ferris_idea_ui::tooltip::Tip {
                        title: w.title.clone(),
                        shortcut: String::new(),
                        details: w.lines.clone(),
                    },
                )
                .map(status_widget)
                .on_click(cx.listener(|this, _, window, cx| this.open_share_dialog(window, cx)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(7.)).rounded_full().bg(c(dot)))
                        .child(w.text),
                )
                .into_any_element(),
        )
    }

    /// The dialog itself, drawn above the window (behaviours 37–42).
    pub(super) fn share_dialog_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let r = self.remote_project.as_ref()?;
        let d = r.room.share.as_ref()?;
        let m = &d.model;
        let p = Palette::current();
        let now = unix_ms();
        let host = r.live.host();
        let title: Protected = match m.local {
            Some(_) => protected!("share-of", project = r.live.folder().as_str()),
            None => protected!(
                "d2-room-share-of",
                project = r.live.folder().as_str(),
                host = host.as_str()
            ),
        };
        let decide: Vec<String> = (controls(m).into_iter())
            .filter(|x| x.decides)
            .map(|x| x.id)
            .collect();
        // Drawn with its frame of the focus; a click and a key press the same.
        let button = |id: &str, label: Protected, primary: bool| {
            let pressed = id.to_owned();
            let element = gpui::SharedString::from(id.to_owned());
            let control = crate::metrics::button(element, label.to_string(), primary)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label.as_str())
                        .test_id(id)
                        .focused(d.keys.focused() == Some(id))
                        .effects(&[match decide.iter().any(|x| x == id) {
                            true => Effect::Trust,
                            false => Effect::None,
                        }])
                        .action(AxAction::Click),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.share_press(&pressed, window, cx)
                }));
            d.keys.framed(id, control)
        };
        let mut body = div()
            .id("room-share-dialog")
            .track_focus(&d.focus)
            .occlude()
            .capture_key_down(cx.listener(Self::share_key))
            .w(px(600.))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .bg(c(p.island))
            .border_1()
            .border_color(c(p.separator))
            .rounded(px(8.))
            .shadow_lg()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title.to_string()),
            )
            .children(crate::language::own_words())
            .child(
                div()
                    .id("room-share-summary")
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(m.summary())
                            .test_id("room-share-summary"),
                    )
                    .text_color(c(p.ui_muted))
                    .child(m.summary()),
            )
            .when_some(m.error.clone(), |el, e| {
                el.child(
                    div()
                        .id("room-share-error")
                        .text_color(c(p.error_text))
                        .child(e),
                )
            });
        if let Some(local) = &m.local {
            let line = |id: &'static str, text: Protected, color| {
                let text = String::from(text);
                div()
                    .id(id)
                    .relative()
                    .semantics(Semantics::new(Role::Label).name(text.clone()).test_id(id))
                    .text_color(c(color))
                    .child(text)
            };
            body = body
                .child(line(
                    "room-share-guest-can",
                    protected!("share-guest-can"),
                    p.ui_text,
                ))
                .child(line(
                    "room-share-saves",
                    protected!("share-saves"),
                    p.ui_muted,
                ));
            let mut row = div().flex().gap_2();
            if local.at.is_none() {
                row = row.child(button(
                    "room-share-project",
                    protected!("share-this-project"),
                    true,
                ));
            } else {
                let invite = match local.waiting {
                    true => protected!("share-compare"),
                    false => protected!("share-invite"),
                };
                row = row
                    .child(button("room-share-invite", invite, true))
                    .child(button("room-share-stop", protected!("share-stop"), false));
            }
            if local.waiting {
                let text = protected!("share-waiting");
                body = body.child(line("room-share-waiting", text, p.ui_text));
            }
            body = body.child(row);
        } else if m.known() && m.room_name().is_none() {
            body = body.child(div().flex().child(button(
                "room-share-start",
                protected!("d2-room-start"),
                true,
            )));
        }
        if m.offers_links() {
            let mut roles = div().flex().items_center().gap_1().child(
                div()
                    .w(px(70.))
                    .text_color(c(p.ui_muted))
                    .child(protected!("d2-room-role").to_string()),
            );
            for role in ShareRole::ALL {
                let on = m.choice_role == role;
                roles = roles.child(button(role_id(role), role.label(), on));
            }
            let mut lives = div().flex().items_center().gap_1().child(
                div()
                    .w(px(70.))
                    .text_color(c(p.ui_muted))
                    .child(protected!("d2-room-works-for").to_string()),
            );
            for life in Lifetime::ALL {
                let on = m.choice_life == life;
                lives = lives.child(button(life_id(life), life.label(), on));
            }
            body = body
                .child(
                    div()
                        .mt_1()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(protected!("d2-room-new-link").to_string()),
                )
                .child(roles)
                .child(lives)
                .child(div().flex().child(button(
                    "room-share-create",
                    protected!("d2-room-create-link"),
                    m.fresh().is_none(),
                )));
            if let Some(f) = m.fresh() {
                body = body
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                crate::metrics::field_frame()
                                    .id("room-share-link")
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_xs()
                                    .child(f.link.clone()),
                            )
                            .child(button("room-share-copy", protected!("d2-room-copy"), true)),
                    )
                    .child(
                        div().text_xs().text_color(c(p.ui_muted)).child(
                            protected!(
                                "d2-room-link-fresh",
                                role = role_word(&f.role),
                                ends = remaining(f.expires, now),
                                host = host.as_str()
                            )
                            .to_string(),
                        ),
                    );
            }
            if let Some(note) = &m.note {
                body = body.child(
                    div()
                        .id("room-share-note")
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(note.clone()),
                );
            }
            body = body.child(
                div()
                    .mt_1()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(protected!("d2-room-links-in-force").to_string()),
            );
            if m.links().is_empty() {
                body = body.child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(protected!("d2-room-no-link").to_string()),
                );
            }
            for l in m.links() {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(format!(
                            "{} · {}",
                            l.role,
                            remaining(l.expires, now)
                        )))
                        .child(button(
                            &format!("room-share-revoke-{}", l.id),
                            protected!("d2-room-revoke"),
                            false,
                        )),
                );
            }
        }
        if m.room_name().is_some() {
            body = body.child(
                div()
                    .mt_1()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(protected!("d2-room-people").to_string()),
            );
            if m.local.is_some() && m.people().iter().all(|x| x.you) {
                body = body.child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(protected!("share-empty").to_string()),
                );
            }
            for person in m.people() {
                let mut row = div().flex().items_center().gap_2().h(px(26.)).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(person.name.clone())
                        .child(
                            div()
                                .ml_2()
                                .text_color(c(p.ui_muted))
                                .text_xs()
                                .child(person.detail()),
                        )
                        .flex()
                        .items_center(),
                );
                let key = person.id.as_deref().map(|i| m.row_key(i));
                let key = key.unwrap_or_default();
                if person.role_changes() {
                    for (role, _) in PERSON_ROLES {
                        let id = format!("room-share-person-{role}-{key}");
                        row = row.child(button(&id, role_button(role), person.role == role));
                    }
                }
                let asked = |id: Option<&str>| id.is_some() && id == person.id.as_deref();
                let asks_remove = person.removable && asked(m.confirming());
                if person.removable && !asks_remove {
                    let id = format!("room-share-remove-{key}");
                    row = row.child(button(&id, protected!("d2-room-remove"), false));
                }
                body = body.child(row);
                // The question has a line of its own, as Runner's: the name stays in view.
                if asks_remove {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().flex_1().min_w_0().text_color(c(p.error_text)).child(
                                    protected!("d2-room-remove-ask", name = person.name.as_str())
                                        .to_string(),
                                ),
                            )
                            .child(button(
                                &format!("room-share-remove-yes-{key}"),
                                protected!("d2-room-remove"),
                                false,
                            ))
                            .child(button(
                                &format!("room-share-remove-keep-{key}"),
                                protected!("d2-room-keep"),
                                true,
                            )),
                    );
                }
                if person.role_changes() && asked(m.asking_runner()) {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("room-share-runner-warning")
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(c(p.error_text))
                                    .child(match m.local {
                                        Some(_) => protected!(
                                            "share-runner-warning",
                                            name = person.name.as_str()
                                        )
                                        .to_string(),
                                        None => protected!(
                                            "d2-room-runner-warning",
                                            name = person.name.as_str(),
                                            host = host.as_str()
                                        )
                                        .to_string(),
                                    }),
                            )
                            .child(button(
                                &format!("room-share-runner-yes-{key}"),
                                protected!("d2-room-make-runner"),
                                false,
                            ))
                            .child(button(
                                &format!("room-share-runner-no-{key}"),
                                protected!("d2-room-cancel"),
                                true,
                            )),
                    );
                }
            }
        }
        // The room's history, reachable from the room widget's dialog (v9 behaviour 61).
        let history = m.room_name().is_some();
        let history =
            history.then(|| button("room-share-history", protected!("d2-room-history"), false));
        let close = button("room-share-close", protected!("d2-room-close"), false);
        body = body.child(
            div()
                .flex()
                .children(history)
                .child(div().flex_1())
                .child(close),
        );
        Some(body.into_any_element())
    }
}
