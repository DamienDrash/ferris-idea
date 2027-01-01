//! The warning before a connector plugin first connects to a host (`SPEC-0314` behaviour 7):
//! plugin, author, target, status and that Ferris IDEA does not review its code, with "Cancel"
//! (selected) and "Allow and connect".

use ferris_idea_i18n::protected;
use gpui::{Context, EventEmitter, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Reserved, Role, Semantics};
use crate::workbench_view::c;

/// What the warning asks the workbench to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginNetworkDialogEvent {
    /// Store a grant for the user and connect.
    Allow,
    /// Do not connect.
    Cancel,
}

/// The warning dialog.
pub struct PluginNetworkDialog {
    warning: ferris_idea_plugins::NetworkWarning,
    allow_selected: bool,
    focus: FocusHandle,
}

impl EventEmitter<PluginNetworkDialogEvent> for PluginNetworkDialog {}

impl PluginNetworkDialog {
    /// The warning `warning`; Cancel is selected.
    pub fn new(warning: ferris_idea_plugins::NetworkWarning, cx: &mut Context<Self>) -> Self {
        Self {
            warning,
            allow_selected: false,
            focus: cx.focus_handle(),
        }
    }

    /// Focus handle of the dialog.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// What it shows (checks).
    pub fn warning(&self) -> &ferris_idea_plugins::NetworkWarning {
        &self.warning
    }

    /// Whether "Allow and connect" is selected (Cancel otherwise).
    pub fn allow_selected(&self) -> bool {
        self.allow_selected
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        // The person decides whether the plugin may connect: a key of the UI driver or of another
        // program neither chooses nor confirms (SPEC-0319 behaviours 35 and 56e).
        if matches!(key, "left" | "right" | "tab" | "enter") && crate::semantics::key_of_a_program()
        {
            cx.stop_propagation();
            return;
        }
        match key {
            "left" | "right" | "tab" => self.allow_selected = !self.allow_selected,
            "enter" => cx.emit(if self.allow_selected {
                PluginNetworkDialogEvent::Allow
            } else {
                PluginNetworkDialogEvent::Cancel
            }),
            "escape" => cx.emit(PluginNetworkDialogEvent::Cancel),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for PluginNetworkDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let w = &self.warning;
        let choice = |id: &'static str, name: String, on: bool| {
            Semantics::new(Role::Button)
                .name(name)
                .test_id(id)
                .action(AxAction::Click)
                .focused(on)
                .reserved(Reserved::Decision)
        };
        div()
            .id("plugin-network-dialog")
            .relative()
            .semantics(crate::semantics::for_the_person(
                "plugin-network-dialog",
                w.title.clone(),
                Reserved::Decision,
            ))
            .track_focus(&self.focus)
            .occlude()
            .on_key_down(cx.listener(Self::on_key))
            .w(px(560.))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(8.))
            .border_1()
            .border_color(c(p.separator))
            .bg(c(p.island))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().text_color(c(p.error_text)).child("⚠"))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(w.title.clone()),
                    ),
            )
            .children(w.lines.iter().enumerate().map(|(i, line)| {
                div()
                    .id(("plugin-network-line", i))
                    // The last line, that nobody reviews the code, stands out.
                    .when(i + 1 == w.lines.len(), |d| {
                        d.font_weight(gpui::FontWeight::SEMIBOLD)
                    })
                    .child(line.clone())
            }))
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(protected!("git-plugin-grants").to_string()),
            )
            .children(crate::language::own_words())
            .child(
                div()
                    .flex()
                    .gap_2()
                    .pt_1()
                    .child(div().flex_1())
                    .child(
                        crate::metrics::button(
                            "plugin-network-cancel",
                            protected!("git-plugin-cancel").to_string(),
                            !self.allow_selected,
                        )
                        .relative()
                        .semantics(choice(
                            "plugin-network-cancel",
                            protected!("git-plugin-cancel").to_string(),
                            !self.allow_selected,
                        ))
                        .on_click(cx.listener(
                            |_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(PluginNetworkDialogEvent::Cancel)
                            },
                        )),
                    )
                    .child(
                        crate::metrics::button(
                            "plugin-network-allow",
                            protected!("git-plugin-allow").to_string(),
                            self.allow_selected,
                        )
                        .relative()
                        .semantics(choice(
                            "plugin-network-allow",
                            protected!("git-plugin-allow").to_string(),
                            self.allow_selected,
                        ))
                        .on_click(cx.listener(
                            |_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(PluginNetworkDialogEvent::Allow)
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(protected!("git-plugin-network-keys").to_string()),
            )
    }
}
