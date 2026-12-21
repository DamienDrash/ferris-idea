//! The start link of a hosted agent on both sides (`SPEC-0349` v3 behaviours 3b–3e).
//!
//! The conductor's side: a start that offers the agent Ferris IDEA's MCP server opens a one-time
//! socket for it ([`IdeServer::open_link`]); once the agent runs, a thread takes the one
//! connection and serves it ([`IdeServer::serve_link`]), each call made here with the agent's
//! hosted id as the caller, so `control.max_depth`, `control.max_per_conductor`, its budget share
//! and every right of this server hold. Each call leaves its own line in the agent log.
//!
//! The agent's side: a server started with the link passes a conductor's four tools to it
//! ([`IdeServer::through_link`]) and starts nothing itself.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use serde::Serialize;
use serde_json::{Value, json};

use ferris_idea_core::agent_host::{SpawnPlan, link};

use super::invalid;
use crate::{CALL, CallInfo, IdeServer, effects, unix_time, window};

impl IdeServer {
    /// Inside a hosted agent linked to its conductor's host: passes `tool` with `args` to that
    /// host and answers its answer. `None` when this server has no link.
    pub(crate) async fn through_link(
        &self,
        tool: &'static str,
        args: &impl Serialize,
    ) -> Option<Result<CallToolResult, McpError>> {
        if !link::linked() {
            return None;
        }
        let args = match serde_json::to_value(args) {
            Ok(a) => a,
            Err(e) => return Some(Err(invalid(e.to_string()))),
        };
        let answered = tokio::task::spawn_blocking(move || link::call(tool, args)).await;
        Some(match answered {
            Ok(Ok(v)) => serde_json::from_value(v).map_err(|_| {
                invalid("refused: the conductor's host answered no tool result (SPEC-0349 behaviour 3c)")
            }),
            Ok(Err(e)) => Err(invalid(e)),
            Err(e) => Err(McpError::internal_error(e.to_string(), None)),
        })
    }

    /// Opens the one-time socket for a start whose plan offers Ferris IDEA's server, and gives
    /// the plan the link (behaviour 3b). A plan without that server gets none.
    pub(crate) fn open_link(
        &self,
        plan: &mut SpawnPlan,
    ) -> Result<Option<link::Listener>, McpError> {
        if !plan.mcp_servers.iter().any(|s| s["name"] == "ferris-idea") {
            return Ok(None);
        }
        let listener = link::Listener::open()
            .map_err(|e| invalid(format!("the agent is not started: {e}")))?;
        link::offer(plan, listener.path());
        Ok(Some(listener))
    }

    /// Takes the one connection for hosted agent `id` (process `pid`) on a thread of its own and
    /// serves it; a refused connection is logged once (behaviour 3e) and the socket is gone.
    pub(crate) fn serve_link(&self, listener: link::Listener, id: String, pid: u32) {
        let server = self.clone();
        let runtime = tokio::runtime::Handle::current();
        std::thread::spawn(move || {
            let host = server.agent_host.clone();
            let alive = || host.snapshot(&id).is_ok_and(|s| !s.state.ended());
            match listener.take(pid, alive) {
                link::Taken::Linked(stream) => link::serve(stream, |tool, args| {
                    runtime.block_on(server.link_call(&id, tool, args))
                }),
                link::Taken::Refused(why) => {
                    let line = json!({
                        "time": unix_time(),
                        "tool": "agent_link",
                        "caller": id,
                        "result": "refused",
                        "reason": why,
                    });
                    let _ = ferris_idea_core::log_agent_action(server.workspace.root(), &line);
                }
                link::Taken::Ended => {}
            }
        });
    }

    /// One call from the link, made here with hosted agent `caller` as the caller and logged as
    /// every call is; answers the tool's result as JSON or the error's message.
    async fn link_call(&self, caller: &str, tool: &str, args: Value) -> Result<Value, String> {
        let rights = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let database = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let info = CallInfo {
            client: format!("hosted agent {caller}"),
            caller: caller.to_owned(),
            tool: tool.to_owned(),
            action: window::action_text(tool, args.as_object()),
            rights: rights.clone(),
            database: database.clone(),
            events: Default::default(),
            cancel: Default::default(),
        };
        let shown = args.clone();
        let result = CALL
            .scope(info, async {
                match tool {
                    "agent_host_start" => {
                        self.agent_host_start(Parameters(parsed(args)?)).await
                    }
                    "agent_host_prompt" => {
                        self.agent_host_prompt(Parameters(parsed(args)?)).await
                    }
                    "agent_host_read" => self.agent_host_read(Parameters(parsed(args)?)).await,
                    "agent_host_stop" => self.agent_host_stop(Parameters(parsed(args)?)).await,
                    other => Err(invalid(format!(
                        "refused: `{other}` is not passed to the conductor's host (SPEC-0349 behaviour 3c)"
                    ))),
                }
            })
            .await;
        let rights = rights.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let database = database.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let outcome = match &result {
            Ok(r) if r.is_error != Some(true) => effects::Outcome::Ok,
            Ok(_) => effects::Outcome::Error,
            Err(e)
                if ["refused:", "denied:", "not granted:"]
                    .iter()
                    .any(|p| e.message.starts_with(p))
                    || rights.iter().any(|(_, given)| !given) =>
            {
                effects::Outcome::Refused
            }
            Err(_) => effects::Outcome::Error,
        };
        if let Some(mut line) = effects::call_line(
            tool,
            shown.as_object(),
            &rights,
            &database,
            outcome,
            unix_time(),
            caller,
        ) {
            line["through"] = json!("link");
            let _ = ferris_idea_core::log_agent_action(self.workspace.root(), &line);
        }
        match result {
            Ok(r) => serde_json::to_value(r).map_err(|e| e.to_string()),
            Err(e) => Err(e.message.into_owned()),
        }
    }
}

/// The arguments of a call from the link, as the tool takes them.
fn parsed<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, McpError> {
    serde_json::from_value(args).map_err(|e| invalid(e.to_string()))
}
