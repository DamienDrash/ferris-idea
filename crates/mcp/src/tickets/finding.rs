//! Findings filed by agents over MCP (`SPEC-0352` v8 behaviours 125–128): `ticket_finding` files
//! a `finding` with its fingerprint, or comments the open item that has it already.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::tickets::findings::Filing;
use ferris_idea_core::tickets::{Kind, NewItem};

use super::{LinkArg, caller, invalid, priority_named};
use crate::effects::{Change, Dry, TICKET_WRITE, ToolEffect, tool};
use crate::{IdeServer, unix_time};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ticket_finding", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
];

/// This module's tools that change only Ferris IDEA's own files (`SPEC-0220`, ADR-0035).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "ticket_finding",
    "the ticket store, written only by the ticket tools",
)];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("ticket_finding", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("ticket_finding", &[crate::untrusted::Source::Records])];

/// Arguments of `ticket_finding`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketFindingArgs {
    /// One line, 1 to 200 characters.
    pub title: String,
    /// Markdown, up to 64 KiB.
    pub description: Option<String>,
    /// inspection, test, build, review, security or other.
    pub source: String,
    /// 1 to 500 characters on one line that stay the same when the same problem is found again
    /// (for example the inspection, the file and the symbol).
    pub fingerprint: String,
    /// low, normal (default), high, critical; other than normal needs a person.
    pub priority: Option<String>,
    /// Labels besides the fingerprint's.
    #[serde(default)]
    pub labels: Vec<String>,
    /// Links of the new item.
    #[serde(default)]
    pub links: Vec<LinkArg>,
    /// Also link this MCP session (`agent-session`) to a new item.
    pub link_session: Option<bool>,
    /// Default true; false writes and needs `ticket-write`.
    pub dry_run: Option<bool>,
}

#[tool_router(router = ticket_finding_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "File what you found as a `finding` ticket (SPEC-0352 v8): `title`, `description`, `source` (inspection, test, build, review, security, other) and `fingerprint` (what stays the same when the same problem is found again). The fingerprint becomes the label fp-<hash> beside source-<source>: when an open item has it, nothing new is filed and that item gets a \"Found again\" comment at most once an hour; when only closed items have it, a new item links the newest of them. Call once per finding. Dry run by default (`would_create`/`would_comment`); dry_run=false needs `ticket-write`; a non-normal priority needs a person's confirmation."
    )]
    async fn ticket_finding(
        &self,
        Parameters(args): Parameters<TicketFindingArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let mut new = NewItem::new(Kind::Finding, args.title.clone());
        new.description = args.description.clone().unwrap_or_default();
        if let Some(p) = &args.priority {
            new.priority = priority_named(p)?;
        }
        new.labels = args.labels.iter().cloned().collect();
        new.links = args
            .links
            .iter()
            .map(|l| self.link_arg(&loaded, l))
            .collect::<Result<_, _>>()?;
        new.links.extend(self.session_link(args.link_session)?);
        let filing = store
            .plan_finding(
                &loaded,
                new,
                &args.source,
                args.fingerprint.trim(),
                &caller(),
                unix_time(),
            )
            .map_err(invalid)?;
        let dry_run = args.dry_run.unwrap_or(true);
        match filing {
            Filing::Create(plan) => {
                let outcome = if dry_run { "would_create" } else { "created" };
                self.write_ticket_plan_with(
                    &store,
                    &loaded,
                    plan,
                    Some(dry_run),
                    json!({"outcome": outcome}),
                )
                .await
            }
            Filing::FoundAgain { key, comment } => {
                let outcome = if dry_run {
                    "would_comment"
                } else {
                    "found_again"
                };
                let extra = json!({"outcome": outcome, "found": key});
                match comment {
                    Some(plan) => {
                        self.write_ticket_plan_with(&store, &loaded, plan, Some(dry_run), extra)
                            .await
                    }
                    None => {
                        let mut v = extra;
                        v["comment"] = Value::Null;
                        v["note"] = json!("commented within the last hour; nothing written");
                        v["dry_run"] = json!(dry_run);
                        v["store"] = self.ticket_store_json(&store);
                        crate::json_result(v)
                    }
                }
            }
        }
    }
}
