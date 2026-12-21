//! The tiles of `SPEC-0351` v2 (behaviours 13–19): `flow` from the work items' event logs,
//! `agents` from the session history, `pull_requests` from the snapshot of a connected GitHub
//! repository, weekly series, and the tool `cockpit_settings` for the person's choice of tiles,
//! period, deployment tags, thresholds and repository.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::cockpit_settings::{self as cs, CockpitSettings, GitHub, Threshold};
use ferris_idea_core::session_history;
use ferris_idea_core::tickets::flow;

use super::{DAY, Inputs, PERIOD_DAYS, Source, TILES, Tile, median};
use crate::effects::{Change, Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The row of `cockpit_settings` in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("cockpit_settings", &[Change::Settings], Dry::DryRun(true), &[], &[crate::effects::SETTINGS]),
];

/// The group of `cockpit_settings` (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("cockpit_settings", crate::groups::Group::Ide)];

/// `cockpit_settings` answers no text from outside (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("cockpit_settings", &[])];

/// Oldest pull requests named (behaviour 15).
pub const OLDEST_NAMED: usize = 10;

// ---------------------------------------------------------------------------------------------
// Flow (behaviour 13)
// ---------------------------------------------------------------------------------------------

/// The `flow` tile (behaviour 13).
pub fn flow_tile(i: &Inputs<'_>) -> Tile {
    let mut tile = Tile::new(
        "flow",
        "Flow",
        &[
            ("throughput", "items that reached done in the period"),
            (
                "throughput_per_week",
                "throughput divided by the period's weeks",
            ),
            (
                "lead_time_median",
                "median seconds from an item's creation to done, items done in the period",
            ),
            (
                "cycle_time_median",
                "median seconds from an item's first entry into in_progress to done, items done in the period",
            ),
            (
                "wip",
                "items in assigned, in_progress or in_review at as_of, oldest first, with the seconds since they entered that state",
            ),
            (
                "blocked",
                "items in blocked at as_of, oldest first, with their age",
            ),
            (
                "blocked_seconds",
                "seconds items spent in blocked inside the period",
            ),
            (
                "flow_efficiency",
                "time in in_progress divided by cycle time over the items done in the period, per cent",
            ),
            ("incidents", "items of kind incident created in the period"),
            (
                "unverified",
                "items whose state does not follow from their event log; left out of every other value",
            ),
        ],
    );
    let Some((store, tickets)) = i.tickets else {
        return tile.lacking("no settings folder is known, so there is no ticket store");
    };
    tile.sources.push(Source {
        kind: "ticket store",
        path: store.display().to_string(),
        time: tickets
            .iter()
            .flat_map(|t| t.events.iter().map(|e| e.time))
            .filter(|&t| t <= i.as_of)
            .max(),
    });
    if tickets.iter().all(|t| t.item.created > i.as_of) {
        return tile.lacking("the ticket store has no item up to as_of");
    }
    let f = flow::flow(tickets, i.start(), i.as_of);
    let mut notes = Vec::new();
    if f.throughput == 0 {
        notes.push("no item reached done in the period, so lead and cycle time have no median");
    }
    tile.values = json!({
        "throughput": f.throughput,
        "throughput_per_week": f.throughput_per_week,
        "lead_time_median": f.lead_time_median,
        "cycle_time_median": f.cycle_time_median,
        "wip": f.wip.iter().take(flow::NAMED_MAX).collect::<Vec<_>>(),
        "wip_count": f.wip.len(),
        "blocked": f.blocked.iter().take(flow::NAMED_MAX).collect::<Vec<_>>(),
        "blocked_count": f.blocked.len(),
        "blocked_seconds": f.blocked_seconds,
        "flow_efficiency": f.flow_efficiency,
        "incidents": f.incidents,
        "unverified": f.unverified,
        "notes": notes,
    });
    tile
}

// ---------------------------------------------------------------------------------------------
// Agents (behaviour 14)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Serialize)]
struct ClientCounts {
    sessions: u64,
    tool_calls: u64,
    errors: u64,
    refused: u64,
    gates_failed: u64,
}

fn sessions_in(
    i: &Inputs<'_>,
    dir: &Path,
    start: u64,
    end: u64,
) -> Vec<session_history::SessionSummary> {
    session_history::list_sessions(dir, i.root, 0, 100_000)
        .sessions
        .into_iter()
        .filter(|s| {
            let t = s.started / 1000;
            t > start && t <= end
        })
        .collect()
}

/// The `agents` tile (behaviour 14).
pub fn agents_tile(i: &Inputs<'_>) -> Tile {
    let mut tile = agents_history(i);
    // The open inbox items and the waiting approvals count with or without a session in the
    // period (SPEC-0351 v3, v4 behaviour 26).
    if let Some(values) = tile.values.as_object_mut() {
        values.insert("inbox_open".into(), json!(i.inbox_open));
        values.insert("waiting_approvals".into(), json!(i.waiting_approvals));
        // The success rate comes from the change sets, with or without a session (v8
        // behaviour 44).
        super::success::add_success(i, values, &mut tile.sources);
    }
    // The budget has its own period (v5 behaviour 30).
    if let Some(b) = i.budget {
        super::costs::add_budget(i, i.sessions, b, &mut tile.values);
    }
    tile
}

fn agents_history(i: &Inputs<'_>) -> Tile {
    let mut tile = Tile::new(
        "agents",
        "Agents",
        &[
            (
                "sessions",
                "agent sessions of this project started in the period",
            ),
            ("tool_calls", "their tool calls"),
            ("errors", "their tool calls that ended in an error"),
            (
                "refused",
                "their tool calls refused for a missing right or a person's Deny",
            ),
            ("gates_failed", "their check gates that failed"),
            (
                "cost",
                "the cost events of these sessions per currency in micro-units: priced (a price Ferris IDEA knows), estimated (the agent's own estimate), not_billed (the agent says the step is not billed per token); currencies are never added or converted",
            ),
            ("input_tokens", "input tokens of the cost events"),
            ("output_tokens", "output tokens of the cost events"),
            (
                "unpriced_steps",
                "cost events without a price, or with a price but no currency",
            ),
            (
                "budget",
                "the project's budget: amount, currency, period (week from Monday or calendar month, UTC) and its start, spent (priced and estimated costs of that currency in the budget's period, not the not-billed ones), share in per cent, whether estimates count, and how many other currencies it does not see; a budget never limits an agent",
            ),
            ("budget_share", "the budget's share spent, in per cent"),
            (
                "by_client",
                "the same counts per client, by the client's name without its version",
            ),
            (
                "waiting_approvals",
                "approval requests the agent sessions of this project wait for now in this process (SPEC-0363)",
            ),
            (
                "success",
                "the change sets whose last event lies in the period, by their outcome as of the time computed at: kept (a file applied, none undone), rejected (only rejected files), undone (a file rolled back), open (nothing decided); rate is kept of kept, rejected and undone in per cent, null without a decided set; by_agent the same per agent, by the set's agent without its version",
            ),
            (
                "success_rate",
                "the success rate of all agents, in per cent; null without a decided change set",
            ),
            (
                "inbox_open",
                "open items of the agent inbox (SPEC-0363): what agents need from or hand to the person, without the dismissed and the seen ones",
            ),
        ],
    );
    let Some(dir) = i.sessions else {
        return tile.lacking("no settings folder is known, so there is no session history");
    };
    let sessions = sessions_in(i, dir, i.start(), i.as_of);
    tile.sources.push(Source {
        kind: "session history",
        path: session_history::workspace_dir(dir, i.root)
            .display()
            .to_string(),
        time: sessions.iter().map(|s| s.ended / 1000).max(),
    });
    if sessions.is_empty() {
        return tile.lacking("no agent session of this project started in the period");
    }
    let mut all = ClientCounts::default();
    let mut by: BTreeMap<String, ClientCounts> = BTreeMap::new();
    for s in &sessions {
        let name = s
            .client
            .split_whitespace()
            .next()
            .unwrap_or("unknown")
            .to_owned();
        for c in [&mut all, by.entry(name).or_default()] {
            c.sessions += 1;
            c.tool_calls += s.tool_calls;
            c.errors += s.errors;
            c.refused += s.refused;
            c.gates_failed += s.gates_failed;
        }
    }
    tile.values = json!({
        "sessions": all.sessions,
        "tool_calls": all.tool_calls,
        "errors": all.errors,
        "refused": all.refused,
        "gates_failed": all.gates_failed,
        "by_client": by,
    });
    super::costs::add_costs(i, dir, &sessions, &mut tile.values);
    tile
}

// ---------------------------------------------------------------------------------------------
// Pull requests (behaviour 15)
// ---------------------------------------------------------------------------------------------

/// One open pull request of a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pull {
    /// Its number.
    pub number: u64,
    /// Its title, untrusted text.
    pub title: String,
    /// Whether it is a draft.
    pub draft: bool,
    /// Its author's login.
    pub author: String,
    /// Created, seconds since the epoch.
    pub created: u64,
}

/// The open pull requests as fetched (behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// `owner/name`.
    pub repository: String,
    /// When they were fetched, seconds since the epoch.
    pub fetched: u64,
    /// The open pull requests.
    pub pulls: Vec<Pull>,
}

/// The snapshot file of the project at `root` in the cache folder `cache` (behaviour 15).
pub fn snapshot_file(cache: &Path, root: &Path) -> PathBuf {
    use sha2::{Digest, Sha256};
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let hash = Sha256::digest(root.to_string_lossy().as_bytes());
    let hex: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    cache
        .join("cockpit")
        .join(format!("pull-requests-{hex}.json"))
}

/// The `pull_requests` tile (behaviour 15).
pub fn pull_requests_tile(i: &Inputs<'_>) -> Tile {
    let mut tile = Tile::new(
        "pull_requests",
        "Open pull requests",
        &[
            (
                "open",
                "open pull requests of the connected repository at the snapshot's time",
            ),
            ("drafts", "of them drafts"),
            (
                "age_median",
                "median seconds from creation to the snapshot's time",
            ),
            ("oldest", "the ten oldest: number, age in seconds, draft"),
            ("repository", "the connected GitHub repository"),
            (
                "fetched",
                "when the snapshot was fetched; the cockpit shows the last snapshot when offline",
            ),
        ],
    );
    let Some(github) = i.github else {
        return tile.lacking("no connected service: connect a GitHub repository in the cockpit's settings (off by default)");
    };
    let Some(file) = i.pull_snapshot else {
        return tile.lacking("no cache folder is known for the snapshot");
    };
    let read: Option<Snapshot> = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let Some(snap) = read.filter(|s| s.repository == github.repository && s.fetched <= i.as_of)
    else {
        return tile.lacking(format!(
            "{} has not been fetched up to as_of; Refresh fetches it",
            github.repository
        ));
    };
    tile.sources.push(Source {
        kind: "GitHub snapshot",
        path: file.display().to_string(),
        time: Some(snap.fetched),
    });
    let ages: Vec<u64> = snap
        .pulls
        .iter()
        .map(|p| snap.fetched.saturating_sub(p.created))
        .collect();
    let mut oldest: Vec<&Pull> = snap.pulls.iter().collect();
    oldest.sort_by_key(|p| (p.created, p.number));
    tile.values = json!({
        "repository": snap.repository,
        "fetched": snap.fetched,
        "open": snap.pulls.len(),
        "drafts": snap.pulls.iter().filter(|p| p.draft).count(),
        "age_median": median(ages),
        "oldest": oldest.iter().take(OLDEST_NAMED).map(|p| json!({
            "number": p.number,
            "title": p.title,
            "draft": p.draft,
            "age": snap.fetched.saturating_sub(p.created),
        })).collect::<Vec<_>>(),
    });
    tile
}

// ---------------------------------------------------------------------------------------------
// Series (behaviour 19)
// ---------------------------------------------------------------------------------------------

/// The week starts of the period, oldest first, with each week's end (the last ends at as_of).
fn weeks(i: &Inputs<'_>) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut ws = i.start();
    while ws < i.as_of {
        let we = (ws + 7 * DAY).min(i.as_of);
        out.push((ws, we));
        ws = we;
    }
    out
}

/// The weekly series of `tile` (behaviour 19); `None` for a tile without one.
pub fn series(i: &Inputs<'_>, tile: &str) -> Option<Value> {
    let weeks = weeks(i);
    let week_inputs = |ws: u64, we: u64| Inputs {
        as_of: we,
        period_days: u32::try_from((we - ws).div_ceil(DAY)).unwrap_or(7).max(1),
        ..i.clone()
    };
    match tile {
        "tests" => Some(json!(weeks.iter().map(|&(ws, we)| {
            let t = super::tests_tile(&week_inputs(ws, we));
            let runs = t.values.get("runs_in_period").and_then(Value::as_u64).unwrap_or(0);
            let green = t.values.get("green_runs_in_period").and_then(Value::as_u64).unwrap_or(0);
            json!({"week_start": ws, "green_share": (runs > 0).then(|| super::round2(green as f64 / runs as f64))})
        }).collect::<Vec<_>>())),
        "flow" => {
            let (_, tickets) = i.tickets?;
            Some(json!(flow::weekly(tickets, i.start(), i.as_of)))
        }
        "agents" => {
            let dir = i.sessions?;
            let all = sessions_in(i, dir, i.start(), i.as_of);
            let cost = super::costs::weekly(i, dir, &all, &weeks).ok();
            Some(json!(weeks.iter().enumerate().map(|(n, &(ws, we))| {
                let s = sessions_in(i, dir, ws, we);
                let mut point = json!({
                    "week_start": ws,
                    "sessions": s.len(),
                    "tool_calls": s.iter().map(|x| x.tool_calls).sum::<u64>(),
                });
                if let Some(c) = &cost {
                    point["cost"] = json!(c[n]);
                }
                point
            }).collect::<Vec<_>>()))
        }
        "databases" => super::databases::weekly(i, &weeks),
        "delivery" => Some(json!(weeks.iter().map(|&(ws, we)| {
            let t = super::delivery_tile(&week_inputs(ws, we));
            let n = t.values.get("deployments").and_then(Value::as_array).map(Vec::len);
            json!({"week_start": ws, "deployments": n})
        }).collect::<Vec<_>>())),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// cockpit_settings (behaviours 17, 20)
// ---------------------------------------------------------------------------------------------

/// A threshold in tool arguments.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThresholdArg {
    /// A hint when the value is below it.
    pub min: Option<f64>,
    /// A hint when the value is above it.
    pub max: Option<f64>,
}

/// The connected GitHub repository in tool arguments.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GitHubArg {
    /// `owner/name`; "" disconnects.
    pub repository: String,
    /// The name of the keychain entry that holds the token (never the token itself).
    pub keychain_entry: Option<String>,
}

/// Arguments of `cockpit_settings`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CockpitSettingsArgs {
    /// The tiles in their order; [] shows all.
    pub tiles: Option<Vec<String>>,
    /// The period in days, 1 to 365; 0 goes back to the default (30).
    pub period_days: Option<u32>,
    /// The tag pattern of deployments; "" goes back to the default (`v*`).
    pub deploy_tags: Option<String>,
    /// Thresholds by value name (tests.green_share, coverage.line_coverage_percent,
    /// dependencies.affected, delivery.change_failure_rate, flow.wip, flow.blocked,
    /// flow.cycle_time_median, flow.throughput_per_week, agents.errors, pull_requests.open,
    /// pull_requests.age_median, databases.slow, databases.failed, databases.run_time_median); a
    /// value without min and max removes its threshold.
    pub thresholds: Option<BTreeMap<String, ThresholdArg>>,
    /// The run time from which a statement counts as slow on the databases tile, 1 to 600000
    /// milliseconds; 0 goes back to the default (1000).
    pub slow_ms: Option<u32>,
    /// The project's budget: {amount (above 0, at most 1000000, 2 decimal places), currency
    /// (three capital letters such as EUR), period (week or month)}; null removes it. A budget
    /// only informs; it never limits an agent.
    pub budget: Option<Value>,
    /// The GitHub repository of the pull request tile.
    pub github: Option<GitHubArg>,
    /// Default true: only answer what would be saved; false needs the `settings` right.
    pub dry_run: Option<bool>,
}

/// Applies `args` to `s` (behaviours 17, 18, 20).
pub fn change_settings(
    s: &mut CockpitSettings,
    args: &CockpitSettingsArgs,
) -> Result<bool, String> {
    let before = s.clone();
    if let Some(tiles) = &args.tiles {
        for t in tiles {
            if !TILES.contains(&t.as_str()) {
                return Err(format!("unknown tile `{t}`: one of {}", TILES.join(", ")));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        s.tiles = tiles.iter().filter(|t| seen.insert(*t)).cloned().collect();
    }
    if let Some(d) = args.period_days {
        if d != 0 && !(PERIOD_DAYS.0..=PERIOD_DAYS.1).contains(&d) {
            return Err(format!(
                "period_days is {} to {}, or 0 for the default",
                PERIOD_DAYS.0, PERIOD_DAYS.1
            ));
        }
        s.period_days = (d != 0).then_some(d);
    }
    if let Some(t) = &args.deploy_tags {
        let t = t.trim();
        if t.len() > 100
            || t.starts_with('-')
            || t.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(
                "deploy_tags is a tag pattern of 1 to 100 characters without spaces".into(),
            );
        }
        s.deploy_tags = (!t.is_empty()).then(|| t.to_owned());
    }
    if let Some(th) = &args.thresholds {
        for (name, t) in th {
            if t.min.is_none() && t.max.is_none() {
                s.thresholds.remove(name);
            } else {
                s.thresholds.insert(
                    name.clone(),
                    Threshold {
                        min: t.min,
                        max: t.max,
                    },
                );
            }
        }
    }
    if let Some(ms) = args.slow_ms {
        s.slow_ms = (ms != 0).then_some(ms);
    }
    match &args.budget {
        None => {}
        Some(Value::Null) => s.budget = None,
        Some(b) => {
            let amount = b.get("amount").and_then(Value::as_f64);
            let currency = b.get("currency").and_then(Value::as_str);
            let period = b.get("period").and_then(Value::as_str);
            let (Some(amount), Some(currency), Some(period)) = (amount, currency, period) else {
                return Err("`budget` is {amount, currency, period} or null".into());
            };
            s.budget = Some(cs::Budget::new(amount, currency, period)?);
        }
    }
    if let Some(g) = &args.github {
        s.github = if g.repository.trim().is_empty() {
            None
        } else {
            Some(GitHub {
                repository: g.repository.trim().to_owned(),
                keychain_entry: g.keychain_entry.clone().unwrap_or_default(),
            })
        };
    }
    s.check()?;
    Ok(*s != before)
}

#[tool_router(router = cockpit_settings_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Your choice for this project's cockpit (SPEC-0351 v2), kept beside your settings, never in the project: `tiles` in their order, `period_days`, `deploy_tags`, `thresholds` per value ({min, max}; a value beyond gives a hint in project_cockpit and on the tile in the window), `slow_ms` (from when a statement counts as slow on the databases tile, 1 to 600000 ms), `budget` ({amount, currency, period: week|month} or null; the agents tile answers what was spent of it, a hint at 100 % unless agents.budget_share has its own threshold; it never limits an agent) and `github` (repository `owner/name` and the name of the keychain entry with a token; the token itself is never stored or answered). Without arguments it answers the saved choice. Dry run unless dry_run=false, which needs the `settings` right."
    )]
    async fn cockpit_settings(
        &self,
        Parameters(args): Parameters<CockpitSettingsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let grant = self.permissions.file.clone().ok_or_else(|| {
            McpError::invalid_params(
                "no settings folder is known, so there are no cockpit settings",
                None,
            )
        })?;
        let file = cs::cockpit_file(&grant);
        let root = self.workspace.root();
        let (mut s, problem) = cs::load(&file, root);
        let changed =
            change_settings(&mut s, &args).map_err(|e| McpError::invalid_params(e, None))?;
        let dry_run = args.dry_run.unwrap_or(true);
        if changed && !dry_run {
            self.require(Grant::Settings).await?;
            cs::save(&file, root, &s).map_err(|e| McpError::internal_error(e, None))?;
        }
        json_result(json!({
            "settings": s,
            "changed": changed,
            "dry_run": dry_run,
            "file": file,
            "tiles_available": TILES,
            "threshold_values": cs::THRESHOLD_VALUES,
            "problems": problem.into_iter().collect::<Vec<_>>(),
        }))
    }
}
