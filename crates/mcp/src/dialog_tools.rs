//! The dialogs tool of the MCP server: the modal dialogs of the IDE and how to make each of their
//! decisions without the window (`SPEC-0281`). Its own tool router and its own rows of the effects
//! table, the groups and the sources of untrusted text: `build.rs` finds them (ADR-0035). Moved out
//! of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Dry, ToolEffect, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The row of this tool in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("dialog_decisions", &[], Dry::None, &[], &[]),
];

/// The group of this tool (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("dialog_decisions", Group::Ide),
];

/// Where the untrusted text of this tool comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[("dialog_decisions", &[])];

/// Arguments of `dialog_decisions` (`SPEC-0281`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DialogDecisionsArgs {
    /// One dialog's id (e.g. `delete-file`); all dialogs when left out.
    pub id: Option<String>,
}

#[tool_router(router = dialog_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The modal dialogs of the IDE and how to make each of their decisions without the window: per answer the MCP tool with the arguments that matter, or why an answer is reserved for the user. Every tool also runs from a shell as `ferris-idea call <folder> <tool> '<json arguments>'`. With `id`, one dialog. Dialog fields: id, title, spec, whether it is a native alert or drawn by Ferris IDEA, and per answer."
    )]
    async fn dialog_decisions(
        &self,
        Parameters(args): Parameters<DialogDecisionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let list: Vec<&dialogs::Dialog> = match args.id.as_deref() {
            None => dialogs::DIALOGS.iter().collect(),
            Some(id) => vec![dialogs::find(id).ok_or_else(|| {
                let ids: Vec<&str> = dialogs::DIALOGS.iter().map(|d| d.id).collect();
                McpError::invalid_params(format!("no dialog {id}; known: {}", ids.join(", ")), None)
            })?],
        };
        json_result(serde_json::json!({ "dialogs": list, "command_line": dialogs::CLI }))
    }
}
