//! The confirmation before a command suggested by a plugin first starts (`SPEC-0276`
//! behaviour 5): the exact program, arguments, folder and environment, and Cancel, Run Once or
//! Always Allow in This Workspace.

use ferris_idea_i18n::protected;
use gpui::{Context, EventEmitter, FocusHandle, KeyDownEvent, Window, div, font, prelude::*, px};

use crate::palette::Palette;
use crate::plugin_run_model::{ConfirmChoice, Confirmation, PluginRunEntry};
use crate::semantics::{Annotated, AxAction, Reserved, Role, Semantics};
use crate::workbench_view::c;

/// What the confirmation asks the workbench to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginRunDialogEvent {
    /// The user chose this.
    Chosen(ConfirmChoice),
}

/// The confirmation dialog.
pub struct PluginRunDialog {
    entry: PluginRunEntry,
    confirmation: Confirmation,
    focus: FocusHandle,
    /// A program pressed a key: the dialog says that it counts for nothing.
    program_key: bool,
}

impl EventEmitter<PluginRunDialogEvent> for PluginRunDialog {}

impl PluginRunDialog {
    /// The confirmation of `entry` in the project at `root`; Cancel is selected.
    pub fn new(entry: PluginRunEntry, root: &std::path::Path, cx: &mut Context<Self>) -> Self {
        let confirmation = Confirmation::new(&entry, root);
        Self {
            entry,
            confirmation,
            focus: cx.focus_handle(),
            program_key: false,
        }
    }

    /// Focus handle of the dialog.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The suggestion it asks about.
    pub fn entry(&self) -> &PluginRunEntry {
        &self.entry
    }

    /// What it shows (checks).
    pub fn confirmation(&self) -> &Confirmation {
        &self.confirmation
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let known = matches!(
            k.key.as_str(),
            "up" | "down" | "left" | "right" | "tab" | "enter" | "escape"
        );
        if !known {
            return;
        }
        // The person decides whether a plugin's command runs: a key of the UI driver or of another
        // program neither chooses nor confirms (SPEC-0319 behaviours 35 and 56e); Escape starts
        // nothing.
        self.program_key = k.key != "escape" && crate::semantics::key_of_a_program();
        if self.program_key {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if let Some(choice) = self.confirmation.key(&k.key, k.modifiers.shift) {
            cx.emit(PluginRunDialogEvent::Chosen(choice));
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for PluginRunDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let selected = self.confirmation.choice();
        div()
            .id("plugin-run-dialog")
            .relative()
            // The person's decision (SPEC-0319 UISEC-4).
            .semantics(crate::semantics::for_the_person(
                "plugin-run-dialog",
                self.confirmation.title.clone(),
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
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(self.confirmation.title.clone()),
            )
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .text_xs()
                    .child(protected!("git-plugin-starts").to_string()),
            )
            .children(crate::language::own_words())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(self.confirmation.lines.iter().enumerate().map(
                        |(i, (label, value))| {
                            div()
                                .id(("plugin-run-line", i))
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(96.))
                                        .flex_none()
                                        .text_color(c(p.ui_muted))
                                        .child(label.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font(font(crate::fonts::editor_family()))
                                        .child(value.clone()),
                                )
                        },
                    )),
            )
            .child(div().flex().gap_2().pt_1().child(div().flex_1()).children(
                ConfirmChoice::ALL.into_iter().map(|choice| {
                    crate::metrics::button(
                        ("plugin-run-choice", choice as usize),
                        choice.label(),
                        choice == selected,
                    )
                    .relative()
                    .semantics(
                        Semantics::new(Role::Button)
                            .name(choice.label())
                            .test_id(format!("plugin-run-choice-{}", choice as usize))
                            .action(AxAction::Click)
                            .focused(choice == selected)
                            .reserved(Reserved::Decision),
                    )
                    .on_click(cx.listener(
                        move |_, _: &gpui::ClickEvent, _, cx| {
                            cx.emit(PluginRunDialogEvent::Chosen(choice))
                        },
                    ))
                }),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(if self.program_key {
                        protected!("git-plugin-press-yourself").to_string()
                    } else {
                        protected!("git-plugin-run-keys").to_string()
                    }),
            )
    }
}
