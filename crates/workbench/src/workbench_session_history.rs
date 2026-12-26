//! The Session History tool window in the workbench (`SPEC-0344` v2 behaviour 17): showing and
//! hiding it, and reading the sessions again each time it is shown. The model is
//! [`crate::session_history_model`]; the view is [`crate::session_history_view`].

use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::session_history_view::SessionHistoryToolView;

/// The state of the Session History tool window in the workbench.
#[derive(Default)]
pub(super) struct SessionHistoryState {
    /// The window's view, made when it is first shown.
    pub(super) tool: Option<Entity<SessionHistoryToolView>>,
    /// Whether the window is shown.
    pub(super) shown: bool,
    /// The settings folder whose agent records apply, instead of the user's (checks).
    settings: Option<PathBuf>,
}

impl WorkbenchView {
    /// The view of the Session History tool window, once it was shown.
    pub fn session_history_tool(&self) -> Option<Entity<SessionHistoryToolView>> {
        self.session_history.tool.clone()
    }

    /// Reads the agents' records beside the grant file in `dir` instead of the user's settings.
    pub fn use_agent_settings(&mut self, dir: PathBuf) {
        self.session_history.settings = Some(dir);
    }

    /// The history folder beside the grant file in use.
    fn session_history_dir(&self, cx: &Context<Self>) -> Option<PathBuf> {
        let grant = match &self.session_history.settings {
            Some(dir) => Some(dir.join(ferris_idea_core::GRANT_FILE)),
            None => crate::inbox_view::grant_file(cx),
        };
        grant.map(|g| ferris_idea_core::session_history::history_dir(&g))
    }

    /// Shows or hides the Session History window (`FerrisIDEA.SessionHistory`); showing reads the
    /// sessions.
    pub(super) fn toggle_session_history_tool(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session_history.shown {
            self.session_history.shown = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let dir = self.session_history_dir(cx);
        let tool = match self.session_history.tool.clone() {
            Some(tool) => tool,
            None => {
                let root = self.root.clone();
                let tool = cx.new(|cx| SessionHistoryToolView::new(root, dir.clone(), cx));
                self.session_history.tool = Some(tool.clone());
                tool
            }
        };
        let remote = self.files_elsewhere();
        tool.update(cx, |v, cx| {
            v.set_dir(dir);
            v.set_remote(remote, cx);
            v.refresh(cx);
        });
        self.session_history.shown = true;
        window.focus(&tool.read(cx).focus(), cx);
        cx.notify();
    }
}
