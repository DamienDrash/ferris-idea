//! The Memory tool window in the workbench (`SPEC-0343` v2 behaviour 17): showing and hiding it,
//! and reading the entries again each time it is shown. The model is [`crate::memory_model`]; the
//! view is [`crate::memory_view`].

use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::memory_view::MemoryToolView;

/// The state of the Memory tool window in the workbench.
#[derive(Default)]
pub(super) struct MemoryState {
    /// The window's view, made when it is first shown.
    pub(super) tool: Option<Entity<MemoryToolView>>,
    /// Whether the window is shown.
    pub(super) shown: bool,
    /// The settings folder whose memory applies, instead of the user's (checks).
    settings: Option<PathBuf>,
}

impl WorkbenchView {
    /// The view of the Memory tool window, once it was shown.
    pub fn memory_tool(&self) -> Option<Entity<MemoryToolView>> {
        self.memory.tool.clone()
    }

    /// Reads the memory beside the grant file in `dir` instead of the user's settings folder.
    pub fn use_memory_settings(&mut self, dir: PathBuf) {
        self.memory.settings = Some(dir);
    }

    /// Shows or hides the Memory window (`FerrisIDEA.Memory`); showing reads the entries.
    pub(super) fn toggle_memory_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.memory.shown {
            self.memory.shown = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let grant = match &self.memory.settings {
            Some(dir) => Some(dir.join(ferris_idea_core::GRANT_FILE)),
            None => crate::inbox_view::grant_file(cx),
        };
        let tool = match self.memory.tool.clone() {
            Some(tool) => tool,
            None => {
                let root = self.root.clone();
                let tool = cx.new(|cx| MemoryToolView::new(root, grant.clone(), cx));
                self.memory.tool = Some(tool.clone());
                tool
            }
        };
        let remote = self.files_elsewhere();
        tool.update(cx, |v, cx| {
            v.set_grant(grant);
            v.set_remote(remote, cx);
            v.refresh(cx);
        });
        self.memory.shown = true;
        window.focus(&tool.read(cx).focus(), cx);
        cx.notify();
    }
}
