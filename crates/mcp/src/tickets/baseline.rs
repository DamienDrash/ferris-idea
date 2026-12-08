//! Baselines over MCP (`SPEC-0352` v7 behaviour 115): `gantt_baseline` lists the store's
//! baselines or saves today's schedule as a new one. Saving needs `ticket-write`; no item
//! changes, so no person's confirmation; a baseline is never changed or reused by name.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::baseline::{self, Baseline};
use ferris_idea_core::tickets::plan_boards as pb;

use super::boards::PlanBoardArgs;
use super::invalid;
use crate::effects::{Change, Dry, TICKET_WRITE, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("gantt_baseline", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
];

/// This module's tools that change only Ferris IDEA's own files (`SPEC-0220`, ADR-0035).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "gantt_baseline",
    "the ticket store, written only by the ticket tools",
)];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("gantt_baseline", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("gantt_baseline", &[crate::untrusted::Source::Records])];

/// Arguments of `gantt_baseline`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GanttBaselineArgs {
    /// Save today's schedule under this name (a label; "" for baseline-YYYY-MM-DD); omit to list.
    pub name: Option<String>,
    /// The day to schedule for, YYYY-MM-DD (default today).
    pub today: Option<String>,
    /// Default true; false writes and needs `ticket-write`.
    pub dry_run: Option<bool>,
}

#[tool_router(router = ticket_baseline_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Baselines of the Gantt schedule (SPEC-0352 v7): without `name` lists them (name, saved, finish, items); with `name` saves today's schedule as a new baseline (a used name is refused; baselines never change). Dry run by default; dry_run=false needs `ticket-write`. Compare with gantt_schedule `baseline`."
    )]
    async fn gantt_baseline(
        &self,
        Parameters(args): Parameters<GanttBaselineArgs>,
    ) -> Result<CallToolResult, McpError> {
        let plan = PlanBoardArgs {
            today: args.today.clone(),
            ..PlanBoardArgs::default()
        };
        let (store, loaded, mut problems, today, _) = self.plan_board_input(&plan)?;
        let Some(name) = args.name.as_deref().map(str::trim) else {
            let (list, more) = baseline::list(store.root());
            problems.extend(more);
            let rows: Vec<_> = list
                .iter()
                .map(|b| json!({"name": b.name, "saved": b.saved, "finish": b.finish, "items": b.items.len()}))
                .collect();
            return json_result(json!({
                "baselines": rows,
                "store": self.ticket_store_json(&store),
                "problems": problems,
            }));
        };
        let name = if name.is_empty() {
            baseline::default_name(today)
        } else {
            name.to_owned()
        };
        let s = pb::schedule(&loaded, today);
        let b = Baseline::of(&name, today, &s).map_err(invalid)?;
        let file = baseline::baseline_file(store.root(), &name);
        if file.exists() {
            return Err(invalid(format!(
                "a baseline `{name}` exists already; a baseline never changes, choose another name"
            )));
        }
        let dry_run = args.dry_run.unwrap_or(true);
        let answer = json!({
            "name": b.name,
            "saved": b.saved,
            "finish": b.finish,
            "items": b.items.len(),
            "file": file,
            "dry_run": dry_run,
            "store": self.ticket_store_json(&store),
        });
        if !dry_run {
            self.require(Grant::TicketWrite).await?;
            baseline::save(store.root(), &b).map_err(|e| McpError::internal_error(e, None))?;
        }
        json_result(answer)
    }
}
