//! Tools › Stop All Agents and Tools › Resume Agents (`SPEC-0367` behaviours 4–5): the person's
//! emergency stop of every agent, kept in the settings folder until the person lifts it. Only
//! these entries, the menu of the program's icon and the button of the overview set or lift it; no
//! MCP tool does.

use gpui::Context;

use super::WorkbenchView;

impl WorkbenchView {
    /// Sets (`stop`) or lifts the emergency stop and says so in the status bar.
    pub fn set_agents_stop(&mut self, stop: bool, cx: &mut Context<Self>) {
        let (Ok(said) | Err(said)) = crate::agents_unseen::change_stop(stop, cx);
        self.status = Some(said);
        cx.notify();
    }
}
