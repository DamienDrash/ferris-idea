//! Build, Execution, Deployment › Dev Containers (`SPEC-0371` v7 behaviours 27 and 35): the
//! person's two switches of this project and their allow list of feature registries. Both live in
//! the person's settings folder, never in the project. Every control is the person's own: it
//! declares the effect reserved for them, so UI automation by an agent or script cannot change
//! anything here; agents read the same state through `devcontainer_plan`.

use ferris_idea_i18n::{Protected, protected};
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

/// The switch of row `row`.
fn switch(s: Switches, row: usize) -> bool {
    if row == 0 { s.debugger } else { s.sudo }
}

fn with_switch(mut s: Switches, row: usize, on: bool) -> Switches {
    *(if row == 0 {
        &mut s.debugger
    } else {
        &mut s.sudo
    }) = on;
    s
}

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
                protected!("settings-containers-no-folder").to_string(),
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
        let mut out = vec![(
            protected!(
                "settings-containers-kept",
                folder = dir.display().to_string()
            )
            .to_string(),
            false,
        )];
        if self.root.is_none() {
            out.push((
                protected!("settings-containers-no-project").to_string(),
                true,
            ));
        }
        out
    }

    /// Space on a switch row: stores the switched value for this project (behaviour 27).
    pub(super) fn toggle_devc_switch(&mut self, row: usize, cx: &mut Context<Self>) {
        let (Some(dir), Some(root)) = (self.devc_folder(cx), self.root.clone()) else {
            self.note = Some(protected!("settings-containers-no-project").to_string());
            return;
        };
        if row >= SWITCH_ROWS {
            return;
        }
        let was = switch(self.devc_switches, row);
        let s = with_switch(self.devc_switches, row, !was);
        let written = write_switches(&dir.join(HARDENING_FILE), &root, s);
        match written {
            Ok(()) => {
                self.remember_switch(row, was);
                self.say_beside_undo(if s.loosened().is_empty() {
                    protected!("settings-containers-full").to_string()
                } else {
                    protected!(
                        "settings-containers-loosened",
                        what = s.loosened().join(", ")
                    )
                    .to_string()
                });
            }
            Err(e) => self.tell(Err(e)),
        }
        self.read_info(cx);
        cx.notify();
    }

    /// Undo of a switch: that one alone goes back to `was`, the other one keeps what the file
    /// holds by now.
    pub(super) fn put_devc_switch_back(
        &mut self,
        row: usize,
        was: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (Some(dir), Some(root)) = (self.devc_folder(cx), self.root.clone()) else {
            return Err(protected!("settings-containers-no-project").to_string());
        };
        let file = dir.join(HARDENING_FILE);
        write_switches(
            &file,
            &root,
            with_switch(read_switches(&file, &root), row, was),
        )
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
                .map(|()| protected!("settings-containers-removed", entry = &entry).to_string()),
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
            Err(why) => {
                Err(protected!("settings-containers-not-added", why = why.to_string()).to_string())
            }
            Ok(entry) if self.devc_registries.contains(&entry) => {
                Ok(protected!("settings-containers-already", entry = &entry).to_string())
            }
            Ok(entry) => {
                let mut list = self.devc_registries.clone();
                list.push(entry.clone());
                match write_registries(&dir.join(FEATURES_FILE), &list) {
                    Ok(()) => {
                        self.devc_field.update(cx, |f, cx| f.set_text("", cx));
                        Ok(protected!("settings-containers-added", entry = &entry).to_string())
                    }
                    Err(e) => Err(e),
                }
            }
        };
        self.tell(answer);
        self.read_info(cx);
        self.leave_button(window, cx);
        cx.notify();
    }

    /// The page.
    pub(super) fn devcontainers_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let s = self.devc_switches;
        let person = |sem: Semantics| sem.effects(&[Effect::Trust]).reserved(Reserved::Settings);
        let warning = |on: bool, id: &'static str, on_text: Protected, off_text: Protected| {
            let text = String::from(if on { on_text } else { off_text });
            div()
                .pl(px(30.))
                .text_xs()
                .text_color(c(if on { p.error_text } else { p.ui_muted }))
                .relative()
                .semantics(Semantics::new(Role::Label).name(text.clone()).test_id(id))
                .child(text)
        };
        let registries = self.devc_registries.clone();
        let selected = self.selected;
        let feature = label_at(Page::DevContainers, 2);
        let drawn = hit_label(feature.clone(), &self.label_query(), p);
        let feature = row_label("Feature registries", &feature, drawn); // not-shown: its test id
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_1()
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(protected!("settings-containers-head").to_string()),
            )
            .child(self.option_row(
                ("settings-devc", 0),
                "settings-devc-0".into(),
                Mark::Check(s.debugger),
                label_at(Page::DevContainers, 0),
                cx,
            ))
            .children(self.exposing_lines(0, cx))
            .child(warning(
                s.debugger,
                "settings-devc-debugger-note",
                protected!("settings-containers-debugger-on"),
                protected!("settings-containers-debugger-off"),
            ))
            .child(self.option_row(
                ("settings-devc", 1),
                "settings-devc-1".into(),
                Mark::Check(s.sudo),
                label_at(Page::DevContainers, 1),
                cx,
            ))
            .children(self.exposing_lines(1, cx))
            .child(warning(
                s.sudo,
                "settings-devc-sudo-note",
                protected!("settings-containers-sudo-on"),
                protected!("settings-containers-sudo-off"),
            ))
            .child(div().h(px(8.)))
            .child(div().child(feature))
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .child(protected!("settings-containers-registries-help").to_string()),
            )
            .when(registries.is_empty(), |d| {
                d.child(
                    div()
                        .py_1()
                        .text_color(c(p.ui_muted))
                        .child(protected!("settings-containers-registries-none").to_string()),
                )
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
                                    .name(protected!("settings-containers-registry-name"))
                                    .test_id("settings-devc-registry-field")
                                    .action(AxAction::Click),
                            ))
                            .child(self.devc_field.clone())
                            .children(self.tool_outline(0)),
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
                            .child(protected!("settings-containers-add").to_string())
                            .children(self.tool_outline(1))
                            .semantics(person(
                                Semantics::new(Role::Button)
                                    .name(protected!("settings-containers-add"))
                                    .test_id("settings-devc-add")
                                    .focused(self.key_zone() == super::KeyZone::Tool(1))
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
