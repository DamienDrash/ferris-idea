//! "Pair a Device…" and remote access of the window (`SPEC-0376`): the dialog that starts the
//! window's listener for its local project, shows the code or the QR symbol, the digits and the
//! rights, and Turn Remote Access Off. The same dialog shares the project with guests (`SPEC-0323`
//! v29 behaviours 107, 108), with a role in place of the rights. The decisions are in [`crate::pair_device_model`]; the
//! listener is `ferris_idea_remote::accept`.

use std::sync::Arc;
use std::time::Duration;

use ferris_idea_i18n::{Protected, protected};
use ferris_idea_remote::LiveProject;
use ferris_idea_remote::accept::{self, ACCESS_OFF, Access};
use ferris_idea_remote::local::LOCAL;
use ferris_idea_session::Right;
use ferris_idea_session::room::access::Role as GuestRole;
use gpui::{AnyElement, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use super::{WorkbenchView, c};
use crate::dialog_keys::{Control, DialogKey, DialogKeys};
use crate::pair_device_model::{
    GUEST_ROLES, PairBridge, PairModel, Step, network_address, network_warning, right_words,
    role_label, role_line, take_held_note,
};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};

/// Why the window offers no pairing for a project it does not serve itself (behaviour 1; v1.4:
/// no longer the setting SPEC-0317 v19 removed).
pub fn not_in_process() -> String {
    protected!("d2-pair-no-project").to_string()
}
/// The same for a project another machine serves.
pub fn served_elsewhere() -> String {
    protected!("d2-pair-elsewhere").to_string()
}

/// Why no device is paired while guests may come in (`SPEC-0323` behaviour 107).
fn is_shared() -> String {
    protected!("d2-pair-shared").to_string()
}

/// The test id of a guest's role in the dialog.
fn role_id(role: GuestRole) -> &'static str {
    match role {
        GuestRole::Runner | GuestRole::Admin => "pair-role-runner",
        GuestRole::Editor => "pair-role-editor",
        GuestRole::Viewer | GuestRole::Commenter => "pair-role-viewer",
    }
}

/// The open dialog.
pub(crate) struct PairDialog {
    pub model: PairModel,
    bridge: PairBridge,
    pub(super) focus: FocusHandle,
    keys: DialogKeys,
}

impl PairDialog {
    /// The step's name, its controls as they are seen, and the one the focus starts on: never one
    /// that decides (behaviour 14a).
    fn controls(&self) -> (&'static str, Vec<Control>, &'static str) {
        let button = |id: &str| Control::button(id);
        let decides = |id: &str| Control::button(id).decides(true);
        match &self.model.step {
            Step::Setup => (
                "setup",
                vec![
                    Control::check("pair-network").decides(true),
                    Control::check("pair-use-qr"),
                    button("pair-cancel"),
                    decides("pair-start"),
                ],
                "pair-network",
            ),
            Step::Waiting => {
                let copy = !self.model.qr && self.bridge.snapshot().0.is_some();
                let mut list = vec![button("pair-close")];
                if copy {
                    list.insert(0, button("pair-copy"));
                }
                ("waiting", list, "pair-close")
            }
            Step::Digits { .. } => (
                "digits",
                vec![decides("pair-match"), button("pair-mismatch")],
                "pair-mismatch",
            ),
            Step::Rights { .. } => {
                let mut list: Vec<Control> = Right::ALL
                    .into_iter()
                    .filter(|r| *r != Right::View)
                    .map(|r| Control::check(format!("pair-right-{}", r.name())).decides(true))
                    .collect();
                list.extend([decides("pair-confirm"), button("pair-rights-cancel")]);
                ("rights", list, "pair-rights-cancel")
            }
            Step::Role { .. } => {
                let mut list: Vec<Control> = GUEST_ROLES
                    .map(|r| Control::check(role_id(r)).decides(true))
                    .into();
                list.extend([decides("pair-let-in"), button("pair-role-cancel")]);
                ("role", list, "pair-role-cancel")
            }
            Step::Ended(_) => ("ended", vec![button("pair-close")], "pair-close"),
        }
    }
}

impl WorkbenchView {
    /// The project the window accepts devices for, or why there is none (behaviour 1).
    fn pairing_project(&self) -> Result<LiveProject, String> {
        match self.remote_live() {
            Some(live) if live.host() == LOCAL => Ok(live),
            Some(_) => Err(served_elsewhere()),
            None => Err(not_in_process()),
        }
    }

    /// Tools › Remote Access › Pair a Device… (behaviours 1, 3). Nothing listens yet.
    pub fn open_pair_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut model = PairModel::default();
        if let Err(why) = self.pairing_project() {
            model.step = Step::Ended(why);
        } else if let Some(on) = self.remote_access_state() {
            model.step = Step::Ended(if on.shared {
                is_shared()
            } else {
                protected!("d2-pair-already", address = on.addr.to_string()).to_string()
            });
        }
        model.network_ip = network_address();
        self.show_pair_dialog(model, PairBridge::default(), window, cx);
    }

    /// Opens the dialog at the step of `model`, for the listener that talks to `bridge`.
    pub(super) fn show_pair_dialog(
        &mut self,
        model: PairModel,
        bridge: PairBridge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A button of the Share dialog opened the one for guests.
        let keys = match model.guest {
            true => DialogKeys::after_a_press(),
            false => DialogKeys::default(),
        };
        let dialog = PairDialog {
            model,
            bridge,
            focus: cx.focus_handle(),
            keys,
        };
        // One of the two at a time (behaviour 14a).
        self.devices_dialog = None;
        window.focus(&dialog.focus, cx);
        self.pair_dialog = Some(dialog);
        cx.notify();
    }

    /// The open dialog's model (checks).
    pub fn pair_dialog_model(&self) -> Option<&PairModel> {
        self.pair_dialog.as_ref().map(|d| &d.model)
    }

    /// The dialog that lets guests in, at its set-up (`SPEC-0323` behaviour 107). Nothing listens yet.
    pub(super) fn open_guest_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut model = PairModel::for_guests();
        if let Err(why) = self.pairing_project() {
            model.step = Step::Ended(why);
        }
        model.network_ip = network_address();
        self.show_pair_dialog(model, PairBridge::default(), window, cx);
    }

    /// Closes the dialog; a question still open is declined. Remote access stays on.
    pub fn close_pair_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut guest = false;
        if let Some(mut d) = self.pair_dialog.take() {
            d.model.abandon();
            guest = d.model.guest;
        }
        self.focus_active(window, cx);
        // Back to who is here (`SPEC-0323` behaviour 107).
        if guest {
            self.open_share_dialog(window, cx);
        }
        cx.notify();
    }

    /// Remote access of this window's project, while it accepts devices (behaviour 10).
    pub fn remote_access_state(&self) -> Option<accept::AccessState> {
        let live = self.pairing_project().ok()?;
        live.with(|l| l.remote_access())
    }

    /// Tools › Remote Access › Turn Remote Access Off (behaviour 11).
    pub fn remote_access_off(&mut self, cx: &mut Context<Self>) {
        if let Ok(live) = self.pairing_project() {
            live.with(|l| l.stop_access(ACCESS_OFF));
            self.status = Some(protected!("d2-pair-access-off").to_string());
            // The sharing went with it (`SPEC-0323` behaviour 112).
            self.follow_sharing(cx);
        }
        self.tell_held_address(cx);
        cx.notify();
    }

    /// Says that a stop could not free its address, of this window or of one that has closed
    /// (behaviour 12a). As a failure it stays in the Notifications window.
    pub(super) fn tell_held_address(&mut self, cx: &mut Context<Self>) {
        if let Some(note) = take_held_note() {
            self.status = Some(note);
            cx.notify();
        }
    }

    /// Ticks or clears *Reachable from the network* (behaviour 3).
    pub fn pair_toggle_network(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut()
            && d.model.step == Step::Setup
        {
            d.model.network = !d.model.network;
        }
        cx.notify();
    }

    /// Switches between the code and the QR symbol (behaviour 5).
    pub fn pair_toggle_qr(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut()
            && d.model.step == Step::Setup
        {
            d.model.qr = !d.model.qr;
        }
        cx.notify();
    }

    /// Start Pairing: the listener starts now (behaviours 3–5).
    pub fn pair_start(&mut self, cx: &mut Context<Self>) {
        let Ok(live) = self.pairing_project() else {
            return;
        };
        let Some(d) = self.pair_dialog.as_mut() else {
            return;
        };
        let Some(addr) = d.model.bind_addr() else {
            d.model.step = Step::Ended(protected!("d2-pair-no-address").to_string());
            cx.notify();
            return;
        };
        let Some(config) = ferris_idea_core::user_config_dir() else {
            d.model.step = Step::Ended(protected!("d2-pair-no-settings").to_string());
            cx.notify();
            return;
        };
        let store = match accept::store(&config) {
            Ok(s) => s,
            Err(e) => {
                d.model.step = Step::Ended(e.to_string());
                cx.notify();
                return;
            }
        };
        let access = Access {
            addr,
            allow_network: d.model.network,
            qr: d.model.qr,
            store,
            audit_dir: config,
            console: Arc::new(d.bridge.clone()),
        };
        let started = if d.model.guest {
            live.with(|l| l.share(access)).map_err(|e| e.to_string())
        } else {
            live.with(|l| l.accept_devices(access))
                .map_err(|e| e.to_string())
        };
        match started {
            Ok(bound) => {
                d.model.listening = Some(bound);
                d.model.step = Step::Waiting;
                let sharing = d.model.guest.then(|| (d.bridge.clone(), d.model.qr));
                if let Some((bridge, qr)) = sharing {
                    self.sharing_began(bridge, qr);
                }
                self.pair_poll_loop(cx);
            }
            Err(e) => d.model.step = Step::Ended(crate::remote_words::said(&e).unwrap_or(e)),
        }
        cx.notify();
    }

    /// Whether a guest is being let in here right now.
    pub(super) fn guest_dialog_open(&self) -> bool {
        self.pair_dialog.as_ref().is_some_and(|d| d.model.guest)
    }

    /// The sharing ended while its dialog was open: a question is declined, and the dialog says so.
    pub(super) fn end_guest_dialog(&mut self) {
        if let Some(d) = self.pair_dialog.as_mut().filter(|d| d.model.guest) {
            d.model.abandon();
            d.model.step = Step::Ended(protected!("share-over").into());
        }
    }

    /// Reads the listener's questions while the dialog is open.
    pub(super) fn pair_poll_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let open = this.update(cx, |this, cx| {
                    let Some(d) = this.pair_dialog.as_mut() else {
                        return false;
                    };
                    if let Some(q) = d.bridge.take_question() {
                        d.model.ask(q);
                    }
                    if let Some(line) = d.bridge.snapshot().2 {
                        d.model.heard(&line);
                    }
                    cx.notify();
                    true
                });
                if !matches!(open, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// *They match* or *They don't match* (behaviour 6).
    pub fn pair_digits(&mut self, matched: bool, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut()
            && matches!(d.model.step, Step::Digits { .. })
        {
            d.model.answer_digits(matched);
        }
        cx.notify();
    }

    /// Ticks or clears a right (behaviour 7).
    pub fn pair_toggle_right(&mut self, r: Right, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut() {
            d.model.toggle(r);
        }
        cx.notify();
    }

    /// *Pair* or *Cancel* in the rights (behaviour 7).
    pub fn pair_rights(&mut self, pair: bool, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut()
            && matches!(d.model.step, Step::Rights { .. })
        {
            d.model.answer_rights(pair);
        }
        cx.notify();
    }

    /// Picks a guest's role; *Let In* is a press of its own (`SPEC-0323` behaviour 108).
    pub fn pair_pick_role(&mut self, role: GuestRole, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut() {
            d.model.pick_role(role);
        }
        cx.notify();
    }

    /// *Let In* or *Cancel* at the role.
    pub fn pair_let_in(&mut self, let_in: bool, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut() {
            // What the listener says from here on is about this guest.
            d.bridge.clear();
            d.model.answer_role(let_in);
        }
        cx.notify();
    }

    fn pair_key(&mut self, k: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_pair_keys(window, cx);
        let Some(d) = self.pair_dialog.as_mut() else {
            return;
        };
        let (_, controls, _) = d.controls();
        match d.keys.key(k, &controls, window, cx) {
            DialogKey::Pass => return,
            DialogKey::Taken => {}
            DialogKey::Close => self.close_pair_dialog(window, cx),
            DialogKey::Press(id) => self.pair_press(&id, window, cx),
            DialogKey::Refused(why) => self.status = Some(why.text_in_dialog()),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Follows the dialog's step with the keyboard focus (behaviour 14a).
    pub(super) fn sync_pair_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.pair_dialog.as_mut() {
            let (stage, controls, first) = d.controls();
            d.keys.sync(stage, true, &controls, first, window, cx);
        }
    }

    /// Presses the control `id` of the step shown, as a click on it does.
    fn pair_press(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "pair-network" => self.pair_toggle_network(cx),
            "pair-use-qr" => self.pair_toggle_qr(cx),
            "pair-start" => self.pair_start(cx),
            "pair-copy" => self.pair_copy(cx),
            "pair-match" => self.pair_digits(true, cx),
            "pair-mismatch" => self.pair_digits(false, cx),
            "pair-confirm" => self.pair_rights(true, cx),
            "pair-rights-cancel" => self.pair_rights(false, cx),
            "pair-cancel" | "pair-close" => self.close_pair_dialog(window, cx),
            "pair-let-in" => self.pair_let_in(true, cx),
            "pair-role-cancel" => self.pair_let_in(false, cx),
            _ => {
                if let Some(role) = GUEST_ROLES.into_iter().find(|r| role_id(*r) == id) {
                    return self.pair_pick_role(role, cx);
                }
                let right = Right::ALL
                    .into_iter()
                    .find(|r| id.strip_prefix("pair-right-") == Some(r.name()));
                if let Some(r) = right {
                    self.pair_toggle_right(r, cx);
                }
            }
        }
    }

    /// *Copy*: the short code, never the link (behaviour 5).
    fn pair_copy(&self, cx: &mut Context<Self>) {
        if let Some(code) = self
            .pair_dialog
            .as_ref()
            .and_then(|d| d.bridge.snapshot().0)
        {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(code));
        }
    }

    /// The dialog, drawn above the window (behaviours 3–8, 14).
    pub(super) fn pair_dialog_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.pair_dialog.as_ref()?;
        let m = &d.model;
        let p = Palette::current();
        let (_, controls, _) = d.controls();
        let node = |role: Role, id: &str, name: &Protected| {
            let decides = controls.iter().any(|x| x.id == id && x.decides);
            let effect = if decides { Effect::Trust } else { Effect::None };
            Semantics::new(role)
                .name(name.as_str())
                .test_id(id)
                .focused(d.keys.focused() == Some(id))
                .effects(&[effect])
                .action(AxAction::Click)
        };
        let button = |id: &'static str, label: Protected, primary: bool| {
            let control = crate::metrics::button(id, label.to_string(), primary)
                .relative()
                .semantics(node(Role::Button, id, &label))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.pair_press(id, window, cx)
                }));
            d.keys.framed(id, control)
        };
        let check = |id: String, label: Protected, on: bool, fixed: bool| {
            let pressed = id.clone();
            let control = div()
                .id(gpui::SharedString::from(id.clone()))
                .relative()
                .semantics(node(Role::CheckBox, &id, &label).checked(on))
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.tab_hover)))
                .child(format!("{} {label}", if on { "☑" } else { "☐" }))
                .when(fixed, |x| x.text_color(c(p.ui_muted)))
                .when(!fixed, |x| {
                    x.on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.pair_press(&pressed, window, cx)
                    }))
                });
            d.keys.framed(&id, control)
        };
        let title: Protected = if m.guest {
            protected!("share-title")
        } else {
            protected!("d2-pair-title")
        };
        // A line of its own that agents and VoiceOver read, too.
        let line = |id: &'static str, text: Protected, color| {
            let text = String::from(text);
            div()
                .id(id)
                .relative()
                .semantics(Semantics::new(Role::Label).name(text.clone()).test_id(id))
                .text_color(c(color))
                .child(text)
        };
        let mut body = div()
            .id("pair-dialog")
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(title.to_string())
                    .test_id("pair-dialog"),
            )
            .track_focus(&d.focus)
            .occlude()
            .capture_key_down(cx.listener(Self::pair_key))
            .w(px(560.))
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
            .children(crate::language::own_words());
        let (code, link, last) = d.bridge.snapshot();
        let mut buttons = div().flex().gap_2().pt_1().child(div().flex_1());
        match &m.step {
            Step::Setup if m.guest => {
                let ip = m.network_ip.map(|ip| ip.to_string());
                let network = match ip.as_deref() {
                    Some(ip) => protected!("share-network", address = ip),
                    None => protected!("share-network-none"),
                };
                let reach = match ip.as_deref().filter(|_| m.network) {
                    Some(ip) => protected!("share-reach-network", address = ip),
                    None => protected!("share-reach-computer"),
                };
                let color = if m.network { p.error_text } else { p.ui_text };
                body = body
                    .child(line("pair-reach", reach, color))
                    .when(self.remote_access_state().is_some(), |b| {
                        let text = protected!("share-access-goes-off");
                        b.child(line("pair-access-goes-off", text, p.ui_muted))
                    })
                    .child(check("pair-network".into(), network, m.network, false))
                    .child(check(
                        "pair-use-qr".into(),
                        protected!("share-qr"),
                        m.qr,
                        false,
                    ));
                buttons = buttons
                    .child(button("pair-cancel", protected!("share-cancel"), false))
                    .child(button("pair-start", protected!("share-start"), true));
            }
            Step::Setup => {
                let network = match m.network_ip {
                    Some(ip) => protected!("d2-pair-network-at", address = ip.to_string()),
                    None => protected!("d2-pair-network-none"),
                };
                body = body
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .child(protected!("d2-pair-local-only").to_string()),
                    )
                    .child(check("pair-network".into(), network, m.network, false))
                    .when(m.network, |b| {
                        b.child(
                            div()
                                .id("pair-network-warning")
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(network_warning())
                                        .test_id("pair-network-warning"),
                                )
                                .text_color(c(p.error_text))
                                .child(network_warning()),
                        )
                    })
                    .child(check(
                        "pair-use-qr".into(),
                        protected!("d2-pair-use-qr"),
                        m.qr,
                        false,
                    ));
                buttons = buttons
                    .child(button("pair-cancel", protected!("d2-pair-cancel"), false))
                    .child(button("pair-start", protected!("d2-pair-start"), true));
            }
            Step::Waiting => {
                let addr = m.listening.map(|a| a.to_string()).unwrap_or_default();
                if m.qr {
                    body = body.child(div().text_color(c(p.ui_muted)).child(if m.guest {
                        String::from(protected!("share-invite-qr"))
                    } else {
                        protected!("d2-pair-scan").to_string()
                    }));
                    if let Some((width, dark)) = link.as_deref().and_then(accept::qr_modules) {
                        body = body.child(qr_element(width, &dark));
                    }
                } else if let Some(code) = code {
                    body = body
                        .child(div().text_color(c(p.ui_muted)).child(if m.guest {
                            String::from(protected!("share-invite-code"))
                        } else {
                            protected!("d2-pair-enter").to_string()
                        }))
                        .child(
                            div()
                                .id("pair-code")
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(code.clone())
                                        .test_id("pair-code"),
                                )
                                .text_size(px(28.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(code.clone()),
                        );
                    buttons = buttons.child(button("pair-copy", protected!("d2-pair-copy"), false));
                }
                body = body.child(
                    div()
                        .id("pair-address")
                        .text_color(c(p.ui_muted))
                        .child(protected!("d2-pair-address", address = addr.as_str()).to_string()),
                );
                buttons = buttons.child(button("pair-close", protected!("d2-pair-close"), true));
            }
            Step::Digits {
                device,
                fingerprint,
                digits,
            } => {
                let (asks, compare): (_, Protected) = if m.guest {
                    let (name, fp) = (device.as_str(), fingerprint.as_str());
                    (
                        protected!("share-digits-ask", name = name, fingerprint = fp),
                        protected!("share-digits-compare"),
                    )
                } else {
                    (
                        protected!(
                            "d2-pair-wants",
                            device = device.as_str(),
                            fingerprint = fingerprint.as_str()
                        ),
                        protected!("d2-pair-compare"),
                    )
                };
                body = body
                    .child(line("pair-asks", asks, p.ui_text))
                    .child(div().text_color(c(p.ui_muted)).child(compare.to_string()))
                    .child(
                        div()
                            .id("pair-digits")
                            .relative()
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(digits.clone())
                                    .test_id("pair-digits"),
                            )
                            .text_size(px(28.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(digits.clone()),
                    );
                buttons = buttons
                    .child(button("pair-match", protected!("d2-pair-match"), false))
                    .child(button(
                        "pair-mismatch",
                        protected!("d2-pair-mismatch"),
                        false,
                    ));
            }
            Step::Rights { device } => {
                body = body
                    .child(protected!("d2-pair-rights-ask", device = device.as_str()).to_string());
                for r in Right::ALL {
                    body = body.child(check(
                        format!("pair-right-{}", r.name()),
                        right_words(r),
                        m.granted(r),
                        r == Right::View,
                    ));
                }
                buttons = buttons
                    .child(button("pair-confirm", protected!("d2-pair-pair"), false))
                    .child(button(
                        "pair-rights-cancel",
                        protected!("d2-pair-cancel"),
                        false,
                    ));
            }
            Step::Role { device } => {
                let name = device.as_str();
                body = body.child(line(
                    "pair-role-ask",
                    protected!("share-role-ask", name = name),
                    p.ui_text,
                ));
                for r in GUEST_ROLES {
                    let label = Protected::english(format!("{} – {}", role_label(r), role_line(r)));
                    body = body.child(check(role_id(r).into(), label, m.role == r, false));
                }
                if m.role == GuestRole::Runner {
                    let warning = protected!("share-runner-warning", name = name);
                    body = body.child(line("pair-runner-warning", warning, p.error_text));
                }
                buttons = buttons
                    .child(button(
                        "pair-let-in",
                        protected!("share-let-in-button"),
                        false,
                    ))
                    .child(button(
                        "pair-role-cancel",
                        protected!("share-cancel"),
                        false,
                    ));
            }
            Step::Ended(what) => {
                body = body.child(
                    div()
                        .id("pair-result")
                        .relative()
                        .semantics(
                            Semantics::new(Role::Label)
                                .name(what.clone())
                                .test_id("pair-result"),
                        )
                        .child(what.clone()),
                );
                buttons = buttons.child(button("pair-close", protected!("d2-pair-close"), true));
            }
        }
        if let Some(last) = last.filter(|_| matches!(m.step, Step::Waiting)) {
            body = body.child(
                div()
                    .id("pair-last")
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(last.clone())
                            .test_id("pair-last"),
                    )
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(last),
            );
        }
        Some(body.child(buttons).into_any_element())
    }
}

/// The QR symbol, drawn from its modules; its node names no link (behaviour 14).
fn qr_element(width: usize, dark: &[bool]) -> impl IntoElement {
    const MODULE: f32 = 4.;
    const QUIET: usize = 4;
    let side = (width + 2 * QUIET) as f32 * MODULE;
    let mut symbol = div()
        .id("pair-qr")
        .relative()
        .semantics(
            Semantics::new(Role::Image)
                .name(protected!("d2-pair-qr-name").to_string())
                .test_id("pair-qr"),
        )
        .w(px(side))
        .h(px(side))
        .bg(gpui::white());
    for (i, on) in dark.iter().enumerate() {
        if *on {
            let (x, y) = (i % width + QUIET, i / width + QUIET);
            symbol = symbol.child(
                div()
                    .absolute()
                    .left(px(x as f32 * MODULE))
                    .top(px(y as f32 * MODULE))
                    .w(px(MODULE))
                    .h(px(MODULE))
                    .bg(gpui::black()),
            );
        }
    }
    symbol
}
