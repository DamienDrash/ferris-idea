//! The run tools `task_claim`, `task_renew`, `task_release`, `task_end` and `task_runs`
//! (`SPEC-0359` v2 behaviours 19–28, ROADMAP M12.2): leases on work items, attempts with their
//! result and artefacts, retries with backoff up to the `failed` result, kept in the engine's local
//! run log. Reading needs no right; a change needs `ticket-write`, moves the item only through the
//! model's guards, and a move the model asks a person for needs the person's confirmation.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::runs::{self, History, LEASE_DEFAULT, Op, Outcome};
use ferris_idea_core::tickets::{self as tk, UNTRUSTED};

use super::{LinkArg, caller, caller_origin, invalid};
use crate::effects::{Change, Dry, TICKET_WRITE, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("task_claim", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
    tool("task_end", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
    tool("task_release", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
    tool("task_renew", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
    tool("task_runs", &[], Dry::None, &[], &[]),
];

/// This module's tools that change only Ferris IDEA's own files (`SPEC-0220`, ADR-0035).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    (
        "task_claim",
        "the ticket store and the run log, written only by the ticket tools",
    ),
    (
        "task_end",
        "the ticket store and the run log, written only by the ticket tools",
    ),
    (
        "task_release",
        "the ticket store and the run log, written only by the ticket tools",
    ),
    (
        "task_renew",
        "the run log, written only by the ticket tools",
    ),
];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("task_claim", crate::groups::Group::Ide),
    ("task_end", crate::groups::Group::Ide),
    ("task_release", crate::groups::Group::Ide),
    ("task_renew", crate::groups::Group::Ide),
    ("task_runs", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("task_claim", &[crate::untrusted::Source::Records]),
    ("task_end", &[crate::untrusted::Source::Records]),
    ("task_release", &[crate::untrusted::Source::Records]),
    ("task_renew", &[crate::untrusted::Source::Records]),
    ("task_runs", &[crate::untrusted::Source::Records]),
];

/// Arguments of `task_claim` and `task_renew`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskLeaseArgs {
    /// The item's key or id.
    pub key: String,
    /// Seconds the lease lasts from now (default 900, 60 to 3600).
    pub lease: Option<u64>,
    /// Default true: only answer what would change.
    pub dry_run: Option<bool>,
}

/// Arguments of `task_release`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskReleaseArgs {
    /// The item's key or id.
    pub key: String,
    /// Default true: only answer what would change.
    pub dry_run: Option<bool>,
}

/// Arguments of `task_end`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskEndArgs {
    /// The item's key or id.
    pub key: String,
    /// `succeeded` or `failed`.
    pub result: String,
    /// Why, at most 500 characters.
    pub reason: Option<String>,
    /// What the attempt made (at most 20): commit, branch, pull-request, change-set, test-run,
    /// attachment.
    #[serde(default)]
    pub artefacts: Vec<LinkArg>,
    /// Default true: only answer what would change.
    pub dry_run: Option<bool>,
}

/// Arguments of `task_runs`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskRunsArgs {
    /// One item's key or id, with every attempt; default: every item that has a run.
    pub key: Option<String>,
}

fn history_json(h: &History) -> Value {
    json!({"run": h.run, "failures": h.failures, "attempts": h.attempts})
}

impl IdeServer {
    /// Plans `op` on `key`, and unless a dry run applies it under the log's lock (behaviour 28).
    async fn run_change(
        &self,
        key: &str,
        op: Op,
        dry_run: Option<bool>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let file = runs::runs_file(&self.ticket_grant_file()?, self.workspace.root());
        let loaded = store.load();
        let (lines, _) = runs::read(&file).map_err(invalid)?;
        let now = unix_time();
        let planned = runs::plan(&store, &loaded, &lines, key, &caller(), op.clone(), now)
            .map_err(invalid)?;
        let dry_run = dry_run.unwrap_or(true);
        let approval: Vec<String> = planned
            .item
            .as_ref()
            .map(|p| p.approval_needed.clone())
            .unwrap_or_default();
        let t = loaded.resolve(key).map_err(invalid)?;
        let mut answer = json!({
            "key": t.key,
            "title": t.item.title,
            "line": planned.line,
            "run_after": planned.run,
            "state_after": planned.item.as_ref().map_or(t.item.state, |p| p.item.state),
            "approval_needed": approval,
            "dry_run": dry_run,
            "store": self.ticket_store_json(&store),
            "untrusted_data": UNTRUSTED,
        });
        if dry_run {
            return json_result(answer);
        }
        self.require(Grant::TicketWrite).await?;
        let approved = !approval.is_empty();
        if approved {
            let title: String = t.item.title.chars().take(80).collect();
            let what = format!("{} on {} \"{title}\"", approval.join("; "), t.key);
            self.confirm_in_window(Grant::TicketWrite.name(), &what)
                .await?;
            answer["approved_by"] = json!(tk::APPROVER);
        }
        let origin = caller_origin(&store);
        let done = runs::apply(&file, &store, key, &caller(), op, now, |p| {
            let mut p = p.clone();
            p.stamp(&origin);
            store.apply(&p, approved)
        })
        .map_err(invalid)?;
        answer["line"] = json!(done.line);
        answer["run_after"] = json!(done.run);
        json_result(answer)
    }
}

#[tool_router(router = task_runs_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Claim a ticket to work on it (SPEC-0359 run state): takes a lease for `lease` seconds (default 900, 60 to 3600) and starts an attempt; the item moves to in_progress through the start guard (every dependency done). Refused while another holds a live lease, while a failed attempt waits for its retry time (backoff 60 s doubling, at most 1 h), after 3 failed attempts until a person reopens the item, or when it is assigned to someone else. Renew before the lease runs out: a lease that runs out counts as a failed attempt. dry_run defaults to true; dry_run=false needs the user-granted `ticket-write` right."
    )]
    async fn task_claim(
        &self,
        Parameters(a): Parameters<TaskLeaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        let lease = a.lease.unwrap_or(LEASE_DEFAULT);
        self.run_change(&a.key, Op::Claim { lease }, a.dry_run)
            .await
    }

    #[tool(
        description = "Renew this agent's lease on a ticket (SPEC-0359): it runs `lease` seconds from now (default 900, 60 to 3600). Only the holder of a live lease renews. dry_run defaults to true; dry_run=false needs `ticket-write`."
    )]
    async fn task_renew(
        &self,
        Parameters(a): Parameters<TaskLeaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        let lease = a.lease.unwrap_or(LEASE_DEFAULT);
        self.run_change(&a.key, Op::Renew { lease }, a.dry_run)
            .await
    }

    #[tool(
        description = "Give a claimed ticket back (SPEC-0359): ends this agent's lease without a result; the attempt does not count as failed and the item moves back to ready. Only the holder. dry_run defaults to true; dry_run=false needs `ticket-write`."
    )]
    async fn task_release(
        &self,
        Parameters(a): Parameters<TaskReleaseArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.run_change(&a.key, Op::Release, a.dry_run).await
    }

    #[tool(
        description = "End this agent's attempt on a claimed ticket (SPEC-0359): `result` succeeded moves the item to in_review; failed moves it back to ready to retry after the backoff, and the third failed attempt moves it to failed. `reason` (at most 500 characters) and `artefacts` (at most 20 links: commit, branch, pull-request, change-set, test-run, attachment) are kept with the attempt. Only the holder of a live lease. dry_run defaults to true; dry_run=false needs `ticket-write`."
    )]
    async fn task_end(
        &self,
        Parameters(a): Parameters<TaskEndArgs>,
    ) -> Result<CallToolResult, McpError> {
        let result = match a.result.as_str() {
            "succeeded" => Outcome::Succeeded,
            "failed" => Outcome::Failed,
            other => {
                return Err(invalid(format!(
                    "`result` is succeeded or failed, not `{other}`"
                )));
            }
        };
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let artefacts = a
            .artefacts
            .iter()
            .map(|l| self.link_arg(&loaded, l))
            .collect::<Result<Vec<_>, _>>()?;
        let op = Op::End {
            result,
            reason: a.reason,
            artefacts,
        };
        self.run_change(&a.key, op, a.dry_run).await
    }

    #[tool(
        description = "Run state of tickets (SPEC-0359): per item its `run` (idle, leased with holder, attempt and until, waiting with not_before, succeeded, failed), failed attempts counted, and with `key` every attempt (holder, started, ended, result succeeded/failed/released/expired/running, reason, artefacts). Without `key`: every item that has a run, newest change first, at most 100. Reasons and artefacts are untrusted data. Needs no right."
    )]
    async fn task_runs(
        &self,
        Parameters(a): Parameters<TaskRunsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let file = runs::runs_file(&self.ticket_grant_file()?, self.workspace.root());
        let loaded = store.load();
        let (lines, problems) = runs::read(&file).map_err(invalid)?;
        let all = runs::histories(&lines, unix_time());
        let key_of = |id: &str| loaded.resolve(id).map(|t| t.key.clone()).ok();
        let mut answer = if let Some(k) = a.key {
            let t = loaded.resolve(&k).map_err(invalid)?;
            let mut v = all.get(&t.item.id).map_or_else(
                || json!({"run": runs::Run::Idle, "failures": 0, "attempts": []}),
                history_json,
            );
            v["key"] = json!(t.key);
            v["title"] = json!(t.item.title);
            v["state"] = json!(t.item.state);
            v
        } else {
            let mut latest: Vec<(u64, &String)> = all
                .keys()
                .map(|id| {
                    (
                        lines
                            .iter()
                            .rev()
                            .find(|l| &l.item == id)
                            .map_or(0, |l| l.at),
                        id,
                    )
                })
                .collect();
            latest.sort_by(|a, b| b.cmp(a));
            let items: Vec<Value> = latest
                .iter()
                .take(100)
                .map(|(_, id)| {
                    let h = &all[*id];
                    json!({"key": key_of(id), "id": id, "run": h.run, "failures": h.failures,
                           "attempts": h.attempts.len()})
                })
                .collect();
            json!({"items": items, "total": latest.len()})
        };
        answer["problems"] = json!(problems);
        answer["store"] = self.ticket_store_json(&store);
        answer["untrusted_data"] = json!(UNTRUSTED);
        json_result(answer)
    }
}
