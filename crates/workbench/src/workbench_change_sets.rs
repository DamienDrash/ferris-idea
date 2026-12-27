//! The Change Sets tool window in the workbench (`SPEC-0340` v3 behaviour 35): showing and hiding
//! it, and reading the sets again each time it is shown. The model is
//! [`crate::change_sets_model`]; the view is [`crate::change_sets_view`], which makes its calls
//! itself.

use gpui::{AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::change_sets_view::ChangeSetsToolView;

/// The state of the Change Sets tool window in the workbench.
#[derive(Default)]
pub(super) struct ChangeSetsState {
    /// The window's view, made when it is first shown.
    pub(super) tool: Option<Entity<ChangeSetsToolView>>,
    /// Whether the window is shown.
    pub(super) shown: bool,
    /// The settings folder whose hybrid-mode switch applies, instead of the user's (checks).
    settings: Option<std::path::PathBuf>,
}

impl WorkbenchView {
    /// The view of the Change Sets tool window, once it was shown.
    pub fn change_sets_tool(&self) -> Option<Entity<ChangeSetsToolView>> {
        self.change_sets.tool.clone()
    }

    /// Reads the hybrid-mode switch beside the grant file in `dir` instead of the user's settings
    /// folder (`SPEC-0340` v8 behaviour 66).
    pub fn use_change_sets_settings(&mut self, dir: std::path::PathBuf) {
        self.change_sets.settings = Some(dir);
    }

    /// Shows or hides the Change Sets window (`FerrisIDEA.ChangeSets`); showing reads the sets.
    pub(super) fn toggle_change_sets_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.change_sets.shown {
            self.change_sets.shown = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let tool = match self.change_sets.tool.clone() {
            Some(tool) => tool,
            None => {
                let root = self.root.clone();
                let tool = cx.new(|cx| ChangeSetsToolView::new(root, cx));
                self.change_sets.tool = Some(tool.clone());
                tool
            }
        };
        let remote = self.files_elsewhere();
        let grant = match &self.change_sets.settings {
            Some(dir) => Some(dir.join(ferris_idea_core::GRANT_FILE)),
            None => crate::inbox_view::grant_file(cx),
        };
        tool.update(cx, |v, cx| {
            v.set_grant(grant);
            v.set_remote(remote, cx);
            v.refresh(cx);
        });
        self.change_sets.shown = true;
        window.focus(&tool.read(cx).focus(), cx);
        cx.notify();
    }
}
