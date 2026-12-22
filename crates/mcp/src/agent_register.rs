//! The MCP tools `agent_register` (`SPEC-0374` behaviour 7, ADR-0008): per agent and model, the
//! runtimes, success and costs this workspace's session history and change sets measured over a
//! period, each figure with its source; and `agent_route` (`SPEC-0375` behaviour 9): those agents
//! ranked by one measure with the figures behind each place. Both read records the workspace
//! already keeps and need no right. Their own tool router and rows of the effects table:
//! `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;

use crate::effects::{Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of the effects table.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_register", &[], Dry::None, &[], &[]),
    tool("agent_route", &[], Dry::None, &[], &[]),
];

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("agent_register", crate::groups::Group::Ide),
    ("agent_route", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tool comes from: the records (agent and model names).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("agent_register", &[crate::untrusted::Source::Records]),
    ("agent_route", &[crate::untrusted::Source::Records]),
];

/// Arguments of `agent_register`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentRegisterArgs {
    /// The period's length in days, 1 to 365 (default 30).
    pub days: Option<u32>,
    /// The end of the period, seconds since the epoch (default now).
    pub as_of: Option<u64>,
    /// Only this agent's row.
    pub agent: Option<String>,
}

/// Arguments of `agent_route`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentRouteArgs {
    /// What comes first: `success` (default), `speed` or `cost`.
    pub prefer: Option<String>,
    /// The currency of `cost` (needed for it, refused for the others).
    pub currency: Option<String>,
    /// Decided change sets an agent needs to be ranked, 1 to 1000 (default 5).
    pub min_decided: Option<u64>,
    /// The period's length in days, 1 to 365 (default 30).
    pub days: Option<u32>,
    /// The end of the period, seconds since the epoch (default now).
    pub as_of: Option<u64>,
}

fn refused(text: String) -> McpError {
    McpError::invalid_params(text, None)
}

#[tool_router(router = agent_register_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The agent register (SPEC-0374): per agent and model, what this workspace measured over `days` (default 30) ending at `as_of` — sessions; kept, rejected, undone and open change sets with the success rate; tokens and costs per currency. Every figure names its source; null with a reason where nothing was recorded, never an estimate. `agent` narrows it to one agent. Reads only. Turns: turn times (median, 90th percentile), tool calls and errors from the session history."
    )]
    async fn agent_register(
        &self,
        Parameters(args): Parameters<AgentRegisterArgs>,
    ) -> Result<CallToolResult, McpError> {
        let query = self.register_query(args.days, args.as_of, args.agent)?;
        let answer =
            tokio::task::spawn_blocking(move || ferris_idea_vcs::agent_register::register(&query))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(answer)
    }

    #[tool(
        description = "Routing suggestion (SPEC-0375): the agents of the agent register ranked by `prefer` — `success` (default), `speed` (median turn) or `cost` (cost per kept set in `currency`, never summed across currencies) — over `days` ending at `as_of`. Only agents with at least `min_decided` (default 5) decided change sets are ranked; the others are listed with their reason. Each place explains its figures and sources; same records and `as_of` give the same answer. It only suggests: a person or the granted policy decides, nothing is started. Reads only. success: rate of kept change sets, default."
    )]
    async fn agent_route(
        &self,
        Parameters(args): Parameters<AgentRouteArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_vcs::agent_route::{Ask, MIN_DECIDED, Prefer, route};
        let name = args.prefer.as_deref().unwrap_or("success");
        let prefer = Prefer::parse(name).ok_or_else(|| {
            refused(format!(
                "prefer must be success, speed or cost, not {name:?}"
            ))
        })?;
        let currency = match (prefer, args.currency) {
            (Prefer::Cost, None) => return Err(refused("cost needs a currency".into())),
            (Prefer::Cost, Some(c)) if c.trim().is_empty() || c.chars().count() > 16 => {
                return Err(refused("currency must be 1 to 16 characters".into()));
            }
            (Prefer::Cost, Some(c)) => Some(c.trim().to_owned()),
            (_, Some(_)) => return Err(refused(format!("currency is only for cost, not {name}"))),
            (_, None) => None,
        };
        let (lo, hi, default) = MIN_DECIDED;
        let min_decided = args.min_decided.unwrap_or(default);
        if !(lo..=hi).contains(&min_decided) {
            return Err(refused(format!(
                "min_decided must be {lo} to {hi}, not {min_decided}"
            )));
        }
        let query = self.register_query(args.days, args.as_of, None)?;
        let ask = Ask {
            prefer,
            currency,
            min_decided,
        };
        let answer = tokio::task::spawn_blocking(move || {
            route(&ferris_idea_vcs::agent_register::register(&query), &ask)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(answer)
    }
}

impl IdeServer {
    /// The register's query of `days` (checked) and `as_of` (`SPEC-0374` behaviour 1).
    fn register_query(
        &self,
        days: Option<u32>,
        as_of: Option<u64>,
        agent: Option<String>,
    ) -> Result<ferris_idea_vcs::agent_register::Query, McpError> {
        let days = days.unwrap_or(30);
        if !(1..=365).contains(&days) {
            return Err(refused(format!("days must be 1 to 365, not {days}")));
        }
        Ok(ferris_idea_vcs::agent_register::Query {
            root: self.workspace.root().to_path_buf(),
            history: self
                .permissions
                .file
                .as_deref()
                .map(ferris_idea_core::session_history::history_dir),
            as_of: as_of.unwrap_or_else(|| ferris_idea_core::session_history::now_ms() / 1000),
            days,
            agent,
        })
    }
}
