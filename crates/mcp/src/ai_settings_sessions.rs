//! The MCP tool `ai_settings_sessions` (`SPEC-0363` behaviours 72, 77, 80, ADR-0008): the
//! settings of Settings › Tools › AI Assistant › Sessions and agents. Reading needs no right;
//! writing needs `settings`. The notification switches and the No sign of life seconds are dry
//! runs unless `dry_run: false`. The keyboard approval setting can only be set back to `pointer`:
//! switching the keyboard path on is the person's act in Settings (`Effect::Trust`, rule 12).
//! Its own tool router and rows of the effects table: `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::{AiSessionSettings, KeyboardApproval, NO_SIGN_OF_LIFE_SECS};

use crate::effects::{Change, Dry, SETTINGS, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of the effects table (behaviour 80).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ai_settings_sessions", &[Change::Settings], Dry::DryRun(true), &[], &[SETTINGS]),
];

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("ai_settings_sessions", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tool comes from: nowhere.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("ai_settings_sessions", &[])];

/// Arguments of `ai_settings_sessions`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AiSettingsSessionsArgs {
    /// Notify on needs-me.
    pub notify_needs_me: Option<bool>,
    /// Notify when a turn ends.
    pub notify_turn_end: Option<bool>,
    /// 15-600.
    pub no_sign_of_life_secs: Option<u64>,
    /// Only `pointer`.
    pub keyboard_approval: Option<String>,
    /// Default true.
    pub dry_run: Option<bool>,
}

/// The section as MCP shows it.
fn shown(s: &AiSessionSettings) -> serde_json::Value {
    json!({
        "notify_needs_me": s.notify_needs_me,
        "notify_turn_end": s.notify_turn_end,
        "no_sign_of_life_secs": s.no_sign_of_life_secs,
        "keyboard_approval": s.keyboard_approval.id(),
    })
}

#[tool_router(router = ai_settings_sessions_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "AI Chat session settings (SPEC-0363). No arguments: read. Writes need `settings`; dry run unless dry_run=false. keyboard_approval only to `pointer`."
    )]
    async fn ai_settings_sessions(
        &self,
        Parameters(args): Parameters<AiSettingsSessionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let file = self.ide_settings_file.clone().ok_or_else(|| {
            McpError::internal_error("no settings folder (HOME is not set)", None)
        })?;
        let read = ferris_idea_core::load_ide_settings(&file);
        let before = read.ai.sessions.clone();
        let mut after = before.clone();
        let mut to_pointer = false;
        if let Some(k) = &args.keyboard_approval {
            match KeyboardApproval::from_id(k) {
                Some(KeyboardApproval::Pointer) => {
                    to_pointer = before.keyboard_approval != KeyboardApproval::Pointer;
                    after.keyboard_approval = KeyboardApproval::Pointer;
                }
                Some(_) => {
                    return Err(invalid(format!(
                        "reserved: `keyboard_approval` `{k}` lets keys approve agents' requests; only the person switches it on in Settings (SPEC-0363 behaviour 30). Over MCP it can only be set back to `pointer`."
                    )));
                }
                None => {
                    return Err(invalid(format!(
                        "unknown `keyboard_approval` `{k}`: pointer, space_twice or system_check"
                    )));
                }
            }
        }
        if let Some(secs) = args.no_sign_of_life_secs {
            let (lo, hi) = NO_SIGN_OF_LIFE_SECS;
            if !(lo..=hi).contains(&secs) {
                return Err(invalid(format!(
                    "`no_sign_of_life_secs` {secs} is out of range: {lo} to {hi}"
                )));
            }
            after.no_sign_of_life_secs = secs;
        }
        if let Some(on) = args.notify_needs_me {
            after.notify_needs_me = on;
        }
        if let Some(on) = args.notify_turn_end {
            after.notify_turn_end = on;
        }
        if after == before {
            return json_result(json!({ "settings": shown(&before), "changed": false }));
        }
        self.require(ferris_idea_core::Grant::Settings).await?;
        // Setting the keyboard path back to Pointer only is never held back by a dry run: it only
        // takes a way of approving away (rule 12).
        let dry_run = args.dry_run.unwrap_or(true);
        let write = if dry_run {
            let mut only = before.clone();
            only.keyboard_approval = after.keyboard_approval;
            to_pointer.then_some(only)
        } else {
            Some(after.clone())
        };
        if let Some(w) = write {
            let mut all = read.clone();
            all.ai.sessions = w;
            ferris_idea_core::save_ide_changes(&file, &read, &all.clamped())
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        json_result(json!({
            "settings": shown(&after),
            "before": shown(&before),
            "changed": true,
            "dry_run": dry_run,
            "written": !dry_run || to_pointer,
        }))
    }
}
