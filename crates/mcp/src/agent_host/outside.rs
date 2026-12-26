//! `agent_host_start` in a workspace of a self-hosted server (`SPEC-0386` behaviours 67a, 67b, 67k,
//! `SPEC-0348` behaviour 38a): the server runs the agent, which its own file defines. Nothing in the
//! workspace names one, `agent-host.toml` included.

use rmcp::ErrorData as McpError;
use rmcp::model::CallToolResult;
use serde_json::json;

use ferris_idea_core::Grant;
use ferris_idea_core::agent_control::ControlLimits;
use ferris_idea_core::agent_host::outside::{Offered, WORK};
use ferris_idea_core::agent_host::{self as host, AgentDef, AgentState};

use super::{AgentHostStartArgs, blocking, invalid, view, wait_of};
use crate::{IdeServer, json_result};

/// Most agents of a workspace that the host keeps; the server's `workspaces.max_agents` is below it.
const MOST: u32 = 8;

impl IdeServer {
    /// The agents of the server's file; `None` outside a workspace.
    pub(super) fn offered(&self) -> Option<Vec<Offered>> {
        self.outside.as_ref().map(|o| o.agents())
    }

    /// [`IdeServer::agent_host_start`] there; `None` anywhere else.
    pub(super) async fn start_outside(
        &self,
        args: &AgentHostStartArgs,
    ) -> Option<Result<CallToolResult, McpError>> {
        let outside = self.outside.clone()?;
        Some(self.start_at(outside, args).await)
    }

    async fn start_at(
        &self,
        outside: std::sync::Arc<dyn host::outside::Outside>,
        args: &AgentHostStartArgs,
    ) -> Result<CallToolResult, McpError> {
        let all = outside.agents();
        let Some(agent) = all.iter().find(|a| a.id == args.agent).cloned() else {
            if all.is_empty() {
                return Err(invalid(
                    "this server has no AI agent; its operator defines one with [[agents]]",
                ));
            }
            let known: Vec<_> = all.iter().map(|a| format!("`{}`", a.id)).collect();
            return Err(invalid(format!(
                "`{}` is no agent of this server; it has {}",
                args.agent,
                known.join(", ")
            )));
        };
        if args.prompt.is_some() {
            return Err(invalid(format!(
                "`{}` is an ACP agent: send its prompts with agent_host_prompt",
                agent.id
            )));
        }
        let root = self.workspace.root();
        let shared = ferris_idea_ai::agent_config::for_hosted_agent(
            root,
            true,
            self.trust_settings().status(root).trusted,
        );
        let ticket = args
            .ticket
            .as_ref()
            .map(|key| self.ticket_key(key))
            .transpose()?;
        let dry_run = args.dry_run.unwrap_or(true);
        let mut answer = json!({
            "dry_run": dry_run,
            "agent": agent.id,
            "ticket": ticket,
            "plan": {
                "where": "a container of its own on the server, with a credential of its own",
                "cwd": WORK,
                "work_in": "an agent worktree of its own",
            },
            "protocol": format!("ACP version {}", host::PROTOCOL_VERSION),
            "offered": {
                "fs": false,
                "terminal": false,
                "mcp_servers": [],
                "permission_requests": "surfaced as waiting_for_approval and answered only by the person; never answered by the host",
            },
            "shared_config": shared,
            "running": self.agent_host.running(),
        });
        if dry_run {
            return json_result(answer);
        }
        self.require(Grant::Agents).await?;
        self.follow_ai_switch();
        let wait = wait_of(args.wait_seconds, 10);
        let caller = self.caller();
        let who = self.conducting();
        let snapshot = blocking(&self.agent_host, move |h| {
            let id = {
                // The checks, the start and the record under one lock (SPEC-0349 behaviour 4).
                let _starting = h.conductors().start_lock();
                let limits = ControlLimits::default();
                let origin = h.conductors().check_start(&who, &limits, &h.list())?;
                h.check_start_budget(&AgentDef::offered(&agent), who.name())?;
                h.start_outside(outside.as_ref(), &agent, Some(shared), MOST, origin)?
            };
            h.wait(&id, wait, |s| s.state != AgentState::Working)
        })
        .await?;
        if let Some(key) = &ticket {
            ferris_idea_core::ai_inbox::link_ticket(root, &snapshot.id, key);
        }
        answer["hosted"] = view(&snapshot);
        answer["hosted"]["conductor"] = json!(caller);
        json_result(answer)
    }
}
