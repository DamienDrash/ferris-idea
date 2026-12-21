//! The emergency stop and the rate limit at the one place every tool call passes (`SPEC-0367`
//! behaviours 3 and 7–9, ROADMAP M12.6). A call that would change something (its row in the
//! effect table names a change and it is no dry run) is refused before it runs while the person's
//! emergency stop holds, and when its client made [`CHANGES_PER_WINDOW`] such calls in the last
//! [`WINDOW`]. Both refusals start with `refused:`, so the call's line in the agent log says
//! `refused`. Reading is never refused here.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rmcp::ErrorData as McpError;
use serde_json::{Map, Value};

use crate::IdeServer;
use crate::effects;

/// Calls that change something one client may make in [`WINDOW`] (behaviour 7).
pub const CHANGES_PER_WINDOW: usize = 120;
/// The window of the rate limit.
pub const WINDOW: Duration = Duration::from_secs(60);
/// Tools that only stop something: the stop and the rate limit never refuse them (behaviour 3).
pub const STOP_TOOLS: &[&str] = &["agent_host_stop", "ui_driver_stop"];

/// The calls that changed something, per client, in the last window.
#[derive(Debug)]
pub struct Rate {
    limit: (usize, Duration),
    /// Set by the program that embeds the server; else the person's `[control]
    /// changes_per_minute` applies (v2 behaviour 14).
    fixed: bool,
    calls: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl Default for Rate {
    fn default() -> Self {
        Rate {
            limit: (CHANGES_PER_WINDOW, WINDOW),
            fixed: false,
            calls: Mutex::new(HashMap::new()),
        }
    }
}

impl Rate {
    /// A limit of `calls` per `per` and each client, whatever the person's file says.
    pub fn new(calls: usize, per: Duration) -> Self {
        Rate {
            limit: (calls, per),
            fixed: true,
            calls: Mutex::new(HashMap::new()),
        }
    }

    /// The clients with the calls that changed something in the last window (v2 behaviour 13).
    pub fn recent(&self, now: Instant) -> Vec<(String, usize)> {
        let per = self.limit.1;
        let calls = self.calls.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<(String, usize)> = calls
            .iter()
            .map(|(c, q)| {
                (
                    c.clone(),
                    q.iter().filter(|t| now.duration_since(**t) < per).count(),
                )
            })
            .filter(|(_, n)| *n > 0)
            .collect();
        out.sort();
        out
    }

    /// Counts a call of `client` at `now`, or answers why it is refused (behaviour 8); `person`
    /// is the person's limit per window, which applies unless the limit is fixed.
    fn take(&self, client: &str, now: Instant, person: Option<usize>) -> Result<(), String> {
        let (most, per) = match person.filter(|_| !self.fixed) {
            Some(n) => (n, self.limit.1),
            None => self.limit,
        };
        let mut calls = self.calls.lock().unwrap_or_else(|e| e.into_inner());
        let mine = calls.entry(client.to_owned()).or_default();
        while mine.front().is_some_and(|t| now.duration_since(*t) >= per) {
            mine.pop_front();
        }
        if mine.len() >= most {
            let wait = mine
                .front()
                .map_or(per, |t| per.saturating_sub(now.duration_since(*t)));
            return Err(format!(
                "rate_limit: `{client}` made {most} calls that change something in the last {} s; try again in {} s",
                per.as_secs(),
                wait.as_secs().max(1)
            ));
        }
        mine.push_back(now);
        Ok(())
    }
}

/// Whether the call of `tool` with `args` would change something.
pub fn changes(tool: &str, args: Option<&Map<String, Value>>) -> bool {
    effects::effect(tool).is_some_and(|e| !e.changes.is_empty() && !effects::is_dry_run(e, args))
}

impl IdeServer {
    /// Refuses the call before it runs while the emergency stop holds or `client` is over its
    /// limit (behaviours 3, 8).
    pub(crate) fn control_refusal(
        &self,
        tool: &str,
        args: Option<&Map<String, Value>>,
        client: &str,
    ) -> Option<McpError> {
        if STOP_TOOLS.contains(&tool) || !changes(tool, args) {
            return None;
        }
        let refuse = |why: String| Some(McpError::invalid_params(format!("refused: {why}"), None));
        if let Some(why) = self.permissions.file.as_deref().and_then(|f| {
            ferris_idea_core::agent_stop::refusal(&ferris_idea_core::agent_stop::files(f).0)
        }) {
            return refuse(why);
        }
        // v2 behaviour 14: the person's own limit per client.
        let person = ferris_idea_core::agent_limits::changes_per_minute(
            self.permissions.file.as_deref(),
            self.workspace.root(),
        ) as usize;
        self.change_rate
            .take(client, Instant::now(), Some(person))
            .err()
            .and_then(refuse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_counts_per_client_in_a_sliding_window() {
        let r = Rate::new(2, Duration::from_secs(60));
        let t = Instant::now();
        r.take("a", t, None).unwrap();
        r.take("a", t + Duration::from_secs(10), None).unwrap();
        let e = r.take("a", t + Duration::from_secs(20), None).unwrap_err();
        assert!(
            e.contains("made 2 calls that change something in the last 60 s; try again in 40 s"),
            "{e}"
        );
        r.take("b", t + Duration::from_secs(20), None).unwrap();
        r.take("a", t + Duration::from_secs(60), None).unwrap();
        assert!(changes(
            "create_file",
            Some(
                &serde_json::json!({"dry_run": false})
                    .as_object()
                    .unwrap()
                    .clone()
            )
        ));
        assert!(!changes("create_file", None), "a dry run changes nothing");
        assert!(!changes("read_file", None));
        assert_eq!(
            r.recent(t + Duration::from_secs(61)),
            vec![("a".into(), 2), ("b".into(), 1)]
        );
        // v2 behaviour 14: the person's limit applies unless the program fixed one.
        let person = Rate::default();
        person.take("c", t, Some(1)).unwrap();
        assert!(person.take("c", t, Some(1)).is_err());
        r.take("d", t, Some(0)).unwrap();
    }
}
