//! The MCP tools of Claude with the person's own plan (`SPEC-0368` behaviours 34–36, ADR-0008):
//! `claude_plan` reads the state, `claude_plan_check` finds and checks the program and its
//! sign-in now (it runs only `claude --version` and `claude auth status`), `claude_plan_stop`
//! stops a plan session as Stop does. No tool switches the backend, answers the configuration
//! question, starts, prompts or approves a plan session (deviation D3). Never a credential, token,
//! email address, organisation, sign-in end or prompt text. Its own router and rows (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_ai::claude_plan::{self, SignInState, Status, TESTED_VERSION};
use ferris_idea_ai::setup;

use crate::effects::{AGENTS, Change, Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of the effects table (behaviour 34).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("claude_plan", &[], Dry::None, &[], &[]),
    tool("claude_plan_check", &[], Dry::None, &[Reach::Process], &[]),
    tool("claude_plan_stop", &[Change::Processes], Dry::None, &[Reach::Agents], &[AGENTS]),
];

/// The groups of this module's tools.
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("claude_plan", crate::groups::Group::Ide),
    ("claude_plan_check", crate::groups::Group::Ide),
    ("claude_plan_stop", crate::groups::Group::Ide),
];

/// Where untrusted text comes from: session states are the host's; the provider and plan names
/// are Claude Code's, kept only as plain names.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("claude_plan", &[crate::untrusted::Source::Agents]),
    ("claude_plan_check", &[crate::untrusted::Source::Process]),
    ("claude_plan_stop", &[]),
];

/// Arguments of `claude_plan_stop`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClaudePlanStopArgs {
    /// The plan session's id (`claude_plan` lists them).
    pub id: String,
}

/// The program and sign-in part of the answer (behaviour 35).
fn status_json(s: Option<&Status>) -> (Value, Value, Value) {
    let Some(s) = s else {
        return (Value::Null, Value::Null, Value::Null);
    };
    let reason = s.check.reason();
    let program = match &s.check.program {
        Ok(p) => {
            let version = s.check.version.as_ref().and_then(|v| v.as_ref().ok());
            json!({
                "path": p.path,
                "found_by": p.found_by.id(),
                "version": version.map(|v| v.to_string()),
                "supported": version.is_some(),
                "tested_version": TESTED_VERSION.to_string(),
                "newer_than_tested": version.is_some_and(|v| v.newer_than_tested()),
                "reason": reason.as_ref().map(|r| r.code()),
            })
        }
        Err(_) => json!({"tested_version": TESTED_VERSION.to_string(),
                         "reason": reason.as_ref().map(|r| r.code())}),
    };
    let sign_in = match &s.check.sign_in {
        Some(si) => {
            let (logged_in, method, provider, plan) = match &si.state {
                SignInState::Plan(p) => (true, "claude.ai", "firstParty", p.clone()),
                SignInState::Console => (true, "console", "firstParty", None),
                SignInState::OtherProvider(p) => (true, "other", p.as_str(), None),
                SignInState::StoredNotUsed | SignInState::NotSignedIn => (false, "none", "", None),
            };
            json!({"checked_at": s.at, "logged_in": logged_in, "method": method,
                   "provider": provider, "plan": plan})
        }
        None => Value::Null,
    };
    let error = reason
        .map(|r| json!({"code": r.code(), "sentence": r.sentence()}))
        .unwrap_or(Value::Null);
    (program, sign_in, error)
}

/// One feature's line (behaviour 35): its state and sentence, or `null` where the table has none.
fn line_json(l: Option<&setup::Line>) -> Value {
    l.map_or(
        Value::Null,
        |l| json!({"state": l.state.id(), "line": l.text}),
    )
}

/// The function of behaviour 3 as MCP answers it: `agent_sign_in`, `features` and `next_step`;
/// never the assigned entry's handle or name.
pub(crate) fn setup_json(s: &setup::Setup) -> Value {
    json!({
        "agent_sign_in": s.agent_sign_in.id(),
        "features": {"chat": line_json(s.chat.as_ref()), "agent": line_json(s.agent.as_ref())},
        "next_step": s.next.map(|n| n.id()),
    })
}

impl IdeServer {
    /// The state of Claude and its features from the settings, the latest check and the token
    /// assigned beside the settings file (behaviour 3); `key_stored` is whether a key is stored
    /// for the chat's endpoint.
    pub(crate) fn claude_setup(
        &self,
        ai: &ferris_idea_core::AiSettings,
        status: Option<&Status>,
        key_stored: bool,
    ) -> setup::Setup {
        let dir = self.ide_settings_file.as_deref().and_then(|f| f.parent());
        setup::state(
            ai,
            status.map(|s| &s.check),
            setup::token_state(dir),
            setup::TOKEN_REQUIRED,
            key_stored,
        )
    }

    fn claude_plan_answer(&self, status: Option<&Status>) -> Value {
        let settings = self
            .ide_settings_file
            .as_ref()
            .map(|f| ferris_idea_core::load_ide_settings(f))
            .unwrap_or_default();
        let (program, sign_in, last_error) = status_json(status);
        let sessions: Vec<Value> = self
            .agent_host
            .list()
            .into_iter()
            .filter(|a| a.agent == "claude-plan")
            .map(|a| {
                json!({
                    "id": a.id,
                    "title": a.title.as_deref().map(|t| ferris_idea_ai::context::mask_secrets(t).0),
                    "status": a.state.name(),
                    "mode": a.current_mode,
                    "model_chosen": a.current_model,
                    "turns": a.turns,
                })
            })
            .collect();
        let root = self.root().to_path_buf();
        let kinds = |level| {
            let f = ferris_idea_ai::claude_config::read(level, &root);
            json!({"entries": f.entries.len(), "has_configuration": !f.entries.is_empty()})
        };
        let key_stored = !settings.ai.endpoint.is_empty()
            && ferris_idea_ai::stored_key(
                &ferris_idea_database::SystemStore,
                &settings.ai.endpoint,
            )
            .is_some();
        let mut answer = json!({
            "backend": settings.ai.claude_backend().id(),
            "program": program,
            "sign_in": sign_in,
            "max_sessions": settings.ai.claude_plan_max_sessions(),
            "project_config": kinds(ferris_idea_ai::claude_config::Level::Project),
            "user_config": kinds(ferris_idea_ai::claude_config::Level::Mine),
            "sessions": sessions,
            "last_error": last_error,
        });
        let setup = setup_json(&self.claude_setup(&settings.ai, status, key_stored));
        if let (Some(a), Value::Object(s)) = (answer.as_object_mut(), setup) {
            a.extend(s);
        }
        answer
    }
}

#[tool_router(router = claude_plan_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Claude on the person's own plan (SPEC-0368), read only: backend, program, sign-in (no account details), sessions, last error, the Claude Agent's sign-in token state (`agent_sign_in`, never the entry). Also: per-feature `features` lines and `next_step`."
    )]
    async fn claude_plan(&self) -> Result<CallToolResult, McpError> {
        let program = self
            .ide_settings_file
            .as_ref()
            .map(|f| ferris_idea_core::load_ide_settings(f).ai.claude_program)
            .unwrap_or_default();
        let status = claude_plan::latest(&program);
        json_result(self.claude_plan_answer(status.as_ref()))
    }

    #[tool(
        description = "Finds and checks Claude Code and its sign-in now (runs only --version and auth status); answers as claude_plan."
    )]
    async fn claude_plan_check(&self) -> Result<CallToolResult, McpError> {
        let program = self
            .ide_settings_file
            .as_ref()
            .map(|f| ferris_idea_core::load_ide_settings(f).ai.claude_program)
            .unwrap_or_default();
        let status = tokio::task::spawn_blocking(move || claude_plan::check_now(&program))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(self.claude_plan_answer(Some(&status)))
    }

    #[tool(description = "Stops a plan session as Stop does. Needs `agents`.")]
    async fn claude_plan_stop(
        &self,
        Parameters(args): Parameters<ClaudePlanStopArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Agents).await?;
        let invalid = |m: String| McpError::invalid_params(m, None);
        let s = self.agent_host.snapshot(&args.id).map_err(invalid)?;
        if s.agent != "claude-plan" {
            return Err(invalid(format!("`{}` is no plan session", args.id)));
        }
        self.agent_host.cancel(&args.id).map_err(invalid)?;
        json_result(json!({"stopped": args.id}))
    }
}
