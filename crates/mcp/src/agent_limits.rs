//! The tool `agent_limits` (`SPEC-0367` v2 behaviour 15, ROADMAP M12.6, ADR-0008): every limit on
//! agents in one answer — the emergency stop, the rate limit per client with the clients near
//! it, and the budgets with their use and the shares given on delegation. Read only, needs no
//! right; it answers while the emergency stop holds. Its own tool router and rows of the effects
//! table ([`TOOL_EFFECTS`]): `build.rs` finds both (ADR-0035).

use std::time::Instant;

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;

use crate::effects::{Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The row of `agent_limits` in the effects table (`SPEC-0053` v8 behaviour 13): it reads the
/// person's files and the host's sums, and needs no right.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_limits", &[], Dry::None, &[Reach::Agents], &[]),
];

/// Arguments of `agent_limits`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AgentLimitsArgs {}

#[tool_router(router = agent_limits_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Read-only view of every limit on agents (SPEC-0367): `emergency_stop` (`holds`, `since`, `reason`), `rate_limit`, and `budget`: the caps of agent-host.toml, what was spent, the `shares` delegates hold and each session's use. Only the person sets limits, in agent-host.toml and with Tools › Stop All Agents. Needs no right. Rate fields: `changes_per_minute` per MCP client, `clients_near_limit` with their `changes_last_minute`. Budget caps: `total_micros`, `per_conductor_micros`, `share_percent`, `session_calls`, `session_files`, `session_seconds`. Spent: `spent_micros`, per conductor. Sessions: `sessions`: calls, files, seconds."
    )]
    async fn agent_limits(
        &self,
        Parameters(_args): Parameters<AgentLimitsArgs>,
    ) -> Result<CallToolResult, McpError> {
        json_result(ferris_idea_core::agent_limits::overview(
            self.permissions.file.as_deref(),
            self.workspace.root(),
            &self.change_rate.recent(Instant::now()),
        ))
    }
}

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("agent_limits", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tool comes from (`SPEC-0006` v60 behaviour 25):
/// only the person's files and the host's own reasons, no agent text.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[("agent_limits", &[])];
