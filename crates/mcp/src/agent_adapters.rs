//! The tool `agent_host_adapters` (`SPEC-0348` v8 behaviour 53, ROADMAP M11.3, ADR-0013 rule
//! 4): every configured agent's adapter record, the features it declares, its limits and what is
//! effective, and the use each hosted agent reported against its budget. Read only. Its own
//! tool router and rows of the effects table ([`TOOL_EFFECTS`]): `build.rs` finds both
//! (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::agent_host::{self as host, adapter};

use crate::effects::{Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The row of `agent_host_adapters` in the effects table (`SPEC-0053` v8 behaviour 13): it
/// reads the host's configuration and its agents, and needs no right.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_host_adapters", &[], Dry::None, &[Reach::Agents], &[]),
];

/// Arguments of `agent_host_adapters`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AgentHostAdaptersArgs {}

/// One configured agent with its record, limits and hosted agents (behaviour 53).
fn agent_view(def: &host::AgentDef, spent: &[host::Spent]) -> Value {
    let record = adapter::record(def);
    let effective = adapter::Effective::of(def);
    let s = &def.adapter;
    json!({
        "id": def.id,
        "record": {"kind": record.kind, "connection": record.connection},
        "features": record.features,
        "declares": s.declares,
        "deny": s.deny,
        "effective": effective.features,
        "tool_kinds": s.tool_kinds,
        "budget_micros": s.budget_micros,
        "hosted": spent.iter().filter(|h| h.agent == def.id).collect::<Vec<_>>(),
    })
}

#[tool_router(router = agent_adapters_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Read-only view of the agent adapter layer (SPEC-0348 v8): `config_file`, `problems`, and per agent of agent-host.toml its adapter `record`, the record's `features`, what the person `declares` (only `usage`, only for generic programs) and `deny`, the `effective` features, the allowed `tool_kinds` (null: every kind) and `budget_micros`, with each `hosted` agent of it: `id`, `spent_micros` reported against the budget and `blocked` (why it takes no prompt); `budget` across agents with its sums. Nothing an agent does not declare is offered or allowed. Needs no right. Record: `kind`: gemini, antigravity, claude-code, codex, claude-agent or generic; `connection`."
    )]
    async fn agent_host_adapters(
        &self,
        Parameters(_args): Parameters<AgentHostAdaptersArgs>,
    ) -> Result<CallToolResult, McpError> {
        let grant_file = self.permissions.file.as_ref().ok_or_else(|| {
            McpError::invalid_params(
                "no settings folder is known, so the agent host has no configuration",
                None,
            )
        })?;
        let loaded = host::load_host_config(&host::host_file(grant_file), self.workspace.root());
        let spent = self.agent_host.spent();
        let agents: Vec<Value> = loaded
            .config
            .agent
            .iter()
            .map(|d| agent_view(d, &spent))
            .collect();
        json_result(json!({
            "config_file": loaded.file,
            "problems": loaded.problem.into_iter().collect::<Vec<_>>(),
            "agents": agents,
            "budget": self.agent_host.budget_view(),
        }))
    }
}

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("agent_host_adapters", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tool comes from (`SPEC-0006` v60 behaviour 25):
/// only the person's configuration and the host's own reasons, no agent text.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("agent_host_adapters", &[])];
