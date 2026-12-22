//! "Pair a Device…" and remote access of the window (`SPEC-0376`): the dialog that starts the
//! window's listener for its local project, shows the code or the QR symbol, the digits and the
//! rights, and Turn Remote Access Off. The decisions are in [`crate::pair_device_model`]; the
//! listener is `ferris_idea_remote::accept`.

use std::sync::Arc;
use std::time::Duration;

use ferris_idea_remote::LiveProject;
use ferris_idea_remote::accept::{self, ACCESS_OFF, Access};
use ferris_idea_remote::local::LOCAL;
use ferris_idea_session::Right;
use gpui::{AnyElement, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use super::{WorkbenchView, c};
use crate::pair_device_model::{
    NETWORK_WARNING, PairBridge, PairModel, Step, network_address, right_line, take_held_note,
};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Role, Semantics};

/// Why the window offers no pairing for a project it does not serve itself (behaviour 1; v1.4:
/// no longer the setting SPEC-0317 v19 removed).
pub const NOT_IN_PROCESS: &str = "This window has no project of this computer to pair a device \
     with; open the folder with File › Open.";
/// The same for a project another machine serves.
pub const SERVED_ELSEWHERE: &str =
    "This project is served by another machine; pair with that machine.";

/// The open dialog.
pub(crate) struct PairDialog {
    pub model: PairModel,
    bridge: PairBridge,
    focus: FocusHandle,
}

impl WorkbenchView {
    /// The project the window accepts devices for, or why there is none (behaviour 1).
    fn pairing_project(&self) -> Result<LiveProject, &'static str> {
        match self.remote_live() {
            Some(live) if live.host() == LOCAL => Ok(live),
            Some(_) => Err(SERVED_ELSEWHERE),
            None => Err(NOT_IN_PROCESS),
        }
    }

    /// Tools › Remote Access › Pair a Device… (behaviours 1, 3). Nothing listens yet.
    pub fn open_pair_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut model = PairModel::default();
        if let Err(why) = self.pairing_project() {
            model.step = Step::Ended(why.into());
        } else if let Some(on) = self.remote_access_state() {
            model.step = Step::Ended(format!(
                "This project already accepts devices on {}. Turn remote access off to start \
                 again.",
                on.addr
            ));
        }
        model.network_ip = network_address();
        let dialog = PairDialog {
            model,
            bridge: PairBridge::default(),
            focus: cx.focus_handle(),
        };
        window.focus(&dialog.focus);
        self.pair_dialog = Some(dialog);
        cx.notify();
    }

    /// The open dialog's model (checks).
    pub fn pair_dialog_model(&self) -> Option<&PairModel> {
        self.pair_dialog.as_ref().map(|d| &d.model)
    }

    /// Closes the dialog; a question still open is declined. Remote access stays on.
    pub fn close_pair_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut d) = self.pair_dialog.take() {
            d.model.abandon();
        }
        self.focus_active(window, cx);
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
            self.status = Some("Remote access is off; device sessions were closed.".into());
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
            d.model.step = Step::Ended("This machine has no network address to offer.".into());
            cx.notify();
            return;
        };
        let Some(config) = ferris_idea_core::user_config_dir() else {
            d.model.step = Step::Ended("There is no settings folder for the device list.".into());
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
        match live.with(|l| l.accept_devices(access)) {
            Ok(bound) => {
                d.model.listening = Some(bound);
                d.model.step = Step::Waiting;
                self.pair_poll_loop(cx);
            }
            Err(e) => d.model.step = Step::Ended(e.to_string()),
        }
        cx.notify();
    }

    /// Reads the listener's questions while the dialog is open.
    fn pair_poll_loop(&self, cx: &mut Context<Self>) {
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

    fn pair_key(&mut self, k: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if k.keystroke.key == "escape" {
            self.close_pair_dialog(window, cx);
            cx.stop_propagation();
        }
    }

    /// The dialog, drawn above the window (behaviours 3–8, 14).
    pub(super) fn pair_dialog_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let d = self.pair_dialog.as_ref()?;
        let m = &d.model;
        let p = Palette::current();
        let button = |id: &'static str, label: &'static str, primary: bool| {
            crate::metrics::button(id, label, primary)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click),
                )
        };
        let check = |id: String, label: String, on: bool| {
            div()
                .id(gpui::SharedString::from(id.clone()))
                .relative()
                .semantics(
                    Semantics::new(Role::CheckBox)
                        .name(label.clone())
                        .checked(on)
                        .test_id(id)
                        .action(AxAction::Click),
                )
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.tab_hover)))
                .child(format!("{} {label}", if on { "☑" } else { "☐" }))
        };
        let mut body = div()
            .id("pair-dialog")
            .relative()
            .semantics(
                Semantics::new(Role::Dialog)
                    .name("Pair a Device")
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
                    .child("Pair a Device"),
            );
        let (code, link, last) = d.bridge.snapshot();
        let mut buttons = div().flex().gap_2().pt_1().child(div().flex_1());
        match &m.step {
            Step::Setup => {
                let network = match m.network_ip {
                    Some(ip) => format!("Reachable from the network ({ip})"),
                    None => "Reachable from the network (no network address)".into(),
                };
                body = body
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .child("Only this machine (127.0.0.1) can reach the listener unless you allow the network."),
                    )
                    .child(
                        check("pair-network".into(), network, m.network).on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, _, cx| this.pair_toggle_network(cx),
                        )),
                    )
                    .when(m.network, |b| {
                        b.child(
                            div()
                                .id("pair-network-warning")
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(NETWORK_WARNING)
                                        .test_id("pair-network-warning"),
                                )
                                .text_color(c(p.error_text))
                                .child(NETWORK_WARNING),
                        )
                    })
                    .child(
                        check("pair-use-qr".into(), "Show a QR code instead of the short code".into(), m.qr)
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.pair_toggle_qr(cx)
                            })),
                    );
                buttons = buttons
                    .child(button("pair-cancel", "Cancel", false).on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, window, cx| this.close_pair_dialog(window, cx),
                    )))
                    .child(button("pair-start", "Start Pairing", true).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.pair_start(cx)),
                    ));
            }
            Step::Waiting => {
                let addr = m.listening.map(|a| a.to_string()).unwrap_or_default();
                if m.qr {
                    body =
                        body.child(div().text_color(c(p.ui_muted)).child(
                            "Scan this code on the device within 5 minutes; it works once.",
                        ));
                    if let Some((width, dark)) = link.as_deref().and_then(accept::qr_modules) {
                        body = body.child(qr_element(width, &dark));
                    }
                } else if let Some(code) = code {
                    body = body
                        .child(
                            div().text_color(c(p.ui_muted)).child(
                                "On the device, enter this address and code within 5 minutes:",
                            ),
                        )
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
                    let copied = code.clone();
                    buttons = buttons.child(button("pair-copy", "Copy", false).on_click(
                        cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()))
                        }),
                    ));
                }
                body = body.child(
                    div()
                        .id("pair-address")
                        .text_color(c(p.ui_muted))
                        .child(format!("Address: {addr}")),
                );
                buttons = buttons.child(button("pair-close", "Close", true).on_click(cx.listener(
                    |this, _: &gpui::ClickEvent, window, cx| this.close_pair_dialog(window, cx),
                )));
            }
            Step::Digits {
                device,
                fingerprint,
                digits,
            } => {
                body = body
                    .child(format!("Device “{device}” ({fingerprint}) wants to pair."))
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .child("Check that the device shows the same six digits:"),
                    )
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
                    .child(button("pair-mismatch", "They don't match", false).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.pair_digits(false, cx)
                        }),
                    ))
                    .child(button("pair-match", "They match", true).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.pair_digits(true, cx)),
                    ));
            }
            Step::Rights { device } => {
                body = body.child(format!("What may “{device}” do in this project?"));
                for r in Right::ALL {
                    let row = check(
                        format!("pair-right-{}", r.name()),
                        right_line(r).to_owned(),
                        m.granted(r),
                    );
                    body = body.child(if r == Right::View {
                        row.text_color(c(p.ui_muted))
                    } else {
                        row.on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            this.pair_toggle_right(r, cx)
                        }))
                    });
                }
                buttons = buttons
                    .child(button("pair-rights-cancel", "Cancel", false).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.pair_rights(false, cx)
                        }),
                    ))
                    .child(button("pair-confirm", "Pair", true).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.pair_rights(true, cx)),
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
                buttons = buttons.child(button("pair-close", "Close", true).on_click(cx.listener(
                    |this, _: &gpui::ClickEvent, window, cx| this.close_pair_dialog(window, cx),
                )));
            }
        }
        if let Some(last) = last.filter(|_| matches!(m.step, Step::Waiting)) {
            body = body.child(div().text_xs().text_color(c(p.ui_dim)).child(last));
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
                .name("Pairing QR code")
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
