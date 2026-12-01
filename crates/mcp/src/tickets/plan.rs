//! Planning over MCP (`SPEC-0352` v4 behaviours 56–58, 72): the planning fields of
//! `ticket_update` and the tool `iteration_save`, which creates or changes an iteration of the
//! workspace's store. Saving needs `ticket-write` and a person's confirmation in the window for
//! that call, because iterations decide what is worked on when (behaviour 57).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::planning::{
    Day, Iteration, PlanningChange, iteration_file, save_iteration,
};
use ferris_idea_core::tickets::{self as tk, UNTRUSTED};

use super::{TicketUpdateArgs, invalid};
use crate::effects::{Change, Dry, TICKET_WRITE, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("iteration_save", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
];

/// This module's tools that change only Ferris IDEA's own files (`SPEC-0220`, ADR-0035).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "iteration_save",
    "the ticket store, written only by the ticket tools",
)];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("iteration_save", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("iteration_save", &[crate::untrusted::Source::Records])];

/// Arguments of `iteration_save`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IterationSaveArgs {
    /// The iteration's name, 1 to 40 characters without white space; an existing one is changed.
    pub name: String,
    /// First day `YYYY-MM-DD`.
    pub start: String,
    /// Last day `YYYY-MM-DD`, at most 92 days after the start.
    pub end: String,
    /// One line of at most 200 characters.
    pub goal: Option<String>,
    /// Default true: only answer what would be written; false needs `ticket-write` and a
    /// person's confirmation in the window.
    pub dry_run: Option<bool>,
}

/// A date argument; "" clears.
fn day_arg(field: &str, v: &Option<String>) -> Result<Option<Option<Day>>, McpError> {
    match v.as_deref().map(str::trim) {
        None => Ok(None),
        Some("") => Ok(Some(None)),
        Some(s) => Day::parse(s)
            .map(|d| Some(Some(d)))
            .ok_or_else(|| invalid(format!("`{field}` is a date YYYY-MM-DD, not `{s}`"))),
    }
}

/// The planning fields of `ticket_update` (behaviours 56, 72): "" or 0 clears.
pub(super) fn planning_change(args: &TicketUpdateArgs) -> Result<PlanningChange, McpError> {
    let number = |v: Option<u32>| v.map(|n| (n > 0).then_some(n));
    Ok(PlanningChange {
        estimate: number(args.estimate),
        iteration: args.iteration.as_deref().map(|s| {
            let s = s.trim();
            (!s.is_empty()).then(|| s.to_owned())
        }),
        start: day_arg("start", &args.start)?,
        due: day_arg("due", &args.due)?,
        duration: number(args.duration),
        urgent: args.urgent,
    })
}

#[tool_router(router = ticket_plan_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Create or change an iteration (sprint) of this workspace's ticket store (SPEC-0352 v4): `name` (a label), `start` and `end` (YYYY-MM-DD, at most 92 days apart), optional one-line `goal`. Plan items into it with ticket_update `iteration`. Dry run by default: answers the iteration and whether it exists; dry_run=false needs the `ticket-write` right and a person's confirmation in the window. Iterations are never deleted by a tool."
    )]
    async fn iteration_save(
        &self,
        Parameters(args): Parameters<IterationSaveArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let it = Iteration {
            name: args.name.trim().to_owned(),
            start: day_arg("start", &Some(args.start.clone()))?
                .flatten()
                .ok_or_else(|| invalid("`start` is a date YYYY-MM-DD"))?,
            end: day_arg("end", &Some(args.end.clone()))?
                .flatten()
                .ok_or_else(|| invalid("`end` is a date YYYY-MM-DD"))?,
            goal: args.goal.clone().unwrap_or_default().trim().to_owned(),
        };
        it.check().map_err(invalid)?;
        if ferris_idea_ai::context::mask_secrets(&it.goal).1 > 0 {
            return Err(invalid(
                "`goal` looks like it holds a secret (a password, token or key); tickets never hold secrets. Nothing was written",
            ));
        }
        let loaded = store.load();
        let before = loaded.iteration(&it.name).cloned();
        let dry_run = args.dry_run.unwrap_or(true);
        let mut answer = json!({
            "iteration": it,
            "before": before,
            "created": before.is_none(),
            "file": iteration_file(store.root(), &it.name),
            "dry_run": dry_run,
            "store": self.ticket_store_json(&store),
            "untrusted_data": UNTRUSTED,
        });
        if before.as_ref() == Some(&it) {
            return Err(invalid("nothing would change"));
        }
        if dry_run {
            return json_result(answer);
        }
        self.require(Grant::TicketWrite).await?;
        let what = format!(
            "{} the iteration {} ({} to {})",
            if before.is_none() {
                "creating"
            } else {
                "changing"
            },
            it.name,
            it.start,
            it.end
        );
        self.confirm_in_window(Grant::TicketWrite.name(), &what)
            .await?;
        save_iteration(store.root(), &it).map_err(|e| McpError::internal_error(e, None))?;
        answer["approved_by"] = json!(tk::APPROVER);
        json_result(answer)
    }
}
