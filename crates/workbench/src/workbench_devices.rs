//! Tools › Remote Access › Devices… and the remote access item of the status bar (`SPEC-0376`
//! behaviours 10, 11): the paired devices of the list `serve --pair` shares with the window, with
//! their rights, the log and revocation. No key is ever shown.

use ferris_idea_i18n::{protected, t};
use std::path::PathBuf;

use ferris_idea_remote::accept::{self, Device};
use ferris_idea_session::Right;
use gpui::{AnyElement, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use super::{WorkbenchView, c, status_widget};
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::pair_device_model::right_line;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::Tipped;

/// Log lines shown for a device.
const LOG_LINES: usize = 20;

/// The open device list.
pub(crate) struct DevicesDialog {
    config: PathBuf,
    devices: Vec<Device>,
    /// When each device last connected, Unix time by fingerprint (behaviour 11).
    seen: std::collections::BTreeMap<String, u64>,
    /// The device whose rights or log are open.
    open: Option<String>,
    show_log: bool,
    /// A revocation waiting for its second click (asks once).
    revoking: Option<String>,
    note: Option<String>,
    pub(super) focus: FocusHandle,
    keys: DialogKeys,
}

impl DevicesDialog {
    fn reload(&mut self) {
        match accept::store(&self.config).and_then(|s| Ok((s.devices()?, s.last_seen()))) {
            Ok((d, seen)) => {
                self.devices = d;
                self.seen = seen;
            }
            Err(e) => self.note = Some(e.to_string()),
        }
    }

    /// The controls as they are seen (behaviour 14a); `access`: remote access is on.
    fn controls(&self, access: bool) -> Vec<Control> {
        let mut list = Vec::new();
        for x in &self.devices {
            let fp = &x.fingerprint;
            list.push(Control::button(format!("device-rights-{fp}")));
            list.push(Control::button(format!("device-log-{fp}")));
            if self.revoking.as_ref() == Some(fp) {
                list.push(Control::button(format!("device-keep-{fp}")));
            }
            list.push(Control::button(format!("device-revoke-{fp}")));
            if self.open.as_ref() == Some(fp) && !self.show_log {
                for r in Right::ALL.into_iter().filter(|r| *r != Right::View) {
                    // Granting is the person's; narrowing is not reserved (behaviour 13).
                    let grants = !x.rights.iter().any(|g| g == r.name());
                    let id = format!("device-right-{fp}-{}", r.name());
                    list.push(Control::check(id).decides(grants));
                }
            }
        }
        if access {
            list.push(Control::button("devices-access-off"));
        }
        list.push(Control::button("devices-close"));
        list
    }
}

impl WorkbenchView {
    /// Tools › Remote Access › Devices… (behaviour 11).
    pub fn open_devices_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = ferris_idea_core::user_config_dir() else {
            self.status = Some(protected!("devices-no-folder").to_string());
            cx.notify();
            return;
        };
        let mut d = DevicesDialog {
            config,
            devices: Vec::new(),
            seen: Default::default(),
            open: None,
            show_log: false,
            revoking: None,
            note: None,
            focus: cx.focus_handle(),
            keys: DialogKeys::default(),
        };
        d.reload();
        window.focus(&d.focus, cx);
        // One of the two at a time (behaviour 14a).
        if let Some(mut pairing) = self.pair_dialog.take() {
            pairing.model.abandon();
        }
        self.devices_dialog = Some(d);
        cx.notify();
    }

    /// The paired devices the list shows (checks): name, fingerprint and rights.
    pub fn devices_shown(&self) -> Option<Vec<(String, String, Vec<String>)>> {
        let d = self.devices_dialog.as_ref()?;
        Some(
            d.devices
                .iter()
                .map(|x| (x.name.clone(), x.fingerprint.clone(), x.rights.clone()))
                .collect(),
        )
    }

    /// The "last seen" text of a device in the list (checks; behaviour 11).
    pub fn devices_last_seen(&self, fp: &str) -> Option<String> {
        let d = self.devices_dialog.as_ref()?;
        Some(last_seen_text(d.seen.get(fp).copied(), unix_now()))
    }

    /// Closes the list.
    pub fn close_devices_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.devices_dialog = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Opens or closes a device's rights (`log`: its log instead).
    pub fn devices_open(&mut self, fp: &str, log: bool, cx: &mut Context<Self>) {
        if let Some(d) = self.devices_dialog.as_mut() {
            let same = d.open.as_deref() == Some(fp) && d.show_log == log;
            d.open = (!same).then(|| fp.to_owned());
            d.show_log = log;
            d.revoking = None;
        }
        cx.notify();
    }

    /// Ticks or clears a right of a device; a narrowing ends its sessions within a second, a
    /// widening applies at once (`SPEC-0324` behaviour 8).
    pub fn devices_toggle_right(&mut self, fp: &str, r: Right, cx: &mut Context<Self>) {
        let Some(d) = self.devices_dialog.as_mut() else {
            return;
        };
        if r == Right::View {
            return;
        }
        let Some(device) = d.devices.iter().find(|x| x.fingerprint == fp) else {
            return;
        };
        // The click means this one right; the others stay as they are in the list by now.
        let on = !device.rights.iter().any(|x| x == r.name());
        let done = accept::store(&d.config).and_then(|s| {
            s.change_rights(fp, "window", |now| {
                let mut rights = now.to_vec();
                rights.retain(|x| x != r.name());
                if on {
                    rights.push(r.name().to_owned());
                }
                Ok(rights)
            })
        });
        if let Err(e) = done {
            d.note = Some(e.to_string());
        }
        d.reload();
        cx.notify();
    }

    /// *Keep*: the question of *Revoke* is answered with no (behaviour 14a).
    pub fn devices_keep(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.devices_dialog.as_mut() {
            d.revoking = None;
        }
        cx.notify();
    }

    /// Revoke: the first click asks, the second revokes (behaviour 11, `SPEC-0321` behaviour 19).
    pub fn devices_revoke(&mut self, fp: &str, cx: &mut Context<Self>) {
        let Some(d) = self.devices_dialog.as_mut() else {
            return;
        };
        if d.revoking.as_deref() != Some(fp) {
            d.revoking = Some(fp.to_owned());
            cx.notify();
            return;
        }
        d.revoking = None;
        match accept::store(&d.config).and_then(|s| s.revoke(fp, "window")) {
            Ok(_) => d.note = Some(protected!("devices-asks-revoked").into()),
            Err(e) => d.note = Some(e.to_string()),
        }
        d.reload();
        cx.notify();
    }

    fn devices_key(&mut self, k: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_devices_keys(window, cx);
        let access = self.remote_access_state().is_some();
        let Some(d) = self.devices_dialog.as_mut() else {
            return;
        };
        let controls = d.controls(access);
        match d.keys.key(k, &controls, window, cx) {
            DialogKey::Pass => return,
            DialogKey::Taken => {}
            DialogKey::Close => self.close_devices_dialog(window, cx),
            DialogKey::Press(id) => self.devices_press(&id, window, cx),
            DialogKey::Refused(why) => self.status = Some(why.text_in_dialog()),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Follows the list with the keyboard focus: *Keep* when *Revoke* asks, back to *Revoke* when
    /// the device is kept, else *Close* (behaviour 14a).
    pub(super) fn sync_devices_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let access = self.remote_access_state().is_some();
        let Some(d) = self.devices_dialog.as_mut() else {
            return;
        };
        let controls = d.controls(access);
        let kept = d
            .keys
            .focused()
            .and_then(|f| f.strip_prefix("device-keep-"));
        let (stage, first) = match (&d.revoking, kept) {
            (Some(fp), _) => (fp.clone(), format!("device-keep-{fp}")),
            (None, Some(fp)) => (String::new(), format!("device-revoke-{fp}")),
            (None, None) => (String::new(), "devices-close".to_owned()),
        };
        let first = if controls.iter().any(|x| x.id == first) {
            first
        } else {
            "devices-close".to_owned()
        };
        let asks = d.revoking.is_some();
        d.keys.sync(&stage, asks, &controls, &first, window, cx);
    }

    /// Presses the control `id`, as a click on it does.
    fn devices_press(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if id == "devices-close" {
            self.close_devices_dialog(window, cx);
        } else if id == "devices-access-off" {
            self.remote_access_off(cx);
        } else if id.starts_with("device-keep-") {
            self.devices_keep(cx);
        } else if let Some(fp) = id.strip_prefix("device-rights-") {
            self.devices_open(fp, false, cx);
        } else if let Some(fp) = id.strip_prefix("device-log-") {
            self.devices_open(fp, true, cx);
        } else if let Some(fp) = id.strip_prefix("device-revoke-") {
            self.devices_revoke(fp, cx);
        } else if let Some((fp, name)) = id
            .strip_prefix("device-right-")
            .and_then(|rest| rest.split_once('-'))
            && let Some(r) = Right::ALL.into_iter().find(|r| r.name() == name)
        {
            self.devices_toggle_right(fp, r, cx);
        }
    }

    /// The remote access item of the status bar while the window accepts devices (behaviour 10).
    pub(super) fn remote_access_widget(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let on = self.remote_access_state()?;
        if on.shared {
            return Some(self.sharing_widget(&on, cx));
        }
        let text = t!("devices-access", n = on.devices.len());
        Some(
            div()
                .id("remote-access-status")
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(text.clone())
                        .test_id("remote-access-status")
                        .action(AxAction::Click),
                )
                .tip_text(
                    "remote-access-status",
                    ferris_idea_ui::tooltip::Tip::plain(if on.network {
                        String::from(protected!(
                            "devices-asks-reach-network",
                            address = on.addr.to_string()
                        ))
                    } else {
                        String::from(protected!(
                            "devices-asks-reach",
                            address = on.addr.to_string()
                        ))
                    }),
                )
                .map(status_widget)
                .on_click(cx.listener(|this, _, window, cx| this.open_devices_dialog(window, cx)))
                .child(
                    div()
                        .id("remote-access-status-text")
                        .relative()
                        .semantics(
                            Semantics::new(Role::Label)
                                .name(text.clone())
                                .test_id("remote-access-status-text"),
                        )
                        .child(text),
                )
                .into_any_element(),
        )
    }

    /// The device list, drawn above the window (behaviours 11, 14).
    pub(super) fn devices_dialog_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.devices_dialog.as_ref()?;
        let p = Palette::current();
        let connected = self
            .remote_access_state()
            .map(|a| a.devices)
            .unwrap_or_default();
        let has_access = self.remote_access_state().is_some();
        let controls = d.controls(has_access);
        let node = |role: Role, id: &str, name: &str| {
            let decides = controls.iter().any(|x| x.id == id && x.decides);
            let effect = if decides { Effect::Trust } else { Effect::None };
            Semantics::new(role)
                .name(name)
                .test_id(id)
                .focused(d.keys.focused() == Some(id))
                .effects(&[effect])
                .action(AxAction::Click)
        };
        let button = |id: String, label: &str, primary: bool| {
            let pressed = id.clone();
            let element = gpui::SharedString::from(id.clone());
            let control = crate::metrics::button(element, label.to_owned(), primary)
                .relative()
                .semantics(node(Role::Button, &id, label))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.devices_press(&pressed, window, cx)
                }));
            d.keys.framed(&id, control)
        };
        let mut body = div()
            .id("devices-list")
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(protected!("devices-title").to_string())
                    .test_id("devices-list"),
            )
            .track_focus(&d.focus)
            .occlude()
            .capture_key_down(cx.listener(Self::devices_key))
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
                    .child(protected!("devices-title").to_string()),
            );
        if d.devices.is_empty() {
            body = body.child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(protected!("devices-none").to_string()),
            );
        }
        for x in &d.devices {
            let fp = x.fingerprint.clone();
            let on = connected
                .iter()
                .any(|peer| peer.starts_with(&format!("device:{fp}:")));
            let summary = format!(
                "{} ({}) · {} · {} · {}",
                x.name,
                fp,
                x.rights.join(", "),
                if on {
                    protected!("devices-connected").to_string()
                } else {
                    protected!("devices-not-connected").to_string()
                },
                last_seen_text(d.seen.get(fp.as_str()).copied(), unix_now())
            );
            let asks = d.revoking.as_deref() == Some(fp.as_str());
            let revoke_label = if asks {
                String::from(protected!("devices-asks-revoke-again"))
            } else {
                String::from(protected!("devices-asks-revoke"))
            };
            body = body.child(
                div()
                    .id(gpui::SharedString::from(format!("device-row-{fp}")))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(summary.clone())
                            .test_id(format!("device-row-{fp}")),
                    )
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(summary))
                    .child(button(
                        format!("device-rights-{fp}"),
                        &protected!("devices-rights").to_string(),
                        false,
                    ))
                    .child(button(
                        format!("device-log-{fp}"),
                        &protected!("devices-log").to_string(),
                        false,
                    ))
                    .when(asks, |row| {
                        row.child(button(
                            format!("device-keep-{fp}"),
                            &String::from(protected!("devices-asks-keep")),
                            false,
                        ))
                    })
                    .child(button(format!("device-revoke-{fp}"), &revoke_label, false)),
            );
            if d.open.as_deref() != Some(fp.as_str()) {
                continue;
            }
            if d.show_log {
                for (i, line) in accept::read_log(&d.config, Some(&fp), LOG_LINES)
                    .into_iter()
                    .enumerate()
                {
                    let at = line["time"].as_u64().unwrap_or(0) / 1000;
                    let words = accept::rights_in_words(&line, &ago_text(at, unix_now()));
                    let said = words.unwrap_or_else(|| {
                        format!(
                            "{} {} {}",
                            line["method"].as_str().unwrap_or(""),
                            line["path"].as_str().unwrap_or(""),
                            line["outcome"].as_str().unwrap_or("")
                        )
                    });
                    let id = format!("device-log-line-{i}");
                    body = body.child(
                        div()
                            .id(gpui::SharedString::from(id.clone()))
                            .relative()
                            .semantics(Semantics::new(Role::Label).name(said.clone()).test_id(id))
                            .pl_3()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(said),
                    );
                }
                continue;
            }
            for r in Right::ALL {
                let granted = x.rights.iter().any(|g| g == r.name());
                let id = format!("device-right-{fp}-{}", r.name());
                let pressed = id.clone();
                let row = div()
                    .id(gpui::SharedString::from(id.clone()))
                    .relative()
                    .semantics(node(Role::CheckBox, &id, &right_line(r)).checked(granted))
                    .pl_3()
                    .rounded(px(4.))
                    .hover(|s| s.bg(c(p.tab_hover)))
                    .child(format!(
                        "{} {}",
                        if granted { "☑" } else { "☐" },
                        right_line(r)
                    ));
                let row = if r == Right::View {
                    row.text_color(c(p.ui_muted))
                } else {
                    row.on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.devices_press(&pressed, window, cx)
                    }))
                };
                body = body.child(d.keys.framed(&id, row));
            }
        }
        if let Some(note) = &d.note {
            body = body.child(div().text_color(c(p.ui_muted)).child(note.clone()));
        }
        let mut buttons = div().flex().gap_2().pt_1().child(div().flex_1());
        if has_access {
            buttons = buttons.child(button(
                "devices-access-off".into(),
                &String::from(protected!("devices-asks-off")),
                false,
            ));
        }
        buttons = buttons.child(button(
            "devices-close".into(),
            &protected!("devices-close").to_string(),
            true,
        ));
        Some(body.child(buttons).into_any_element())
    }
}

/// Seconds since the Unix epoch.
fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "last seen …" for a device whose last connection was at `seen` (Unix time), read at `now`.
pub(crate) fn last_seen_text(seen: Option<u64>, now: u64) -> String {
    seen.map_or_else(
        || protected!("devices-never").to_string(),
        |seen| protected!("devices-seen", when = ago_text(seen, now)).to_string(),
    )
}

/// How long before `now` the Unix time `then` was.
fn ago_text(then: u64, now: u64) -> String {
    let ago = now.saturating_sub(then);
    match ago {
        0..60 => protected!("devices-now").to_string(),
        60..3600 => protected!("devices-min", n = ago / 60).to_string(),
        3600..86_400 => protected!("devices-hours", n = ago / 3600).to_string(),
        86_400..172_800 => "yesterday".into(),
        _ => t!("devices-days", n = ago / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::last_seen_text;

    /// SPEC-0376 behaviour 11: the list says when a device last connected.
    #[test]
    fn last_seen_reads_as_a_time_ago() {
        assert_eq!(last_seen_text(None, 1000), "never connected");
        assert_eq!(last_seen_text(Some(1000), 1030), "last seen just now");
        assert_eq!(
            last_seen_text(Some(1000), 1000 + 5 * 60),
            "last seen 5 min ago"
        );
        assert_eq!(last_seen_text(Some(0), 3 * 3600 + 5), "last seen 3 h ago");
        assert_eq!(last_seen_text(Some(0), 90_000), "last seen yesterday");
        assert_eq!(last_seen_text(Some(0), 5 * 86_400), "last seen 5 days ago");
        // A clock that went back does not underflow.
        assert_eq!(last_seen_text(Some(2000), 1000), "last seen just now");
    }
}
