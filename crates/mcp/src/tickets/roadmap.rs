//! The roadmap over MCP (`SPEC-0352` v7 behaviour 112): `ticket_roadmap` reads the epics and
//! milestones of the workspace's store on a time scale without a right.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use serde_json::{Value, json};

use ferris_idea_core::tickets::UNTRUSTED;
use ferris_idea_core::tickets::roadmap::roadmap;

use super::boards::{PlanBoardArgs, card};
use crate::effects::{Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ticket_roadmap", &[], Dry::None, &[], &[]),
];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("ticket_roadmap", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("ticket_roadmap", &[crate::untrusted::Source::Records])];

#[tool_router(router = ticket_roadmap_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Roadmap of this workspace's tickets (SPEC-0352 v7). `show_closed` adds done and cancelled ones. Filters as ticket_scrum. Needs no right. Fields: `epics` with start and finish (exclusive) and their source (own dates or children in the Gantt schedule), children, done, points, progress, late_by; `milestones` with day and late_by; `unscheduled` epics."
    )]
    async fn ticket_roadmap(
        &self,
        Parameters(args): Parameters<PlanBoardArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, loaded, problems, today, _) = self.plan_board_input(&args)?;
        let shown = self.shown(&loaded, &args)?;
        let r = roadmap(&loaded, &shown, today, args.show_closed.unwrap_or(false));
        let with_card = |t, v: Value| {
            let mut c = card(t);
            if let (Value::Object(c), Value::Object(v)) = (&mut c, v) {
                c.extend(v);
            }
            c
        };
        json_result(json!({
            "today": today,
            "epics": r.epics.iter().map(|e| with_card(e.ticket, json!(e))).collect::<Vec<_>>(),
            "milestones": r.milestones.iter().map(|m| with_card(m.ticket, json!(m))).collect::<Vec<_>>(),
            "unscheduled": r.unscheduled.iter().map(|t| card(t)).collect::<Vec<_>>(),
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }
}
