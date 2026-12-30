//! Build, Execution, Deployment › Dev Containers (`SPEC-0371` v7 behaviours 27 and 35): the
//! person's two switches of this project and their allow list of feature registries. Both live in
//! the person's settings folder, never in the project. Every control is the person's own: it
//! declares the effect reserved for them, so UI automation by an agent or script cannot change
//! anything here; agents read the same state through `devcontainer_plan`.

use std::path::PathBuf;

use gpui::{Context, Window, div, prelude::*, px};

use super::options::{Mark, row_label};
use super::{SettingsView, hit_label};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::Page;
use crate::settings_rows::label_at;
use crate::workbench_view::c;
use ferris_idea_containers::devcontainer::{
    FEATURES_FILE, HARDENING_FILE, Switches, check_registry, read_registries, read_switches,
    write_registries, write_switches,
};

/// Rows before the registries: Debugger, then sudo.
pub(super) const SWITCH_ROWS: usize = 2;

impl SettingsView {
    /// The person's settings folder: the one of the IDE settings file, never inside the project
    /// (behaviours 26 and 35).
    fn devc_folder(&self, cx: &gpui::App) -> Option<PathBuf> {
        let dir = crate::appearance::ide_settings_file(cx)?
            .parent()?
            .to_path_buf();
        let resolved = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        let inside = self.root.as_ref().and_then(|r| r.canonicalize().ok());
        (!inside.is_some_and(|r| resolved.starts_with(r))).then_some(dir)
    }

    /// Reads the switches of this project and the allow list; the lines under the page.
    pub(super) fn devc_info(&mut self, cx: &gpui::App) -> Vec<(String, bool)> {
        let Some(dir) = self.devc_folder(cx) else {
            self.devc_switches = Switches::default();
            self.devc_registries.clear();
            return vec![(
                "No settings folder outside the project: nothing can be stored".into(),
                true,
            )];
        };
        self.devc_switches = self.root.as_ref().map_or_else(Switches::default, |r| {
            read_switches(&dir.join(HARDENING_FILE), r)
        });
        self.devc_registries = read_registries(&dir.join(FEATURES_FILE));
        self.selected = self
            .selected
            .min(SWITCH_ROWS + self.devc_registries.len().saturating_sub(1));
        let mut out = vec![(format!("Kept in {}", dir.display()), false)];
        if self.root.is_none() {
            out.push(("Open a project to set its switches".into(), true));
        }
        out
    }

    /// Space on a switch row: stores the switched value for this project (behaviour 27).
    pub(super) fn toggle_devc_switch(&mut self, row: usize, cx: &mut Context<Self>) {
        let (Some(dir), Some(root)) = (self.devc_folder(cx), self.root.clone()) else {
            self.note = Some("Open a project to set its switches".into());
            return;
        };
        let mut s = self.devc_switches;
        match row {
            0 => s.debugger = !s.debugger,
            1 => s.sudo = !s.sudo,
            _ => return,
        }
        self.tell(
            write_switches(&dir.join(HARDENING_FILE), &root, s).map(|()| {
                if s.loosened().is_empty() {
                    "Full hardening for this project".into()
                } else {
                    format!("Loosened for this project: {}", s.loosened().join(", "))
                }
            }),
        );
        self.read_info(cx);
        cx.notify();
    }

    /// Delete on a registry row: removes it from the allow list (behaviour 35).
    pub(super) fn remove_devc_registry(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.selected.checked_sub(SWITCH_ROWS) else {
            return;
        };
        let (Some(dir), Some(entry)) =
            (self.devc_folder(cx), self.devc_registries.get(at).cloned())
        else {
            return;
        };
        let mut list = self.devc_registries.clone();
        list.remove(at);
        self.tell(
            write_registries(&dir.join(FEATURES_FILE), &list)
                .map(|()| format!("{entry} removed: its features are refused again")),
        );
        self.read_info(cx);
        cx.notify();
    }

    /// Enter in the registry field or Add: puts the entry on the allow list (behaviour 35).
    pub(super) fn add_devc_registry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.devc_field.read(cx).state.buffer.text();
        let Some(dir) = self.devc_folder(cx) else {
            return;
        };
        let answer = match check_registry(&text) {
            Err(why) => Err(format!("Not added: {why}")),
            Ok(entry) if self.devc_registries.contains(&entry) => {
                Ok(format!("{entry} is listed already"))
            }
            Ok(entry) => {
                let mut list = self.devc_registries.clone();
                list.push(entry.clone());
                match write_registries(&dir.join(FEATURES_FILE), &list) {
                    Ok(()) => {
                        self.devc_field.update(cx, |f, cx| f.set_text("", cx));
                        Ok(format!(
                            "{entry} added: pinned features from it can be installed"
                        ))
                    }
                    Err(e) => Err(e),
                }
            }
        };
        self.tell(answer);
        self.read_info(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The page.
    pub(super) fn devcontainers_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let s = self.devc_switches;
        let person = |sem: Semantics| sem.effects(&[Effect::Trust]).reserved(Reserved::Settings);
        let warning =
            |on: bool, id: &'static str, on_text: &'static str, off_text: &'static str| {
                div()
                    .pl(px(30.))
                    .text_xs()
                    .text_color(c(if on { p.error_text } else { p.ui_muted }))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(if on { on_text } else { off_text })
                            .test_id(id),
                    )
                    .child(if on { on_text } else { off_text })
            };
        let registries = self.devc_registries.clone();
        let selected = self.selected;
        let feature = label_at(Page::DevContainers, 2);
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_1()
            .child(div().text_color(c(p.ui_muted)).child(
                "Your own settings for dev containers, kept in your settings folder and never in the project. \
                 Agents read them through devcontainer_plan but cannot change them.",
            ))
            .child(self.option_row(
                ("settings-devc", 0),
                "settings-devc-0".into(),
                Mark::Check(s.debugger),
                label_at(Page::DevContainers, 0),
                cx,
            ))
            .child(warning(
                s.debugger,
                "settings-devc-debugger-note",
                "On: processes in this project's container may trace each other; every start and plan says so.",
                "Off: debuggers that attach to running processes do not work in the container.",
            ))
            .child(self.option_row(
                ("settings-devc", 1),
                "settings-devc-1".into(),
                Mark::Check(s.sudo),
                label_at(Page::DevContainers, 1),
                cx,
            ))
            .child(warning(
                s.sudo,
                "settings-devc-sudo-note",
                "On: programs in this project's container may raise their privileges with sudo; every start and plan says so.",
                "Off: nothing in the container can gain privileges; lifecycle commands that need root run as root.",
            ))
            .child(div().h(px(8.)))
            .child(div().child(row_label(feature, hit_label(feature, &self.label_query(), p))))
            .child(div().text_xs().text_color(c(p.ui_muted)).child(
                "A feature is installed only when its registry path is listed here and its digest is pinned. \
                 Delete removes the selected entry.",
            ))
            .when(registries.is_empty(), |d| {
                d.child(div().py_1().text_color(c(p.ui_muted)).child("No registries: every feature is refused."))
            })
            .children(registries.iter().enumerate().map(|(i, r)| {
                let row = SWITCH_ROWS + i;
                let on = row == selected;
                div()
                    .id(("settings-devc-registry", i))
                    .relative()
                    .h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .when(on, |d| d.bg(c(p.tree_selection)).child(self.row_in_view()))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(div().flex_1().min_w_0().truncate().child(r.clone()))
                    .children(self.row_button_elements(row, r, cx))
                    .semantics(person(
                        Semantics::new(Role::ListItem)
                            .name(r.clone())
                            .test_id(format!("settings-devc-registry-{i}"))
                            .selected(on)
                            .action(AxAction::Click),
                    ))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.give_page_keys(row, window, cx);
                        cx.notify();
                    }))
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        crate::metrics::field_frame()
                            .flex_1()
                            .relative()
                            .semantics(person(
                                Semantics::new(Role::TextInput)
                                    .name("Registry to allow")
                                    .test_id("settings-devc-registry-field")
                                    .action(AxAction::Click),
                            ))
                            .child(self.devc_field.clone()),
                    )
                    .child(
                        div()
                            .id("settings-devc-add")
                            .relative()
                            .px_2()
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(c(p.separator))
                            .hover(|s| s.bg(c(p.tree_hover)))
                            .child("Add")
                            .semantics(person(
                                Semantics::new(Role::Button)
                                    .name("Add")
                                    .test_id("settings-devc-add")
                                    .action(AxAction::Click),
                            ))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.add_devc_registry(window, cx)
                            })),
                    ),
            )
            .child(div().h(px(8.)))
            .children(self.info.iter().map(|(text, problem)| {
                div()
                    .text_xs()
                    .text_color(c(if *problem { p.error_text } else { p.ui_muted }))
                    .child(text.clone())
            }))
            .into_any_element()
    }
}
