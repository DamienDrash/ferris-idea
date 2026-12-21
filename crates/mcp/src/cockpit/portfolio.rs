//! The portfolio (`SPEC-0351` v6 behaviours 37–42): one row of main values and the hint count
//! per project of the person's list, each computed with that project's own saved cockpit. Over
//! MCP an agent sees only its own workspace's row, unless it asks for `scope: all` and the person
//! granted it the right `portfolio` (off by default): then every row, by folder name, without
//! the texts of the other projects.

use std::path::{Path, PathBuf};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::cockpit_settings::{self as cs, PORTFOLIO_VALUES};
use ferris_idea_core::tickets::across::blocked_by_other_projects;

use super::{Call, PERIOD_DAYS, compute_saved, unix_time};
use crate::effects::{Change, Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The row of `portfolio` in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("portfolio", &[Change::Settings], Dry::DryRun(true), &[], &[crate::effects::SETTINGS, crate::effects::PORTFOLIO]),
];

/// The group of `portfolio` (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("portfolio", crate::groups::Group::Ide)];

/// `portfolio` answers values computed from the project's files and records.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[(
    "portfolio",
    &[
        crate::untrusted::Source::Files,
        crate::untrusted::Source::Git,
        crate::untrusted::Source::Records,
    ],
)];

/// A project's name in a row: its folder's name.
pub fn name_of(root: &Path) -> String {
    root.file_name().map_or_else(
        || root.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The row of one project (behaviour 38).
pub fn row(grant_file: &Path, root: &Path, history: Option<&Path>, as_of: u64) -> Value {
    let name = name_of(root);
    if !root.is_dir() {
        return json!({"project": name, "missing": "Folder not found", "values": {}, "reasons": {}, "hints": null});
    }
    let (saved, _) = cs::load(&cs::cockpit_file(grant_file), root);
    let call = Call {
        as_of,
        period_days: saved
            .period_days
            .unwrap_or(PERIOD_DAYS.2)
            .clamp(PERIOD_DAYS.0, PERIOD_DAYS.1),
        deploy_tags: saved.deploy_tags.clone().unwrap_or_else(|| "v*".into()),
        tiles: Vec::new(),
        series: false,
        saved,
    };
    let answer = compute_saved(Some(grant_file), root, history, &call);
    let tiles = answer["tiles"].as_array().cloned().unwrap_or_default();
    let mut values = Map::new();
    let mut reasons = Map::new();
    for key in PORTFOLIO_VALUES {
        // Counted from the project's own tickets, not a tile (SPEC-0373 behaviour 17).
        if key == "tasks.blocked_by_other_projects" {
            match blocked_by_other_projects(grant_file, root, as_of) {
                Ok(n) => values.insert(key.to_owned(), json!(n)),
                Err(e) => {
                    reasons.insert(key.to_owned(), json!(e));
                    values.insert(key.to_owned(), Value::Null)
                }
            };
            continue;
        }
        let (tile, value) = key.split_once('.').unwrap_or((key, key));
        let t = tiles.iter().find(|t| t["id"] == tile);
        let v = t.map(|t| &t["values"][value]).filter(|v| v.is_number());
        values.insert(key.to_owned(), v.cloned().unwrap_or(Value::Null));
        if v.is_none() {
            let why = t
                .and_then(|t| t["reason"].as_str())
                .unwrap_or("the tile has no such value")
                .to_owned();
            reasons.insert(key.to_owned(), json!(why));
        }
    }
    json!({
        "project": name,
        "values": values,
        "reasons": reasons,
        "hints": answer["hints"].as_array().map_or(0, Vec::len),
    })
}

/// The portfolio for the window: every listed project's row, now (behaviours 38, 39).
pub fn for_window(grant_file: &Path, history: Option<&Path>) -> Value {
    let file = cs::cockpit_file(grant_file);
    let projects = cs::load_portfolio(&file);
    let as_of = unix_time();
    json!({
        "as_of": as_of,
        "values": PORTFOLIO_VALUES,
        "rows": projects.iter().map(|p| row(grant_file, p, history, as_of)).collect::<Vec<_>>(),
        "projects": projects,
    })
}

/// Arguments of `portfolio`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PortfolioArgs {
    /// The time computed at, seconds since the Unix epoch; default now.
    pub as_of: Option<u64>,
    /// Adds this server's workspace to the person's portfolio.
    pub add_this_project: Option<bool>,
    /// Removes this server's workspace from the person's portfolio.
    pub remove_this_project: Option<bool>,
    /// Default true: only answer what would be saved; false needs the `settings` right.
    pub dry_run: Option<bool>,
    /// `own` (default): this workspace's row; `all`: every row, needs the `portfolio` right.
    pub scope: Option<String>,
}

/// Another project's row as an agent with the right `portfolio` sees it: the numbers and the
/// hint count only. The reasons are texts of that project (an error may quote a file or a
/// connection), so they are left out; a folder name that looks like a secret is not shown either
/// (v7 behaviour 40, rule 12).
fn other_row(mut row: Value, index: usize) -> Value {
    let name = row["project"].as_str().unwrap_or_default();
    if ferris_idea_ai::context::mask_secrets(name).1 > 0 {
        row["project"] = json!(format!("project {}", index + 1));
    }
    row["reasons"] = json!({});
    row["reasons_withheld"] = json!(true);
    row
}

/// The canonical form of a folder, for comparing.
fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

#[tool_router(router = portfolio_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The person's portfolio (SPEC-0351 v6): one row per listed project with its main cockpit values (tests.green_share, coverage, dependencies.affected, deployments per week, flow throughput, WIP and blocked, agent sessions, budget share, slow statements, open pull requests) and its hint count, each from that project's own saved cockpit. You see only this workspace's row; the other projects are counted as `not_shown`, never named. `scope: all` answers every row by folder name, numbers only, and needs the `portfolio` right (off by default). `add_this_project` / `remove_this_project` change the list for this workspace: a dry run unless dry_run=false, which needs the `settings` right. Computed locally; nothing is sent."
    )]
    pub(crate) async fn portfolio(
        &self,
        Parameters(args): Parameters<PortfolioArgs>,
    ) -> Result<CallToolResult, McpError> {
        let grant = self.permissions.file.clone().ok_or_else(|| {
            McpError::invalid_params(
                "no settings folder is known, so there is no portfolio",
                None,
            )
        })?;
        let file = cs::cockpit_file(&grant);
        let root = self.workspace.root().to_path_buf();
        let mine = canonical(&root);
        let mut list = cs::load_portfolio(&file);
        let before = list.clone();
        if args.add_this_project == Some(true) && !list.iter().any(|p| canonical(p) == mine) {
            list.push(root.clone());
        }
        if args.remove_this_project == Some(true) {
            list.retain(|p| canonical(p) != mine);
        }
        let changed = list != before;
        let dry_run = args.dry_run.unwrap_or(true);
        if changed && !dry_run {
            self.require(Grant::Settings).await?;
            cs::save_portfolio(&file, &list).map_err(|e| McpError::invalid_params(e, None))?;
        }
        let as_of = args.as_of.unwrap_or_else(unix_time);
        let history = ferris_idea_core::history_dir(grant.parent().unwrap_or(Path::new(".")));
        // Other projects only on request and with the person's right; the check notes the
        // right in the call's line of the agent log, so every such read is logged (behaviour 40).
        let all = match args.scope.as_deref() {
            None | Some("own") => false,
            Some("all") => {
                self.require(Grant::Portfolio).await?;
                true
            }
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("`scope` is `own` or `all`, not `{other}`"),
                    None,
                ));
            }
        };
        let shown: Vec<&PathBuf> = list
            .iter()
            .filter(|p| all || canonical(p) == mine)
            .collect();
        let rows: Vec<Value> = shown
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let r = row(&grant, p, Some(&history), as_of);
                if canonical(p) == mine {
                    r
                } else {
                    other_row(r, i)
                }
            })
            .collect();
        json_result(json!({
            "as_of": as_of,
            "values": PORTFOLIO_VALUES,
            "rows": rows,
            "listed": list.iter().any(|p| canonical(p) == mine),
            "not_shown": list.len() - shown.len(),
            "scope": if all { "all" } else { "own" },
            "changed": changed,
            "dry_run": dry_run,
            "sent": "nothing: every value is computed on this machine (ADR-0007)",
        }))
    }
}
