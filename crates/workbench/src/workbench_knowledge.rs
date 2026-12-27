//! The Knowledge tool window in the workbench (`SPEC-0372` v1.3 behaviour 33): showing and hiding it,
//! and reading the records again each time it is shown. The model is
//! [`crate::knowledge_model`]; the view is [`crate::knowledge_view`].

use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::knowledge_view::KnowledgeToolView;

/// The state of the Knowledge tool window in the workbench.
#[derive(Default)]
pub(super) struct KnowledgeState {
    /// The window's view, made when it is first shown.
    pub(super) tool: Option<Entity<KnowledgeToolView>>,
    /// Whether the window is shown.
    pub(super) shown: bool,
    /// The settings folder whose knowledge graph applies, instead of the user's (checks).
    settings: Option<PathBuf>,
}

impl WorkbenchView {
    /// The view of the Knowledge tool window, once it was shown.
    pub fn knowledge_tool(&self) -> Option<Entity<KnowledgeToolView>> {
        self.knowledge.tool.clone()
    }

    /// Reads the knowledge graph beside the grant file in `dir` instead of the user's settings folder.
    pub fn use_knowledge_settings(&mut self, dir: PathBuf) {
        self.knowledge.settings = Some(dir);
    }

    /// Shows or hides the Knowledge window (`FerrisIDEA.Knowledge`); showing reads the records.
    pub(super) fn toggle_knowledge_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.knowledge.shown {
            self.knowledge.shown = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let grant = match &self.knowledge.settings {
            Some(dir) => Some(dir.join(ferris_idea_core::GRANT_FILE)),
            None => crate::inbox_view::grant_file(cx),
        };
        let tool = match self.knowledge.tool.clone() {
            Some(tool) => tool,
            None => {
                let root = self.root.clone();
                let tool = cx.new(|cx| KnowledgeToolView::new(root, grant.clone(), cx));
                self.knowledge.tool = Some(tool.clone());
                tool
            }
        };
        let remote = self.files_elsewhere();
        tool.update(cx, |v, cx| {
            v.set_grant(grant);
            v.set_remote(remote, cx);
            v.refresh(cx);
        });
        self.knowledge.shown = true;
        window.focus(&tool.read(cx).focus(), cx);
        cx.notify();
    }
}
