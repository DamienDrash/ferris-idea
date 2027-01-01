//! The buttons of a row that is an entry of a list: a plugin, a trusted location, a feature
//! registry, a dictionary (`SPEC-0126` behaviours 3 and 4, `SPEC-0278` behaviour 8, `SPEC-0371`
//! behaviour 46, `SPEC-0159` behaviour 2). Each does what a key on the row does: ← and → go over
//! them, Enter and Space press the one with the keys. What gives or takes rights stays the
//! person's own: UI automation by an agent or script cannot press it.

use ferris_idea_i18n::{Protected, protected};
use gpui::{Context, SharedString, div, prelude::*, px};

use super::devcontainers_page::SWITCH_ROWS;
use super::{SettingsView, key_zones};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::Page;
use crate::workbench_view::c;

/// A button of a row, in the order drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowButton {
    Use,
    Leave,
    Enable,
    Disable,
    Grant,
    Withdraw,
    Revoke,
    Remove,
    Keep,
}

impl RowButton {
    fn label(self) -> Protected {
        match self {
            RowButton::Use => protected!("rights-use"),
            RowButton::Leave => protected!("rights-leave"),
            RowButton::Enable => protected!("rights-enable"),
            RowButton::Disable => protected!("rights-disable"),
            RowButton::Grant => protected!("rights-grant"),
            RowButton::Withdraw => protected!("rights-withdraw"),
            RowButton::Revoke => protected!("rights-revoke-network"),
            RowButton::Remove => protected!("rights-remove"),
            RowButton::Keep => protected!("rights-keep"),
        }
    }

    fn test_id(self, row: usize) -> String {
        let word = match self {
            RowButton::Use => "use",
            RowButton::Leave => "leave",
            RowButton::Enable => "enable",
            RowButton::Disable => "disable",
            RowButton::Grant => "grant",
            RowButton::Withdraw => "withdraw",
            RowButton::Revoke => "revoke",
            RowButton::Remove => "remove",
            RowButton::Keep => "keep",
        };
        format!("settings-row-{word}-{row}")
    }
}

impl SettingsView {
    /// The buttons of row `row` of the page shown now; none on a page whose rows have others.
    fn row_buttons(&self, row: usize) -> Vec<RowButton> {
        if self.covered() {
            return Vec::new();
        }
        match self.page {
            Page::TrustedLocations if row < self.trusted.len() => vec![RowButton::Remove],
            Page::DevContainers
                if row >= SWITCH_ROWS && row - SWITCH_ROWS < self.devc_registries.len() =>
            {
                vec![RowButton::Remove]
            }
            Page::NaturalLanguages => self.dictionary_buttons(row),
            Page::Plugins => self.plugin_buttons(row),
            _ => Vec::new(),
        }
    }

    fn dictionary_buttons(&self, row: usize) -> Vec<RowButton> {
        use ferris_idea_languages::dictionaries as d;
        let Some(entry) = d::CATALOG.get(row) else {
            return Vec::new();
        };
        let dir = d::dictionaries_dir();
        let used = d::active_all(dir.as_deref(), &self.ide.editor.spelling_dictionary);
        let mut all = Vec::new();
        if used.contains(&entry.code) {
            // The last one stays.
            if used.len() > 1 {
                all.push(RowButton::Leave);
            }
        } else if d::usable(dir.as_deref(), entry.code) {
            all.push(RowButton::Use);
        }
        if dir.is_some_and(|dir| d::is_installed(&dir, entry.code)) {
            all.push(RowButton::Remove);
        }
        all
    }

    fn plugin_buttons(&self, row: usize) -> Vec<RowButton> {
        let (Some(dir), Some(p)) = (self.plugins_dir.as_deref(), self.plugins.get(row)) else {
            return Vec::new();
        };
        if self.removing.as_deref() == Some(p.file.as_str()) {
            return vec![RowButton::Remove, RowButton::Keep];
        }
        let mut all = vec![if p.enabled {
            RowButton::Disable
        } else {
            RowButton::Enable
        }];
        let asks = p.manifest.as_ref().map(|m| m.permissions.as_slice());
        let has: Vec<bool> = asks
            .unwrap_or_default()
            .iter()
            .map(|perm| ferris_idea_plugins::granted(dir, &p.file, *perm))
            .collect();
        // Both when it has only some of them.
        if has.contains(&false) {
            all.push(RowButton::Grant);
        }
        if has.contains(&true) {
            all.push(RowButton::Withdraw);
        }
        if ferris_idea_plugins::network_grants(dir)
            .iter()
            .any(|g| g.plugin == p.file)
        {
            all.push(RowButton::Revoke);
        }
        all.push(RowButton::Remove);
        all
    }

    /// The button of the selected row that has the keys; `None` while the row itself has them.
    pub(super) fn focused_row_button(&self) -> Option<RowButton> {
        let at = self.row_cell.checked_sub(1)?;
        self.row_buttons(self.selected).get(at).copied()
    }

    /// ← and → go over the row and its buttons, Enter and Space press the button with the keys.
    /// Whether it was such a key.
    pub(super) fn row_button_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let count = self.row_buttons(self.selected).len();
        if count == 0 {
            return false;
        }
        // While the row asks, the keys stay on the answers.
        let first = usize::from(self.removing.is_some());
        match (key, self.focused_row_button()) {
            ("left", _) => self.row_cell = self.row_cell.saturating_sub(1).max(first),
            ("right", _) => {
                self.row_cell = (self.row_cell + 1).min(count);
                self.row_chosen = true;
            }
            // As their description says: reserved.
            ("enter" | "space", Some(_))
                if matches!(
                    self.page,
                    Page::Plugins | Page::TrustedLocations | Page::DevContainers
                ) && self.not_the_persons_key() => {}
            ("enter" | "space", Some(button)) => self.press_row_button(button, cx),
            // Another row starts on the row itself: its buttons are others.
            ("up" | "down", _) => {
                self.row_cell = 0;
                return false;
            }
            _ => return false,
        }
        true
    }

    /// The question of a plugin's row goes unanswered: the plugin stays. Whether there was one.
    pub(super) fn keep_plugin(&mut self) -> bool {
        let asked = self.removing.take().is_some();
        if asked {
            self.row_cell = 0;
            self.clear_note();
        }
        asked
    }

    fn press_row_button(&mut self, button: RowButton, cx: &mut Context<Self>) {
        // The buttons are others after it: the row has the keys. A question gives them to Keep.
        self.row_cell = 0;
        if button != RowButton::Remove {
            self.keep_plugin();
        }
        match button {
            RowButton::Use | RowButton::Leave => self.toggle_dictionary(cx),
            RowButton::Enable | RowButton::Disable => self.toggle_plugin(cx),
            RowButton::Grant => self.set_plugin_rights(true, cx),
            RowButton::Withdraw => self.set_plugin_rights(false, cx),
            RowButton::Revoke => self.revoke_plugin_network(cx),
            RowButton::Remove => match self.page {
                Page::TrustedLocations => self.remove_trusted(cx),
                Page::DevContainers => self.remove_devc_registry(cx),
                Page::NaturalLanguages => self.remove_dictionary(cx),
                Page::Plugins => self.remove_plugin(cx),
                _ => {}
            },
            RowButton::Keep => {}
        }
        cx.notify();
    }

    /// The buttons at the end of row `row`; `name` is what the row is about.
    pub(super) fn row_button_elements(
        &self,
        row: usize,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let p = Palette::current();
        let keys = row == self.selected && self.key_zone() == key_zones::KeyZone::Page;
        self.row_buttons(row)
            .into_iter()
            .map(|button| {
                let on = keys && self.focused_row_button() == Some(button);
                let id = button.test_id(row);
                let label = button.label().to_string();
                let node = Semantics::new(Role::Button)
                    .name(format!("{label}: {name}"))
                    .test_id(id.clone())
                    .focused(on)
                    .action(AxAction::Click);
                let node = match self.page {
                    Page::TrustedLocations => {
                        node.effects(&[Effect::Trust]).reserved(Reserved::Trust)
                    }
                    Page::DevContainers => {
                        node.effects(&[Effect::Trust]).reserved(Reserved::Settings)
                    }
                    Page::Plugins => node.effects(&[Effect::Write]).reserved(Reserved::Decision),
                    _ => node.effects(&[Effect::Write]),
                };
                div()
                    .id(SharedString::from(id))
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
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(p.tree_hover)))
                    .relative()
                    .child(label)
                    .when(on, |d| d.child(key_zones::focus_outline()))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        // Not also a click on the row.
                        cx.stop_propagation();
                        this.give_page_keys(row, window, cx);
                        this.press_row_button(button, cx);
                    }))
                    .semantics(node)
                    .into_any_element()
            })
            .collect()
    }
}
