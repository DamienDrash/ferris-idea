//! The tool `agent_session_env` (`SPEC-0365` v3 behaviour 22, ROADMAP M12.4): the runtime folder,
//! `CARGO_TARGET_DIR` and throwaway test database of each running hosted agent, and putting a
//! session's test database back to its seed. Reading needs no right; a real reset needs `agents`
//! and is logged. Its own tool router and rows of the effects table ([`TOOL_EFFECTS`]): `build.rs`
//! finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use ferris_idea_core::Grant;

use super::blocking;
use crate::effects::{AGENTS, Change, Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// The row of `agent_session_env` in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_session_env", &[Change::Files], Dry::DryRun(true), &[Reach::Agents], &[AGENTS]),
];

/// The file it changes is its own (`SPEC-0220` v4 behaviour 11): a session's test database in the
/// session's private folder outside the workspace, which no editor has open.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "agent_session_env",
    "a hosted session's throwaway test database in its private folder outside the workspace",
)];

/// Arguments of `agent_session_env`.
#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentSessionEnvArgs {
    /// The hosted agent's id; without it every running hosted agent is listed.
    pub id: Option<String>,
    /// Put the agent's test database back to its seed (needs `id`).
    pub reset_database: Option<bool>,
    /// Only show what a reset would do (default true); false resets and needs the `agents` right.
    pub dry_run: Option<bool>,
}

#[tool_router(router = agent_session_env_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The runtime environment of each running hosted agent (or of `id`): `cwd`, its agent `worktree` and `branch`, and `env` with its runtime folder (`runtime`, also TMPDIR and FERRIS_IDEA_SESSION_DIR), `target` (CARGO_TARGET_DIR) and its throwaway SQLite test `database` (FERRIS_IDEA_TEST_DATABASE and DATABASE_URL), `seed` (`empty` or .ferris-idea/test-database.sqlite) and `database_bytes`. The database goes with the session; the person's DATABASE_URL, PG* and MYSQL_* never reach an agent. Reading needs no right. `reset_database` with `id` puts the database back to its seed and removes SQLite's -wal, -shm and -journal files: a dry run unless `dry_run` false, which needs the `agents` right and is logged in .ferris-idea/agent-log.jsonl. An ended or unknown agent is refused."
    )]
    async fn agent_session_env(
        &self,
        Parameters(args): Parameters<AgentSessionEnvArgs>,
    ) -> Result<CallToolResult, McpError> {
        let id = args.id.clone();
        if !args.reset_database.unwrap_or(false) {
            let sessions =
                blocking(&self.agent_host, move |h| h.session_envs(id.as_deref())).await?;
            return json_result(json!({ "sessions": sessions }));
        }
        let Some(id) = id else {
            return Err(McpError::invalid_params(
                "`reset_database` needs the `id` of the hosted agent",
                None,
            ));
        };
        if args.dry_run.unwrap_or(true) {
            let at = id.clone();
            let sessions = blocking(&self.agent_host, move |h| h.session_envs(Some(&at))).await?;
            return json_result(json!({
                "dry_run": true,
                "sessions": sessions,
                "would_reset": format!(
                    "the test database of `{id}` back to its seed as the workspace has it now, or empty without one; SQLite's -wal, -shm and -journal files of it go"
                ),
            }));
        }
        self.require(Grant::Agents).await?;
        self.require_conductor(&id)?;
        let at = id.clone();
        let session = blocking(&self.agent_host, move |h| h.reset_test_database(&at)).await?;
        self.log(
            self.workspace.root(),
            json!({
                "time": unix_time(),
                "tool": "agent_session_env",
                "action": "reset_database",
                "id": id,
                "seed": session.env.seed,
            }),
        )?;
        json_result(json!({ "dry_run": false, "reset": session }))
    }
}

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("agent_session_env", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tool comes from (`SPEC-0006` v60 behaviour 25):
/// agent ids and paths of hosted agents.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("agent_session_env", &[crate::untrusted::Source::Agents])];
