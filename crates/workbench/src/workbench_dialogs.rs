//! The dialogs of the project window (`SPEC-0275` behaviour 28e, `SPEC-0388` behaviour 1a). Each one
//! lies on a layer over the whole window, so no press or wheel reaches the window below, and the
//! topmost one has the keys: a key pressed while the focus is elsewhere brings the focus back and
//! acts in the dialog. [`LAYERS`] names every one of them; popups that hold only a choice are
//! registered in `workbench_popups.rs` instead and close on a press beside them.

use gpui::{App, Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use super::WorkbenchView;
use super::dialog_keys::Dialog;
use super::popups::Popup;

/// The dialogs that lie on a layer, in the order in which `render` draws them: the last one open is
/// on top.
pub(super) const LAYERS: [Dialog; 24] = [
    Dialog::Inspect,
    Dialog::PluginRun,
    Dialog::Settings,
    Dialog::Bundle,
    Dialog::CopyTable,
    Dialog::ReleaseText,
    Dialog::DbRename,
    Dialog::ImportPreview,
    Dialog::RenamePreview,
    Dialog::Attach,
    Dialog::Breakpoints,
    Dialog::RunConfig,
    Dialog::Connection,
    Dialog::PluginNetwork,
    Dialog::Devices,
    Dialog::Pair,
    Dialog::Join,
    Dialog::RoomHistory,
    Dialog::Share,
    Dialog::Report,
    Dialog::Rebase,
    Dialog::Stash,
    Dialog::Update,
    Dialog::Push,
];

/// The place of `dialog` in [`LAYERS`]; `None` for the popovers at a line and the choice lists.
fn layer_of(dialog: Dialog) -> Option<usize> {
    LAYERS.iter().position(|d| *d == dialog)
}

/// One focus handle around each dialog: it holds the focus while any field of the dialog has it.
pub(super) struct Scopes {
    around: [FocusHandle; LAYERS.len()],
    /// The key now on its way was sent again to a dialog that got the focus back.
    returned: bool,
}

impl Scopes {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            around: LAYERS.map(|_| cx.focus_handle()),
            returned: false,
        }
    }

    fn of(&self, dialog: Dialog) -> &FocusHandle {
        let at = layer_of(dialog).expect("a dialog that lies on a layer");
        &self.around[at]
    }
}

/// The actions that run while a dialog is open: the window itself, the program, the emergency
/// stops, and settings that the Settings dialog shows.
const WHILE_OPEN: [&str; 17] = [
    // not-shown: an id of an action.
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
    /// The focus `dialog` takes when it opens; `None` while it is closed.
    fn dialog_focus(&self, dialog: Dialog, cx: &App) -> Option<FocusHandle> {
        let room = self.remote_project.as_ref().map(|r| &r.room);
        match dialog {
            Dialog::Inspect => {
                (self.inspect_dialog.as_ref()).map(|_| self.inspect_dialog_focus.clone())
            }
            Dialog::PluginRun => self.plugin_run_dialog.as_ref().map(|d| d.read(cx).focus()),
            Dialog::Settings => self.settings.as_ref().map(|d| d.read(cx).focus()),
            Dialog::Bundle => self.bundle_editor.as_ref().map(|d| d.read(cx).focus()),
            Dialog::CopyTable => self.copy_table.as_ref().map(|d| d.read(cx).focus(cx)),
            Dialog::DbRename => self.db_rename.as_ref().map(|d| d.read(cx).focus(cx)),
            Dialog::ImportPreview => self.import_preview.as_ref().map(|d| d.read(cx).focus()),
            Dialog::RenamePreview => self.rename_preview.as_ref().map(|d| d.read(cx).focus()),
            Dialog::Attach => self.attach_dialog.as_ref().map(|d| d.read(cx).focus(cx)),
            Dialog::Breakpoints => (self.breakpoint_dialog.as_ref()).map(|d| d.read(cx).focus(cx)),
            Dialog::RunConfig => self.run_config_dialog.as_ref().map(|d| d.read(cx).focus()),
            Dialog::Connection => (self.connection_dialog.as_ref()).map(|d| d.read(cx).focus(cx)),
            Dialog::PluginNetwork => {
                (self.plugin_network_dialog.as_ref()).map(|d| d.read(cx).focus())
            }
            Dialog::Devices => self.devices_dialog.as_ref().map(|d| d.focus.clone()),
            Dialog::Pair => self.pair_dialog.as_ref().map(|d| d.focus.clone()),
            Dialog::Join => self.room_join.as_ref().map(|d| d.focus.clone()),
            Dialog::RoomHistory => room?.history.as_ref().map(|d| d.focus.clone()),
            Dialog::Share => room?.share.as_ref().map(|d| d.focus.clone()),
            Dialog::Report => self.report_dialog.as_ref().map(|d| d.read(cx).focus(cx)),
            Dialog::Rebase => self.rebase.as_ref().map(|d| d.read(cx).focus()),
            Dialog::ReleaseText => self.release_question().map(|d| d.read(cx).focus()),
            Dialog::Stash => (self.git_ui.stash_dialog.as_ref()).map(|d| d.read(cx).focus(cx)),
            Dialog::Update => self.update.as_ref().map(|d| d.read(cx).focus()),
            Dialog::Push => self.push.as_ref().map(|d| d.read(cx).focus()),
            // They lie at a line or a tab, on no layer.
            Dialog::Breakpoint | Dialog::RoomComment | Dialog::SqlChoice | Dialog::TabList => None,
        }
    }

    /// The dialog that has the keys: the last one drawn, unless a popup, a menu or a name field
    /// lies over it.
    pub(super) fn top_dialog(&self) -> Option<Dialog> {
        const OVER: [Popup; 9] = [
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
        if self.context_menu.is_some()
            || self.name_prompt.is_some()
            || self.delete_confirm.is_some()
            || self.drawn_question.is_some()
            || OVER.iter().any(|p| self.popup_open(*p))
        {
            return None;
        }
        let top = LAYERS.into_iter().rev().find(|d| self.dialog_open(*d));
        // The popovers at a line are drawn over Settings and have fields of their own.
        top.filter(|d| {
            layer_of(*d) > layer_of(Dialog::Settings)
                || self.breakpoint_popup.is_none() && self.room_comment_popup().is_none()
        })
    }

    /// `content` drawn as `dialog`, `top` below the window's top.
    pub(super) fn dialog_layer(
        &self,
        dialog: Dialog,
        top: f32,
        content: impl IntoElement,
        cx: &App,
    ) -> gpui::Stateful<gpui::Div> {
        let scope = self.dialog_scopes.of(dialog);
        let focus = self
            .dialog_focus(dialog, cx)
            .unwrap_or_else(|| scope.clone());
        let content = self.dialog(dialog, content, cx);
        let around = div().track_focus(scope).min_w_0().max_w_full();
        // In a low window the space above this one gives way, not the buttons at its foot
        // (SPEC-0108 v15 behaviour 26).
        let (top, around) = if dialog == Dialog::Connection {
            let bar = super::toolbar_height();
            let above = div().h(px(top - bar)).min_h_0().flex_shrink_1();
            let column = around.h_full().flex().flex_col().items_center();
            (bar, column.child(above).child(content.flex_none()))
        } else {
            (top, around.child(content))
        };
        crate::modal_layer::modal_layer("dialog-layer", top, scope, &focus, around)
    }

    pub(super) fn focus_in_top_dialog(&self, window: &Window, cx: &App) -> bool {
        self.top_dialog()
            .and_then(|d| layer_of(d).map(|_| self.dialog_scopes.of(d)))
            .is_some_and(|scope| scope.contains_focused(window, cx))
    }

    /// Whether the action `id` is kept from the window because a dialog lies over it.
    pub(super) fn dialog_keeps_from(&self, id: &str) -> bool {
        let Some(top) = self.top_dialog() else {
            return false;
        };
        // Each of these two takes the place of the other (SPEC-0376 behaviour 14a).
        let instead = matches!(
            (top, id),
            (Dialog::Pair, "Remote.Devices") | (Dialog::Devices, "Remote.PairDevice")
        );
        !instead && !WHILE_OPEN.contains(&id)
    }

    /// A key pressed while the focus is outside the topmost dialog: the dialog gets the focus back
    /// and then the key ([`crate::modal_layer::return_key`]). Escape does the same for a popover at
    /// a line.
    pub(super) fn dialog_takes_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if std::mem::take(&mut self.dialog_scopes.returned) {
            return false;
        }
        let focus = if let Some(top) = self.top_dialog() {
            if self.dialog_scopes.of(top).contains_focused(window, cx) {
                return false;
            }
            self.dialog_focus(top, cx)
        } else if event.keystroke.key == "escape" && !Popup::ALL.iter().any(|p| self.popup_open(*p))
        {
            let popover = (self.breakpoint_popup.as_ref())
                .map(|p| p.read(cx).focus(cx))
                .or_else(|| self.room_comment_popup().map(|p| p.read(cx).focus(cx)));
            popover.filter(|f| !f.contains_focused(window, cx))
        } else {
            None
        };
        let Some(focus) = focus else {
            return false;
        };
        self.dialog_scopes.returned = crate::modal_layer::return_key(event, &focus, window, cx);
        true
    }
}

#[cfg(all(test, target_os = "macos"))]
#[path = "workbench_dialogs_tests.rs"]
mod tests;
