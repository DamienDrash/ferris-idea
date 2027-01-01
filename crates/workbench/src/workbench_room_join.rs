//! Joining a project room by link from the window (`SPEC-0323` v7 behaviours 44–52): the Join
//! dialog (paste, see the host before connecting, check its key against the user's own
//! `known_hosts`, join), the path agents take through `room_join_link`, and the full link the
//! Share dialog makes for a project opened over SSH. The decisions are in
//! [`crate::room_join_model`]; this module reads `known_hosts`, connects and draws. The link's
//! secret lives only in the open dialog and in the one `room.join` call.

use ferris_idea_i18n::{protected, t};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferris_idea_remote::known_hosts::{self, KnownHostsLookup};
use ferris_idea_remote::{
    HostKeyCheck, HostSpec, LiveProject, PairedRoomLink, ProjectLink, RemoteError, RoomLink,
    SshTarget, Timing, paired,
};
use gpui::{
    AnyElement, App, Context, FocusHandle, Global, KeyDownEvent, Window, div, prelude::*, px,
};
use serde_json::{Value, json};

use super::remote_project::{open_link, open_live_window, recent_file, recovery_dir, state_dir};
use super::{WorkbenchView, c};
use crate::palette::Palette;
use crate::room_join_model::{JoinFailure, JoinLink, JoinModel};
use crate::room_share_model::ShareModel;
use crate::semantics::{Annotated, AxAction, Role, Semantics};

/// How long `room.join` may take.
const JOIN_LIMIT: Duration = Duration::from_secs(30);

/// Where the host keys the user trusts are read (behaviour 49). The product reads them the way
/// `ssh` does; tests name their own files and never read `~/.ssh`. Without it the window reads
/// no host keys: the Share dialog keeps the short link and joining by link is refused.
#[derive(Clone, Debug)]
pub enum HostKeySource {
    /// The `known_hosts` files `ssh -G` names for the host.
    System,
    /// These files only.
    Files(Vec<PathBuf>),
}

impl Global for HostKeySource {}

/// Connects a link's project instead of SSH (tests: an in-process backend). Gets the link and
/// the extra `ssh` arguments the connection would use.
pub type JoinOpen =
    Arc<dyn Fn(&RoomLink, &[String]) -> Result<Box<dyn ProjectLink>, RemoteError> + Send + Sync>;

/// The connector of [`JoinOpen`] when set (tests).
#[derive(Clone)]
pub struct JoinOpener(pub JoinOpen);

impl Global for JoinOpener {}

/// The open Join dialog.
pub(crate) struct JoinDialog {
    /// What it shows; the pasted link lives only here.
    pub model: JoinModel,
    pub(super) focus: FocusHandle,
}

/// What the Share dialog knows of its host to make a full link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkOrigin {
    /// An SSH host and the fingerprint of its trusted key (behaviour 44).
    Ssh {
        host: String,
        port: u16,
        fingerprint: String,
    },
    /// The key this device pinned for the paired host (behaviour 93).
    Paired([u8; 32]),
}

impl LinkOrigin {
    /// Makes the link the dialog shows lead to this host.
    pub(super) fn lead(&self, model: &mut ShareModel, folder: &str) -> bool {
        match self {
            Self::Ssh {
                host,
                port,
                fingerprint,
            } => model.lead_to(host, *port, folder, fingerprint),
            Self::Paired(key) => model.lead_to_paired(key, folder),
        }
    }
}

/// Unix seconds now.
fn unix_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The label of a link's host as a remote project: `host`, or `host:port` off port 22.
pub fn link_label(link: &RoomLink) -> String {
    if link.port == 22 {
        link.host.clone()
    } else {
        format!("{}:{}", link.host, link.port)
    }
}

/// Where the keys of `host` and `port` are looked up, or `None` without a source.
fn lookup(
    source: Option<&HostKeySource>,
    host: &str,
    port: Option<u16>,
    extra: &[String],
) -> Option<KnownHostsLookup> {
    match source? {
        HostKeySource::System => Some(known_hosts::system_lookup(host, port, extra)),
        HostKeySource::Files(files) => {
            Some(known_hosts::files_lookup(host, port.unwrap_or(22), files))
        }
    }
}

/// The host key check of a link (behaviour 49); `None` without a source of host keys.
pub fn check_link(
    source: Option<&HostKeySource>,
    link: &RoomLink,
    extra: &[String],
) -> Option<HostKeyCheck> {
    let l = lookup(source, &link.host, Some(link.port), extra)?;
    Some(known_hosts::check(
        &known_hosts::known_keys(&l),
        &link.fingerprint,
    ))
}

/// What a project of `label` (as the window opened it) gives a link: the host `ssh` reaches,
/// its port and the preferred trusted key (behaviour 44), or the pinned key of a paired host
/// (behaviour 93); `None` for any other host, or without such a key.
fn origin_of(source: Option<&HostKeySource>, label: &str, extra: &[String]) -> Option<LinkOrigin> {
    let spec = HostSpec::parse(label).ok()?;
    if let HostSpec::Paired { address } = &spec {
        return Some(LinkOrigin::Paired(paired::pinned_key(address).ok()??));
    }
    if !spec.is_ssh() {
        return None;
    }
    let target = SshTarget::parse(label, extra);
    let host = target
        .host
        .rsplit_once('@')
        .map_or(target.host.as_str(), |(_, h)| h)
        .to_owned();
    let l = lookup(source, &host, target.port, extra)?;
    let keys = known_hosts::known_keys(&l);
    let key = known_hosts::preferred(&keys)?;
    ferris_idea_remote::room_link::valid_host(&l.hostname).then(|| LinkOrigin::Ssh {
        host: l.hostname.clone(),
        port: l.port,
        fingerprint: key.fingerprint.clone(),
    })
}

/// What connecting to a link's host needs from the window; used in the background.
struct Connector {
    source: Option<HostKeySource>,
    opener: Option<JoinOpen>,
    base: Option<PathBuf>,
    backend_dir: String,
    extra: Vec<String>,
}

/// A link's project, its host's label, and whether it was opened for the link.
type Reached = Result<(LiveProject, String, bool), JoinFailure>;

impl Connector {
    /// The project of a link to an SSH host whose key matches (behaviours 49 and 50).
    fn ssh(&self, link: &RoomLink) -> Reached {
        let key_type = match check_link(self.source.as_ref(), link, &self.extra) {
            Some(HostKeyCheck::Matches { key_type }) => key_type,
            Some(HostKeyCheck::Different { .. }) => return Err(JoinFailure::WrongHostKey),
            Some(HostKeyCheck::Unknown) => return Err(JoinFailure::UnknownHostKey),
            None => {
                return Err(JoinFailure::NoKnownHosts);
            }
        };
        let label = link_label(link);
        if let Some(live) = ferris_idea_remote::live::find(&label, &link.folder) {
            return Ok((live, label, false));
        }
        let mut extra = self.extra.clone();
        extra.push("-o".into());
        extra.push(format!(
            "HostKeyAlgorithms={}",
            known_hosts::host_key_algorithms(&key_type)
        ));
        let project = match &self.opener {
            Some(open) => open(link, &extra).map_err(|e| JoinFailure::from_remote(&e))?,
            None => self.open(HostSpec::Ssh(label.clone()), &link.folder, &extra)?,
        };
        Ok((LiveProject::start(project, Timing::default()), label, true))
    }

    /// The project of a link to a paired host, over the path that pins its key (behaviour 92).
    fn paired(&self, link: &PairedRoomLink) -> Reached {
        let address = paired::path_to(&link.key)
            .map_err(|e| JoinFailure::Other(e.to_string()))?
            .ok_or(JoinFailure::NotPaired)?;
        let spec = HostSpec::Paired { address };
        let label = spec.label();
        if let Some(live) = ferris_idea_remote::live::find(&label, &link.folder) {
            return Ok((live, label, false));
        }
        let project = self.open(spec, &link.folder, &[])?;
        Ok((LiveProject::start(project, Timing::default()), label, true))
    }

    fn open(
        &self,
        spec: HostSpec,
        folder: &str,
        extra: &[String],
    ) -> Result<Box<dyn ProjectLink>, JoinFailure> {
        let recovery = self
            .base
            .as_deref()
            .map(recovery_dir)
            .ok_or(JoinFailure::NoSettingsFolder)?;
        let opts = ferris_idea_remote::ServeOptions {
            backend_dir: self.backend_dir.clone(),
            ..ferris_idea_remote::ServeOptions::default()
        };
        open_link(spec, folder, opts, recovery, extra).map_err(|e| JoinFailure::from_remote(&e))
    }
}

impl WorkbenchView {
    /// The Join dialog's model while it is open (window tests).
    pub fn join_model(&self) -> Option<&JoinModel> {
        self.room_join.as_ref().map(|d| &d.model)
    }

    /// File › Join Project by Link… (behaviour 48), in any project window.
    pub fn open_join_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.room_join.is_none() {
            self.room_join = Some(JoinDialog {
                model: JoinModel::default(),
                focus: cx.focus_handle(),
            });
        }
        if let Some(d) = &self.room_join {
            window.focus(&d.focus, cx);
        }
        cx.notify();
    }

    /// Cancel and Escape: the link is forgotten (behaviour 47).
    pub fn close_join_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.room_join = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Paste: the link from the clipboard, read and checked (behaviours 46 and 49).
    pub fn join_paste(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else {
            return;
        };
        let Some(d) = self.room_join.as_mut() else {
            return;
        };
        if d.model.paste(&text, unix_s()) {
            self.join_check(cx);
        }
        cx.notify();
    }

    /// Clear: forgets the link.
    pub fn join_clear(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.room_join.as_mut() {
            d.model.clear();
        }
        cx.notify();
    }

    /// Check Again: looks up the host key in `known_hosts`, or the paired host, once more
    /// (behaviours 49 and 91).
    pub fn join_check(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self
            .room_join
            .as_mut()
            .and_then(|d| d.model.link().cloned())
        else {
            return;
        };
        if let Some(d) = self.room_join.as_mut() {
            d.model.busy = true;
        }
        let asked = link.clone();
        let link = match link {
            JoinLink::Ssh(link) => link,
            JoinLink::Paired(link) => return self.join_find_path(link, cx),
        };
        let source = cx.try_global::<HostKeySource>().cloned();
        let extra = self.remote_extra.clone();
        let task = cx
            .background_executor()
            .spawn(async move { check_link(source.as_ref(), &link, &extra) });
        cx.spawn(async move |this, cx| {
            let check = task.await;
            let _ = this.update(cx, |this, cx| {
                // An answer about a link that was replaced meanwhile says nothing of the new one.
                let Some(d) = this
                    .room_join
                    .as_mut()
                    .filter(|d| d.model.link() == Some(&asked))
                else {
                    return;
                };
                d.model.busy = false;
                match check {
                    Some(check) => d.model.set_check(check),
                    None => d.model.fail(JoinFailure::NoKnownHosts, unix_s()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether this device is paired with the host of `link` (behaviour 91); nothing connects.
    fn join_find_path(&mut self, link: PairedRoomLink, cx: &mut Context<Self>) {
        let key = link.key.clone();
        let asked = JoinLink::Paired(link);
        let task = cx
            .background_executor()
            .spawn(async move { paired::path_to(&key) });
        cx.spawn(async move |this, cx| {
            let path = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(d) = this
                    .room_join
                    .as_mut()
                    .filter(|d| d.model.link() == Some(&asked))
                else {
                    return;
                };
                d.model.busy = false;
                match path {
                    Ok(path) => d.model.set_path(path),
                    Err(e) => d.model.fail(JoinFailure::Other(e.to_string()), unix_s()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Join (behaviour 50): only after the host key matched.
    pub fn join_go(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.room_join.as_mut() else {
            return;
        };
        if !d.model.can_join() {
            return;
        }
        let Some(link) = d.model.link().cloned() else {
            return;
        };
        d.model.busy = true;
        d.model.quiet();
        let asked = link.role().to_owned();
        cx.notify();
        self.join_link_then(
            link,
            move |this, result, cx| {
                match result {
                    Ok(answer) => {
                        this.status = Some(joined_line(&answer, &asked));
                        this.room_join = None;
                    }
                    Err(f) => {
                        if let Some(d) = this.room_join.as_mut() {
                            d.model.fail(f, unix_s());
                        }
                    }
                }
                cx.notify();
            },
            cx,
        );
    }

    /// Joins the room of `link` (behaviours 49–51 and 92): checks the host key again and connects
    /// with the host key algorithms narrowed to the matching key, or finds the paired path again
    /// and connects over it; calls `room.join` before a window opens,
    /// and opens the remote project window only when the room admitted the session. `done` gets
    /// the room's answer with `joined` (a status line without the secret), or the failure.
    pub fn join_link_then(
        &mut self,
        link: JoinLink,
        done: impl FnOnce(&mut Self, Result<Value, JoinFailure>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if let Some(end) = link.expires()
            && end <= unix_s()
        {
            done(self, Err(JoinFailure::Expired(end)), cx);
            return;
        }
        let by = Connector {
            source: cx.try_global::<HostKeySource>().cloned(),
            opener: cx.try_global::<JoinOpener>().map(|o| o.0.clone()),
            base: state_dir(cx),
            backend_dir: self.remote_backend_dir.clone(),
            extra: self.remote_extra.clone(),
        };
        let task = cx.background_executor().spawn(async move {
            let (live, label, fresh) = match &link {
                JoinLink::Ssh(link) => by.ssh(link)?,
                JoinLink::Paired(link) => by.paired(link)?,
            };
            let end = |live: &LiveProject| {
                if fresh {
                    let live = live.clone();
                    std::thread::spawn(move || {
                        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
                    });
                }
            };
            let answer =
                match live.host_call("room.join", json!({ "link": link.text() }), JOIN_LIMIT) {
                    Ok(a) => a,
                    Err(e) => {
                        end(&live);
                        return Err(JoinFailure::from_join(&e));
                    }
                };
            if answer["id"].as_str() != Some(link.room()) {
                let _ = live.host_call("room.leave", json!({}), JOIN_LIMIT);
                end(&live);
                return Err(JoinFailure::OtherRoom);
            }
            Ok((live, answer, link, label))
        });
        cx.spawn(async move |this, cx| {
            let joined = task.await;
            let _ = this.update(cx, |this, cx| match joined {
                Ok((live, mut answer, link, label)) => {
                    if let Some(base) = state_dir(cx) {
                        let _ = ferris_idea_remote::remember_remote(
                            &recent_file(&base),
                            &label,
                            link.folder(),
                        );
                    }
                    let role = answer["role"].as_str().unwrap_or(link.role()).to_owned();
                    let shown = open_live_window(live.clone(), cx);
                    let less = if role == link.role() {
                        String::new()
                    } else {
                        // not-shown: part of the answer for agents; the window words its own
                        format!(", not as {} as the link says", link.role())
                    };
                    answer["joined"] = json!(format!(
                        "Joined the room of {} on {label} as {role}{less}",
                        link.folder()
                    ));
                    answer["host"] = json!(label);
                    answer["folder"] = json!(link.folder());
                    match shown {
                        Ok(_) => done(this, Ok(answer), cx),
                        Err(e) => done(this, Err(JoinFailure::CannotOpen(e.to_string())), cx),
                    }
                }
                Err(f) => done(this, Err(f), cx),
            });
        })
        .detach();
    }

    /// Joins by `link` for an agent in the front window (`room_join_link`, behaviour 52); `done`
    /// gets the room's answer or the failure's text.
    pub fn join_room_by_link_in_front(
        link: String,
        done: impl FnOnce(Result<Value, String>, &mut App) + 'static,
        cx: &mut App,
    ) {
        let now = unix_s();
        let link = match JoinLink::parse(&link, now) {
            Ok(l) => l,
            Err(ferris_idea_remote::LinkError::Expired(end)) => {
                done(
                    Err(ferris_idea_i18n::in_english(|| {
                        JoinFailure::Expired(end).text("", 0, now)
                    })),
                    cx,
                );
                return;
            }
            Err(e) => {
                done(Err(e.to_string()), cx);
                return;
            }
        };
        let Some(bench) = crate::project_windows::workbenches(cx).into_iter().next() else {
            // not-shown: the answer for an agent
            done(Err("no project window is open".into()), cx);
            return;
        };
        let named = link.clone();
        bench.update(cx, |b, cx| {
            b.join_link_then(
                link,
                move |_, r, cx| {
                    let said = |f| ferris_idea_i18n::in_english(|| named.explain(&f, unix_s()));
                    done(r.map_err(said), cx)
                },
                cx,
            )
        });
    }

    /// Works out in the background what a link of this window's project carries of its host,
    /// for the Share dialog (behaviour 44).
    pub(super) fn share_find_origin(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.remote_project.as_ref() else {
            return;
        };
        // A paired host needs none: its key is pinned in this device's own list (behaviour 93).
        let source = cx.try_global::<HostKeySource>().cloned();
        let label = r.live.host();
        let extra = self.remote_extra.clone();
        let task = cx
            .background_executor()
            .spawn(async move { origin_of(source.as_ref(), &label, &extra) });
        cx.spawn(async move |this, cx| {
            let origin = task.await;
            let _ = this.update(cx, |this, cx| {
                let folder = this
                    .remote_project
                    .as_ref()
                    .map(|r| r.live.folder())
                    .unwrap_or_default();
                if let Some(d) = this
                    .remote_project
                    .as_mut()
                    .and_then(|r| r.room.share.as_mut())
                {
                    d.origin = origin.clone();
                    if let Some(o) = origin {
                        o.lead(&mut d.model, &folder);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn join_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.key == "escape" {
            self.close_join_dialog(window, cx);
            cx.stop_propagation();
        } else if k.key == "v" && (k.modifiers.platform || k.modifiers.control) {
            self.join_paste(cx);
            cx.stop_propagation();
        } else if k.key == "enter" {
            self.join_go(cx);
            cx.stop_propagation();
        }
    }

    /// The dialog itself, drawn above the window (behaviours 48–51).
    pub(super) fn join_dialog_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.room_join.as_ref()?;
        let m = &d.model;
        let p = Palette::current();
        let now = unix_s();
        let button = |id: &'static str, label: String, primary: bool| {
            crate::metrics::button(id, label.clone(), primary)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click),
                )
        };
        let mut body = div()
            .id("room-join-dialog")
            .track_focus(&d.focus)
            .occlude()
            .capture_key_down(cx.listener(Self::join_key))
            .w(px(620.))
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
                    .child(t!("d2-join-title")),
            );
        if m.link().is_none() {
            body = body.child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(protected!("d2-join-paste-hint").to_string()),
            );
        }
        for (label, value) in m.rows(now) {
            body = body.child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .w(px(80.))
                            .text_color(c(p.ui_muted))
                            .child(crate::room_join_model::row_word(label)),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("room-join-row-{label}")))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(value),
                    ),
            );
        }
        if let Some((line, good)) = m.check_line() {
            body = body.child(
                div()
                    .id("room-join-check-line")
                    .text_color(c(if good { p.success_text } else { p.error_text }))
                    .child(line),
            );
        }
        if let Some(e) = m.error()
            && m.check_line().is_none_or(|(l, _)| l != e)
        {
            body = body.child(
                div()
                    .id("room-join-error")
                    .text_color(c(p.error_text))
                    .child(e),
            );
        }
        for step in m.steps() {
            body = body.child(div().text_xs().font_family("JetBrains Mono").child(step));
        }
        if m.link().is_some() {
            for note in m.notes() {
                body = body.child(div().text_xs().text_color(c(p.ui_muted)).child(note));
            }
        }
        let mut buttons = div().flex().gap_2().child(
            button("room-join-paste", t!("d2-join-paste"), m.link().is_none())
                .on_click(cx.listener(|this, _, _, cx| this.join_paste(cx))),
        );
        if m.link().is_some() {
            buttons = buttons.child(
                button("room-join-clear", t!("d2-join-clear"), false)
                    .on_click(cx.listener(|this, _, _, cx| this.join_clear(cx))),
            );
            if !m.can_join() && !m.busy {
                buttons = buttons.child(
                    button("room-join-check", t!("d2-join-check-again"), false)
                        .on_click(cx.listener(|this, _, _, cx| this.join_check(cx))),
                );
            }
        }
        buttons = buttons.child(div().flex_1());
        if m.busy {
            buttons = buttons.child(div().text_color(c(p.ui_muted)).child(t!("d2-join-working")));
        }
        if m.can_join() {
            buttons = buttons.child(
                button("room-join-go", t!("d2-join-join"), true)
                    .on_click(cx.listener(|this, _, _, cx| this.join_go(cx))),
            );
        }
        buttons = buttons.child(
            button("room-join-cancel", t!("d2-join-cancel"), false)
                .on_click(cx.listener(|this, _, window, cx| this.close_join_dialog(window, cx))),
        );
        Some(body.child(buttons).into_any_element())
    }
}

/// The status line after joining, from the room's answer; `asked` is the role the link named. The
/// answer itself stays in English for agents.
fn joined_line(answer: &Value, asked: &str) -> String {
    // not-shown-from: fields of the room's answer
    let field = |name: &str| answer[name].as_str();
    let (Some(folder), Some(host), Some(role)) = (
        field("folder"),
        field("host"),
        field("role").or(Some(asked)),
    ) else {
        return t!("d2-join-joined");
    };
    // not-shown-to-here
    let less = if role == asked {
        String::new()
    } else {
        protected!(
            "d2-join-not-as-link",
            role = crate::room_share_model::role_word(asked)
        )
        .to_string()
    };
    t!(
        "d2-join-done",
        folder = folder,
        host = host,
        role = crate::room_share_model::role_word(role),
        less = less
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_carry_the_port_off_22() {
        let fp = "SHA256:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU";
        let short = format!("ferris-idea://room/ab#{}", "0".repeat(64));
        let l = RoomLink::compose(&short, "h.test", 22, "/p", fp, "viewer", None).unwrap();
        assert_eq!(link_label(&l), "h.test");
        let l = RoomLink::compose(&short, "h.test", 2222, "/p", fp, "viewer", None).unwrap();
        assert_eq!(link_label(&l), "h.test:2222");
        assert_eq!(check_link(None, &l, &[]), None, "no source, no check");
    }
}
