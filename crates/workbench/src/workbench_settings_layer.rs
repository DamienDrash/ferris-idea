//! The window under an open Settings dialog (`SPEC-0388` behaviour 1a): it gets no key, no shortcut
//! and no menu item, except those that concern the window or the program as a whole.

use gpui::{Context, KeyDownEvent, Window};

use super::WorkbenchView;
use super::popups::Popup;

/// The actions that run while Settings is open: the window itself, the program, the emergency
/// stops, and settings that the dialog shows.
const WHILE_OPEN: [&str; 17] = [
    "About",
    "ShowSettings",
    "MinimizeCurrentWindow",
    "ZoomCurrentWindow",
    "ToggleFullScreen",
    "NextWindow",
    "PreviousWindow",
    "CloseProject",
    "CloseAllProjects",
    "CloseOtherProjects",
    "EditorIncreaseFontSizeGlobal",
    "EditorDecreaseFontSizeGlobal",
    "ToggleCompactMode",
    "FerrisIDEA.KeyboardDiagnostics",
    "FerrisIDEA.StopUiAutomation",
    "FerrisIDEA.StopAllAgents",
    "FerrisIDEA.ResumeAgents",
];

impl WorkbenchView {
    /// Settings is open and no other dialog or popup is drawn over it.
    pub(super) fn settings_on_top(&self) -> bool {
        self.settings.is_some() && !self.drawn_over_settings()
    }

    /// Whether `render` draws a dialog or popup after Settings. Programs and answers from outside
    /// can open one at any time; it then has the keys.
    pub(super) fn drawn_over_settings(&self) -> bool {
        const POPUPS: [Popup; 9] = [
            Popup::Themes,
            Popup::RunMarker,
            Popup::Python,
            Popup::CompareTargets,
            Popup::Stashes,
            Popup::VcsOps,
            Popup::Projects,
            Popup::Branches,
            Popup::Everywhere,
        ];
        POPUPS.iter().any(|p| self.popup_open(*p))
            || self.context_menu.is_some()
            || self.name_prompt.is_some()
            || self.delete_confirm.is_some()
            || self.bundle_editor.is_some()
            || self.copy_table.is_some()
            || self.db_rename.is_some()
            || self.import_preview.is_some()
            || self.rename_preview.is_some()
            || self.attach_dialog.is_some()
            || self.breakpoint_popup.is_some()
            || self.breakpoint_dialog.is_some()
            || self.run_config_dialog.is_some()
            || self.connection_dialog.is_some()
            || self.plugin_network_dialog.is_some()
            || self.report_dialog.is_some()
            || self.rebase.is_some()
            || self.git_ui.stash_dialog.is_some()
            || self.update.is_some()
            || self.push.is_some()
            || self.devices_dialog.is_some()
            || self.pair_dialog.is_some()
            || self.room_join.is_some()
            || self.room_comment_popup().is_some()
            || self
                .remote_project
                .as_ref()
                .is_some_and(|r| r.room.history.is_some() || r.room.share.is_some())
    }

    /// Whether the action `id` is kept from the window because Settings lies over it.
    pub(super) fn settings_keep_from(&self, id: &str) -> bool {
        self.settings_on_top() && !WHILE_OPEN.contains(&id)
    }

    /// Settings takes a key that was pressed while the focus was in the window under it.
    pub(super) fn settings_take_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(view) = self.settings.clone().filter(|_| self.settings_on_top()) else {
            return false;
        };
        if view.read(cx).focus().contains_focused(window, cx) {
            return false;
        }
        view.update(cx, |v, cx| v.take_key(event, window, cx));
        true
    }
}
