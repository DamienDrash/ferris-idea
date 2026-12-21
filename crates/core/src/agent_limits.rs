//! One read-only view of every limit on agents (`SPEC-0367` v2 behaviours 13–15, ROADMAP M12.6):
//! the emergency stop, the rate limit per MCP client and the budgets with their use and shares,
//! for Settings › Tools › AI Assistant › Agents and MCP `agent_limits`. Nothing here changes a
//! limit; the person sets them in `agent-host.toml` and with Tools › Stop All Agents.

use std::path::Path;

use serde_json::{Value, json};

use crate::agent_host::{self as host};
use crate::agent_stop;

/// Calls that change something one client may make per minute when the person set nothing
/// (`SPEC-0367` behaviour 7).
pub const CHANGES_PER_MINUTE_DEFAULT: u32 = 120;

/// The person's rate limit per client: `[control] changes_per_minute` of their file, else the
/// default (`SPEC-0367` v2 behaviour 14). A file with a problem keeps the default.
pub fn changes_per_minute(grant_file: Option<&Path>, root: &Path) -> u32 {
    grant_file
        .map(|g| host::load_host_config(&host::host_file(g), root))
        .and_then(|l| l.config.control.changes_per_minute)
        .unwrap_or(CHANGES_PER_MINUTE_DEFAULT)
}

/// The overview (`SPEC-0367` v2 behaviour 13): `clients` are the MCP clients with the calls that
/// changed something in the last minute, as the server counted them.
pub fn overview(grant_file: Option<&Path>, root: &Path, clients: &[(String, usize)]) -> Value {
    let stop = match grant_file {
        Some(g) => {
            let file = agent_stop::files(g).0;
            let since = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| serde_json::from_str::<agent_stop::Stopped>(&t).ok())
                .map(|s| crate::tickets::rfc3339(s.since));
            match agent_stop::refusal(&file) {
                Some(why) => json!({"holds": true, "since": since, "reason": why}),
                None => json!({"holds": false}),
            }
        }
        None => json!({"holds": false, "note": "no settings folder, so no stop can be set"}),
    };
    let per_minute = changes_per_minute(grant_file, root);
    // Near the limit: four fifths of it or more.
    let near: Vec<Value> = clients
        .iter()
        .filter(|(_, n)| *n * 5 >= per_minute as usize * 4)
        .map(|(c, n)| json!({"client": c, "changes_last_minute": n}))
        .collect();
    json!({
        "emergency_stop": stop,
        "rate_limit": {
            "changes_per_minute": per_minute,
            "clients_near_limit": near,
        },
        "budget": host::shared(root).budget_view(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0367 v2 AK-7: the overview shows the stop, the person's rate limit, the clients near
    /// it and the budget; a file with a problem keeps the default limit.
    #[test]
    fn the_overview_shows_every_limit() {
        let dir = crate::agent_host::test_folder("ferris-idea-agent-limits");
        let root = dir.join("ws");
        std::fs::create_dir_all(&root).unwrap();
        let grant = dir.join(crate::permissions::GRANT_FILE);
        let v = overview(
            Some(&grant),
            &root,
            &[("mcp:a".into(), 100), ("mcp:b".into(), 3)],
        );
        assert_eq!(v["emergency_stop"]["holds"], false);
        assert_eq!(v["rate_limit"]["changes_per_minute"], 120);
        assert_eq!(v["rate_limit"]["clients_near_limit"][0]["client"], "mcp:a");
        assert_eq!(
            v["rate_limit"]["clients_near_limit"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        std::fs::write(
            host::host_file(&grant),
            "[control]\nchanges_per_minute = 10\n[budget]\nsession_calls = 5\n",
        )
        .unwrap();
        agent_stop::set(&grant, "window", 1_800_000_000).unwrap();
        let v = overview(Some(&grant), &root, &[("mcp:b".into(), 8)]);
        assert_eq!(v["emergency_stop"]["holds"], true);
        assert!(
            v["emergency_stop"]["since"]
                .as_str()
                .unwrap()
                .starts_with("2027-")
        );
        assert_eq!(v["rate_limit"]["changes_per_minute"], 10);
        assert_eq!(v["rate_limit"]["clients_near_limit"][0]["client"], "mcp:b");
        assert_eq!(v["budget"]["session_calls"], 5);
        std::fs::write(
            host::host_file(&grant),
            "[control]\nchanges_per_minute = 0\n",
        )
        .unwrap();
        assert_eq!(changes_per_minute(Some(&grant), &root), 120);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
