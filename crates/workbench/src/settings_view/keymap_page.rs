//! The Keymap page of Settings (`SPEC-0105` behaviours 4, 16, 18 and 19): the actions with their
//! shortcuts. Change…, Remove, Restore and Cancel are buttons of a row, for the mouse and for the
//! arrow keys; Enter, Delete and Shift+Delete on the row do the same.

use std::ops::Range;
use std::sync::LazyLock;

use ferris_idea_i18n::{protected, t};
use ferris_idea_ui::keymap::{Keymap, Keystroke, Shortcut};
use gpui::{Context, div, prelude::*, px, uniform_list};

use super::{Page, SettingsEvent, SettingsView, key_zones};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// A button of the selected row, in the order drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Change,
    Remove,
    Restore,
    Cancel,
}

impl Button {
    fn label(self) -> String {
        match self {
            Button::Change => t!("settings-keymap-change"),
            Button::Remove => t!("common-remove"),
            Button::Restore => t!("settings-keymap-restore"),
            Button::Cancel => t!("common-cancel"),
        }
    }

    /// Every row has Change…, so its id names the row.
    fn test_id(self, row: usize) -> String {
        match self {
            Button::Change => format!("settings-keymap-change-{row}"),
            Button::Remove => "settings-keymap-remove".into(),
            Button::Restore => "settings-keymap-restore".into(),
            Button::Cancel => "settings-keymap-cancel".into(),
        }
    }
}

/// Whether the person changed the shortcuts of `action`: Restore has something to do.
fn changed(action: &str) -> bool {
    static BUNDLED: LazyLock<Keymap> = LazyLock::new(Keymap::bundled_for_platform);
    crate::keymaps::current().shortcuts(action) != BUNDLED.shortcuts(action)
}

impl SettingsView {
    fn selected_action(&self) -> Option<String> {
        (self.page == Page::Keymap)
            .then(|| self.rows.get(self.selected).map(|r| r.action.clone()))
            .flatten()
    }

    /// The buttons of the selected row now.
    fn keymap_buttons(&self) -> Vec<Button> {
        let Some(row) = self.rows.get(self.selected) else {
            return Vec::new();
        };
        if self.recording {
            return vec![Button::Cancel];
        }
        let mut all = vec![Button::Change];
        if !row.shortcuts.is_empty() {
            all.push(Button::Remove);
        }
        if changed(&row.action) {
            all.push(Button::Restore);
        }
        all
    }

    /// The button of the selected row that has the keys; `None` while the row itself has them.
    fn keymap_button(&self) -> Option<Button> {
        let at = self.row_cell.checked_sub(1)?;
        self.keymap_buttons().get(at).copied()
    }

    /// ← and → go over the row and its buttons, Enter and Space press the button with the keys.
    /// Whether it was such a key.
    pub(super) fn keymap_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        match (key, self.keymap_button()) {
            ("left", _) => self.row_cell = self.row_cell.saturating_sub(1),
            ("right", _) => {
                self.row_cell = (self.row_cell + 1).min(self.keymap_buttons().len());
                self.row_chosen = true;
            }
            ("enter" | "space", Some(button)) => self.press_keymap(button, cx),
            // Another row starts on the row itself: its buttons are others.
            ("up" | "down", _) => {
                self.row_cell = 0;
                return false;
            }
            _ => return false,
        }
        true
    }

    fn press_keymap(&mut self, button: Button, cx: &mut Context<Self>) {
        match button {
            Button::Change => self.start_recording(),
            Button::Remove => self.remove(false, cx),
            Button::Restore => self.remove(true, cx),
            Button::Cancel => self.stop_recording(),
        }
        // The buttons are others now: the row has the keys.
        self.row_cell = 0;
        cx.notify();
    }

    /// The next keystroke becomes a shortcut of the selected action.
    pub(super) fn start_recording(&mut self) {
        if self.selected_action().is_some() {
            self.row_chosen = true;
            self.recording = true;
            self.note = Some(t!("settings-keymap-recording"));
        }
    }

    /// Ends the recording without a change (Escape, Cancel, a click elsewhere).
    pub(super) fn stop_recording(&mut self) {
        if std::mem::take(&mut self.recording) {
            self.clear_note();
        }
    }

    /// Adds `stroke` to the selected action's shortcuts and notes the actions that share it
    /// (behaviour 4).
    pub(super) fn record(&mut self, stroke: Keystroke, cx: &mut Context<Self>) {
        self.recording = false;
        let Some(action) = self.selected_action() else {
            return;
        };
        let keymap = crate::keymaps::current();
        if stroke.is_way_back() {
            let keys = stroke.display(keymap.macos);
            self.note = Some(protected!("own-lang-key-taken", keys = keys).into());
            return;
        }
        let others: Vec<String> = keymap
            .actions_for(&stroke, None)
            .into_iter()
            .filter(|id| *id != action)
            .map(str::to_owned)
            .collect();
        // A chord macOS takes itself never arrives; the note says so (v12 behaviour 18).
        let system = keymap
            .macos
            .then(|| crate::settings_model::macos_reserved(&stroke))
            .flatten()
            .map(|what| t!("settings-keymap-taken", what = what))
            .unwrap_or_default();
        let mut shortcuts = keymap.shortcuts(&action).to_vec();
        let new = Shortcut::Keyboard {
            first: stroke,
            second: None,
        };
        let shown = new.display(keymap.macos);
        if !shortcuts.contains(&new) {
            shortcuts.push(new);
        }
        let title = crate::action_names::name(&action);
        let added = if others.is_empty() {
            t!("settings-keymap-added", keys = shown, action = title)
        } else {
            t!(
                "settings-keymap-added-shared",
                keys = shown,
                action = title,
                others = others.join(", ")
            )
        };
        self.note = Some(added + &system);
        cx.emit(SettingsEvent::Shortcuts(action, Some(shortcuts)));
    }

    /// Delete removes the selected action's shortcuts; Shift+Delete restores the bundled ones.
    pub(super) fn remove(&mut self, restore: bool, cx: &mut Context<Self>) {
        let Some(action) = self.selected_action() else {
            return;
        };
        let title = crate::action_names::name(&action);
        self.note = Some(if restore {
            t!("settings-keymap-restored", action = title)
        } else {
            t!("settings-keymap-removed", action = title)
        });
        cx.emit(SettingsEvent::Shortcuts(action, (!restore).then(Vec::new)));
    }

    /// A press on row `i`: it is the selected one and has the keys (v10 behaviour 16). A recording
    /// for another action ends, so its key never goes to this one.
    fn choose_keymap_row(&mut self, i: usize, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.stop_recording();
        self.selected = i;
        self.row_cell = 0;
        self.row_chosen = true;
        self.list_keys = true;
        self.list_has_keys = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn keymap_button_element(
        &self,
        row: usize,
        button: Button,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = Palette::current();
        let on = row == self.selected
            && self.key_zone() == key_zones::KeyZone::Page
            && self.keymap_button() == Some(button);
        let id = button.test_id(row);
        div()
            .id(gpui::SharedString::from(id.clone()))
            .flex_none()
            .h(px(24.))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(4.))
            .bg(c(p.island))
            .border_1()
            .border_color(c(p.separator))
            .text_xs()
            .text_color(c(p.ui_text))
            .cursor_pointer()
            .hover(|s| s.bg(c(p.tree_hover)))
            .relative()
            .child(button.label())
            .when(on, |d| d.child(key_zones::focus_outline()))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                // Not also a click on the row.
                cx.stop_propagation();
                if button == Button::Change || this.selected != row {
                    this.choose_keymap_row(row, window, cx);
                }
                this.press_keymap(button, cx);
            }))
            .semantics(
                Semantics::new(Role::Button)
                    .name(match self.rows.get(row) {
                        Some(r) => format!(
                            "{} {}",
                            button.label(),
                            crate::action_names::name(&r.action)
                        ),
                        None => button.label(),
                    })
                    .test_id(id)
                    .focused(on)
                    .action(AxAction::Click)
                    .effects(&[match button {
                        Button::Change | Button::Cancel => Effect::None,
                        Button::Remove | Button::Restore => Effect::Write,
                    }]),
            )
    }

    /// The page; `page_keys`: its rows have the keys.
    pub(super) fn keymap_page(&self, page_keys: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let list = uniform_list(
            "settings-keymap",
            self.rows.len(),
            cx.processor(move |this, range: Range<usize>, _window, cx| {
                range
                    .filter(|i| *i < this.rows.len())
                    .map(|i| this.keymap_row(i, page_keys, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.keymap_scroll)
        .flex_1();
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_1()
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .text_xs()
                    .child(t!("settings-keymap-help")),
            )
            .child(list)
            .into_any_element()
    }

    fn keymap_row(&self, i: usize, page_keys: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let r = &self.rows[i];
        let on = i == self.selected;
        let recording = self.recording && on;
        let buttons = if on {
            self.keymap_buttons()
        } else {
            vec![Button::Change]
        };
        div()
            .id(("keymap-row", i))
            .h(px(28.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(4.))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .when(on && page_keys && self.keymap_button().is_none(), |d| {
                d.child(key_zones::focus_outline())
            })
            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(crate::action_names::name(&r.action)),
            )
            .child(div().text_color(c(p.ui_muted)).child(if recording {
                t!("settings-keymap-press")
            } else {
                r.shortcuts.clone()
            }))
            // A chord macOS takes itself (SPEC-0105 v12 behaviour 18).
            .when_some(r.system.clone(), |d, note| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .whitespace_nowrap()
                        .child(note),
                )
            })
            .children(
                buttons
                    .into_iter()
                    .map(|b| self.keymap_button_element(i, b, cx)),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                this.choose_keymap_row(i, window, cx)
            }))
            .relative()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(crate::action_names::name(&r.action))
                    .value(r.shortcuts.clone())
                    .test_id(format!("settings-keymap-row-{i}"))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .into_any_element()
    }
}
