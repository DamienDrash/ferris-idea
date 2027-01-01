//! The agents on the computer of a remote project (`SPEC-0393` behaviour 31): over SSH they end with
//! the window, so the questions before closing and quitting name them. A paired computer's go on
//! there and are not asked for.

use std::time::{Duration, Instant};

use ferris_idea_core::agent_host;
use ferris_idea_remote::{ConnState, HostSpec, LiveProject};
use ferris_idea_session::ErrorCode;
use gpui::Context;
use serde_json::{Value, json};

use super::WorkbenchView;
use crate::agents_view::hosted_words;
use crate::close_model::project_name;

/// How often the host is asked.
const EVERY: Duration = Duration::from_secs(3);
/// How long it may take to answer.
const ANSWER: Duration = Duration::from_secs(10);

/// What the host last said of its agents at work.
#[derive(Default)]
pub(super) struct HostAgents {
    /// Each named with its state. Kept while the connection is broken: they go on for a while.
    names: Vec<String>,
    asked: Option<Instant>,
    asking: bool,
    /// The host has no answer to this: it is not asked again.
    unknown: bool,
}

/// Whether what runs on `host` ends with the window.
fn ends_with_the_window(host: &str) -> bool {
    host != ferris_idea_remote::local::LOCAL
        && !matches!(HostSpec::parse(host), Ok(HostSpec::Paired { .. }))
}

/// The agents in the host's answer, as the questions name them.
fn named(answer: &Value) -> Vec<String> {
    let all = answer["agents"].as_array().into_iter().flatten();
    // Foreign data: bounded and without control codes.
    all.take(100)
        .filter_map(|a| {
            let id: String = a["id"].as_str()?.chars().take(64).collect();
            let id = ferris_idea_core::ai_sessions::clean(&id).replace(['\n', '\t'], " ");
            let state = agent_host::AgentState::ALL
                .into_iter()
                .find(|s| a["state"] == s.name())?;
            Some(hosted_words(&id, state))
        })
        .collect()
}

fn ask(live: &LiveProject) -> Result<Vec<String>, ErrorCode> {
    let answer = live.host_call("agent.at_work", json!({}), ANSWER);
    answer.map(|v| named(&v)).map_err(|e| e.code)
}

impl WorkbenchView {
    /// Asks the host of this window now and then which agents are at work there.
    pub(super) fn follow_host_agents(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let due = r.agents.asked.is_none_or(|at| at.elapsed() >= EVERY);
        if !due
            || r.agents.asking
            || r.agents.unknown
            || !matches!(r.live.state(), ConnState::Connected { .. })
            || !ends_with_the_window(&r.live.host())
        {
            return;
        }
        r.agents.asking = true;
        let live = r.live.clone();
        let task = cx.background_executor().spawn(async move { ask(&live) });
        cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, _| {
                let Some(r) = this.remote_project.as_mut() else {
                    return;
                };
                r.agents.asking = false;
                r.agents.asked = Some(Instant::now());
                match answer {
                    Ok(names) => r.agents.names = names,
                    Err(code) => r.agents.unknown = code == ErrorCode::NotFound,
                }
            });
        })
        .detach();
    }

    /// The agents at work on the host that end with this window, each with project and host.
    pub fn agents_ending_on_host(&self) -> Vec<String> {
        let Some(r) = &self.remote_project else {
            return Vec::new();
        };
        let (folder, host) = (r.live.folder(), r.live.host());
        let project = project_name(folder.as_ref());
        let names = r.agents.names.iter();
        names
            .map(|name| format!("{project} ({host}): {name}"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0393 behaviour 31.
    #[test]
    fn only_agents_that_end_with_the_window_are_asked_for() {
        assert!(ends_with_the_window("build.example"));
        assert!(!ends_with_the_window("paired://host:47100"));
        assert!(!ends_with_the_window(ferris_idea_remote::local::LOCAL));
    }

    #[test]
    fn the_hosts_words_are_bounded_and_plain() {
        let answer = json!({"agents": [
            {"id": "a\u{1b}[31m\nb", "state": "working"},
            {"id": "x".repeat(500), "state": "waiting_for_approval"},
            {"id": "c", "state": "made up"},
        ]});
        let names = named(&answer);
        assert_eq!(names[0], "agent \"a b\" (working)");
        assert!(names[1].len() < 120 && names.len() == 2, "{names:?}");
    }
}
