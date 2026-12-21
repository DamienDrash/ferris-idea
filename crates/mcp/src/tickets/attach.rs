//! Attachments over MCP (`SPEC-0352` v8 behaviours 117–120): `ticket_attach` copies a file of the
//! workspace into the item's folder. A text file is scanned for secrets; a file that is not text
//! needs a person's confirmation for that call. No tool returns an attachment's content or removes
//! one.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::{self as tk, UNTRUSTED, attachments};

use super::{caller, invalid};
use crate::effects::{Change, Dry, TICKET_WRITE, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ticket_attach", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
];

/// This module's tools that change only Ferris IDEA's own files (`SPEC-0220`, ADR-0035).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "ticket_attach",
    "the ticket store, written only by the ticket tools",
)];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("ticket_attach", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("ticket_attach", &[crate::untrusted::Source::Records])];

/// Arguments of `ticket_attach`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketAttachArgs {
    /// The item's key (any case, a unique start) or id.
    pub key: String,
    /// The file, relative to the workspace, without `..` and not through a symbolic link.
    pub path: String,
    /// Default true; false writes and needs `ticket-write`.
    pub dry_run: Option<bool>,
}

#[tool_router(router = ticket_attach_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Attach a file of the workspace to a ticket (SPEC-0352 v8): `key` and `path` (relative, no `..`, no symbolic link, a regular file of at most 10 MiB; at most 20 files and 50 MiB per item; names like .env, *.pem, *.key, id_rsa are refused). The file is copied into the item's folder and never changes; a text file with something that looks like a secret is refused, a file that is not text needs a person's confirmation in the Ferris IDEA window. Dry run by default; dry_run=false needs `ticket-write`. ticket_show lists attachments; no tool returns their content."
    )]
    async fn ticket_attach(
        &self,
        Parameters(args): Parameters<TicketAttachArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let (name, content) =
            attachments::read_in_workspace(self.workspace.root(), args.path.trim())
                .map_err(invalid)?;
        let plan = store
            .plan_attach(&loaded, &args.key, &name, content, &caller(), unix_time())
            .map_err(invalid)?;
        if plan
            .text()
            .is_some_and(|t| ferris_idea_ai::context::mask_secrets(t).1 > 0)
        {
            return Err(invalid(format!(
                "`{name}` looks like it holds a secret (a password, token or key); tickets never hold secrets, in any store. Nothing was written"
            )));
        }
        let key = loaded
            .resolve(&args.key)
            .map(|t| t.key.clone())
            .map_err(invalid)?;
        let dry_run = args.dry_run.unwrap_or(true);
        let mut answer = plan.to_json();
        answer["key"] = json!(key);
        answer["dry_run"] = json!(dry_run);
        answer["store"] = self.ticket_store_json(&store);
        answer["untrusted_data"] = json!(UNTRUSTED);
        if dry_run {
            return json_result(answer);
        }
        self.require(Grant::TicketWrite).await?;
        let approved = !plan.approval_needed.is_empty();
        if approved {
            let what = format!("{} on {key}", plan.approval_needed.join("; "));
            self.confirm_in_window(Grant::TicketWrite.name(), &what)
                .await?;
            answer["approved_by"] = json!(tk::APPROVER);
        }
        store
            .apply_attach(&plan, approved)
            .map_err(|e| McpError::internal_error(e, None))?;
        json_result(answer)
    }
}
