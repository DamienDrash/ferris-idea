//! The Lean board over MCP (`SPEC-0352` v7 behaviour 103): `ticket_lean` reads the workspace's
//! store without a right — the cockpit's flow numbers, the value stream, cycle times and Kaizen.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::tickets::UNTRUSTED;
use ferris_idea_core::tickets::lean::{self, DAYS_BOUNDS};

use super::boards::{PlanBoardArgs, card};
use super::invalid;
use crate::effects::{Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ticket_lean", &[], Dry::None, &[], &[]),
];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("ticket_lean", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("ticket_lean", &[crate::untrusted::Source::Records])];

/// Arguments of `ticket_lean`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketLeanArgs {
    /// Last day, YYYY-MM-DD (default today).
    pub today: Option<String>,
    /// Days, 7 to 365 (default 30).
    pub days: Option<u32>,
    #[serde(default)]
    pub kind: Vec<String>,
    pub assignee: Option<String>,
    pub label: Option<String>,
    pub query: Option<String>,
}

#[tool_router(router = ticket_lean_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Lean board of this workspace's tickets (SPEC-0352 v7) for the last `days` (the board setting, 30). Filters as ticket_scrum. Needs no right. Fields: `flow` as the cockpit counts it, `lead_p85`, `cycle_p50`, `cycle_p85` (days, null below 3 items), `value_stream` (mean days per state, work or wait), `efficiency` (% work), `cycle_times`, `unverified` (left out), `kaizen` (improvement items: to do, doing, done)."
    )]
    async fn ticket_lean(
        &self,
        Parameters(args): Parameters<TicketLeanArgs>,
    ) -> Result<CallToolResult, McpError> {
        let plan = PlanBoardArgs {
            today: args.today.clone(),
            kind: args.kind.clone(),
            assignee: args.assignee.clone(),
            label: args.label.clone(),
            query: args.query.clone(),
            ..PlanBoardArgs::default()
        };
        let (store, loaded, problems, today, settings) = self.plan_board_input(&plan)?;
        let (lo, hi) = DAYS_BOUNDS;
        let days = args.days.unwrap_or(settings.lean_days);
        if !(lo..=hi).contains(&days) {
            return Err(invalid(format!("`days` is {lo} to {hi}, not {days}")));
        }
        let shown = self.shown(&loaded, &plan)?;
        let l = lean::lean(&shown, today, days);
        let kaizen: serde_json::Map<String, serde_json::Value> = l
            .kaizen
            .iter()
            .map(|(name, cards)| {
                (
                    name.to_lowercase().replace(' ', "_"),
                    cards.iter().map(|t| card(t)).collect(),
                )
            })
            .collect();
        json_result(json!({
            "today": today,
            "period_days": days,
            "flow": l.flow,
            "lead_p85": l.lead_p85,
            "cycle_p50": l.cycle_p50,
            "cycle_p85": l.cycle_p85,
            "value_stream": l.value_stream,
            "efficiency": l.efficiency,
            "cycle_times": l.cycle_times,
            "unverified": l.unverified,
            "kaizen": kaizen,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }
}
