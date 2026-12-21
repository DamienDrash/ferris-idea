//! Headless CLIs (`SPEC-0348` v9 behaviours 55–57, the project owner's decision of 2026-12-14, ADR-0013
//! rule 4 with its amendment): an agent that takes one prompt on its standard input and ends,
//! without ACP and without permission requests. It runs under stricter rules: its own worktree,
//! no Ferris IDEA tools, no vault values, and no network unless the person lists exact host names,
//! reached over HTTPS only through the allowlist proxy, with every connection logged.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::AgentDef;

/// Most host names in `[agent.adapter.headless] hosts` (behaviour 56).
pub const MAX_HOSTS: usize = 64;

/// Most connections a headless agent may ask for: the proxy keeps 1000 decisions, so more could
/// not all be logged (behaviour 57).
pub const MAX_CONNECTIONS: usize = 900;

/// The `[agent.adapter.headless]` table (behaviour 55).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadlessSettings {
    /// Exact host names it may reach over HTTPS; empty: no network (behaviour 56).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
}

/// Whether `name` is an exact host name: at least two labels of letters, digits and `-`, no
/// wildcard, port, address, URL or path (behaviour 56).
pub fn exact_host(name: &str) -> bool {
    let labels: Vec<&str> = name.split('.').collect();
    name.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        // A dotted address such as 10.0.0.1 is all digits.
        && !labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit()))
}

/// Checks a headless agent's table when the file is read (behaviours 55, 56); `ide_tools` says
/// whether the file lists it for Ferris IDEA's tools.
pub fn check(def: &AgentDef, ide_tools: bool) -> Result<(), String> {
    let Some(h) = def.adapter.confined() else {
        return Ok(());
    };
    let id = &def.id;
    // A terminal agent falls under the same rule (v9.4 behaviour 60).
    let (is, table, behaviour) = if def.adapter.terminal.is_some() {
        ("a terminal agent", "terminal", 60)
    } else {
        ("a headless CLI", "headless", 55)
    };
    let problem = |what: &str| {
        Err(format!(
            "agent `{id}` is {is}: {what} (SPEC-0348 behaviour {behaviour})"
        ))
    };
    if def.adapter.headless.is_some() && def.adapter.terminal.is_some() {
        return problem(
            "`[agent.adapter.headless]` and `[agent.adapter.terminal]` exclude each other",
        );
    }
    if !def.worktree {
        return problem("it works only in its own worktree, so `worktree = false` is not allowed");
    }
    if ide_tools {
        return problem("it never gets Ferris IDEA's tools, so `ide_tools` cannot name it");
    }
    if !def.env_from_vault.is_empty() {
        return problem("it never gets values from the vault, so `env_from_vault` is not allowed");
    }
    if !def.sandbox.hosts.is_empty() || def.sandbox.listen_loopback {
        return problem(&format!(
            "its network is `[agent.adapter.{table}] hosts` only, so `sandbox.hosts` and `sandbox.listen_loopback` are not allowed"
        ));
    }
    let a = &def.adapter;
    if !a.declares.is_empty() || a.tool_kinds.is_some() || a.budget_micros.is_some() {
        return problem(&format!(
            "its `[agent.adapter]` may only `deny` besides `{table}`"
        ));
    }
    if h.hosts.len() > MAX_HOSTS {
        return problem(&format!("`{table}.hosts` lists at most {MAX_HOSTS} hosts"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for name in &h.hosts {
        if !exact_host(name) {
            return problem(&format!(
                "`{name}` in `{table}.hosts` is no exact host name (no wildcard, port, address or URL)"
            ));
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return problem(&format!("`{name}` is listed twice in `{table}.hosts`"));
        }
    }
    Ok(())
}

/// The agent-log lines of the proxy's `decisions` of the hosted agent `id` (behaviour 57).
pub fn connection_lines(
    id: &str,
    decisions: &[ferris_idea_sandbox::proxy::Decision],
    time: u64,
) -> Vec<Value> {
    decisions
        .iter()
        .map(|d| {
            json!({
                "time": time,
                "agent": id,
                "action": "network",
                "destination": d.destination,
                "allowed": d.allowed,
                "reason": d.reason,
            })
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests;
