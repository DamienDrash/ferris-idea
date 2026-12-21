//! Tools › Stop All Agents and Tools › Resume Agents (`SPEC-0367` behaviours 4–5): the person's
//! emergency stop of every agent, kept in the settings folder until the person lifts it. Only
//! these menu items set or lift it; no MCP tool does.

use gpui::Context;

use super::WorkbenchView;

impl WorkbenchView {
    /// Sets (`stop`) or lifts the emergency stop and says so in the status bar.
    pub fn set_agents_stop(&mut self, stop: bool, cx: &mut Context<Self>) {
        let Some(grant) = crate::inbox_view::grant_file(cx) else {
            self.status =
                Some("No settings folder is known, so the agents cannot be stopped".into());
            cx.notify();
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let done = if stop {
            ferris_idea_core::agent_stop::set(&grant, "window", now)
        } else {
            ferris_idea_core::agent_stop::lift(&grant, "window", now)
        };
        // Every host of every project follows the file and stops its agents within half a
        // second (`watch_stop` at project open).
        self.status = Some(match (stop, done) {
            (true, Ok(())) => "All agents stopped: none starts, and nothing an agent would change is done until you resume them".into(),
            (false, Ok(())) => "Agents resumed".into(),
            (_, Err(e)) => format!("The emergency stop could not be changed: {e}"),
        });
        cx.notify();
    }
}
