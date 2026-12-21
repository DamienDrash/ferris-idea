//! The latest refusal of the budget across agents, read from the agent log (`SPEC-0348` v9.8
//! behaviour 67), for the read-only view of the window. The refusals themselves are written by
//! [`super::budget`]; this reads them only.

use std::io::BufRead;
use std::path::Path;

use serde_json::Value;

/// One `budget` line of the agent log (behaviour 64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetRefusal {
    /// When, seconds since the epoch.
    pub time: u64,
    /// The hosted id, or the configured id of a refused start.
    pub agent: String,
    /// `start` or `prompt`.
    pub refused: String,
    /// The MCP caller whose budget was the reason.
    pub caller: Option<String>,
    /// Why, as the host said it.
    pub reason: String,
}

/// The newest `budget` line of the agent log of workspace `root`; `None` without one. Lines
/// that are no JSON or lack a field are passed over.
pub fn latest_refusal(root: &Path) -> Option<BudgetRefusal> {
    let file = std::fs::File::open(root.join(crate::permissions::AGENT_LOG)).ok()?;
    let mut latest = None;
    for line in std::io::BufReader::new(file).lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if v["action"] != "budget" {
            continue;
        }
        let text = |k: &str| v[k].as_str().map(str::to_owned);
        if let (Some(time), Some(agent), Some(refused), Some(reason)) = (
            v["time"].as_u64(),
            text("agent"),
            text("refused"),
            text("reason"),
        ) {
            latest = Some(BudgetRefusal {
                time,
                agent,
                refused,
                caller: text("caller"),
                reason,
            });
        }
    }
    latest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_budget_line_is_read() {
        let root = crate::agent_host::test_folder("ferris-idea-budget-refusal");
        assert_eq!(latest_refusal(&root), None);
        let lines = [
            r#"{"time":10,"agent":"a1","action":"budget","refused":"start","reason":"first"}"#,
            "not json",
            r#"{"time":11,"agent":"a2","action":"prompt","text":"x"}"#,
            r#"{"time":12,"agent":"a3","action":"budget","refused":"prompt","caller":"mcp:one","reason":"second"}"#,
            r#"{"time":13,"action":"budget"}"#,
        ];
        for l in lines {
            crate::log_agent_action(&root, &serde_json::from_str(l).unwrap_or(Value::Null))
                .unwrap();
        }
        assert_eq!(
            latest_refusal(&root),
            Some(BudgetRefusal {
                time: 12,
                agent: "a3".into(),
                refused: "prompt".into(),
                caller: Some("mcp:one".into()),
                reason: "second".into(),
            })
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
