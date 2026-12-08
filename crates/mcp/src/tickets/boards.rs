//! The Scrum, Gantt and Eisenhower boards over MCP (`SPEC-0352` v4 behaviour 72):
//! `ticket_scrum`, `gantt_schedule` and `ticket_eisenhower` read the workspace's store without a
//! right and mark ticket text as untrusted data.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::tickets::plan_boards::{self as pb, Quadrant};
use ferris_idea_core::tickets::planning::Day;
use ferris_idea_core::tickets::{self as tk, Loaded, Ticket, UNTRUSTED, board};
use ferris_idea_core::tickets::{baseline, cfd};

use super::{filter_of, invalid};
use crate::effects::{Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("gantt_schedule", &[], Dry::None, &[], &[]),
    tool("ticket_eisenhower", &[], Dry::None, &[], &[]),
    tool("ticket_flow", &[], Dry::None, &[], &[]),
    tool("ticket_scrum", &[], Dry::None, &[], &[]),
];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("gantt_schedule", crate::groups::Group::Ide),
    ("ticket_eisenhower", crate::groups::Group::Ide),
    ("ticket_flow", crate::groups::Group::Ide),
    ("ticket_scrum", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("gantt_schedule", &[crate::untrusted::Source::Records]),
    ("ticket_eisenhower", &[crate::untrusted::Source::Records]),
    ("ticket_flow", &[crate::untrusted::Source::Records]),
    ("ticket_scrum", &[crate::untrusted::Source::Records]),
];

/// Arguments of `ticket_scrum`, `gantt_schedule` and `ticket_eisenhower`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanBoardArgs {
    /// The day to compute for, `YYYY-MM-DD` (default today in UTC).
    pub today: Option<String>,
    /// ticket_scrum: the iteration to show (default the current, else the next, else the last).
    pub iteration: Option<String>,
    /// ticket_eisenhower: days ahead of a due date that make an item urgent (default the user's
    /// board setting, 3).
    pub urgent_days: Option<u32>,
    /// gantt_schedule: compare with this saved baseline (gantt_baseline).
    pub baseline: Option<String>,
    /// Only these kinds.
    #[serde(default)]
    pub kind: Vec<String>,
    /// Only this assignee (`person:<name>` or `agent:<name>`).
    pub assignee: Option<String>,
    /// Only items with this label.
    pub label: Option<String>,
    /// Full-text query over the items.
    pub query: Option<String>,
    /// ticket_scrum: show failed and cancelled items of the iteration.
    pub show_closed: Option<bool>,
    /// Rows per list (default 50, at most 200).
    pub limit: Option<usize>,
}

/// Arguments of `ticket_flow` (`SPEC-0352` v6 behaviour 84).
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketFlowArgs {
    /// Last day, YYYY-MM-DD (default today).
    pub today: Option<String>,
    /// Days, default the user's setting.
    pub days: Option<u32>,
    #[serde(default)]
    pub kind: Vec<String>,
    pub assignee: Option<String>,
    pub label: Option<String>,
    pub query: Option<String>,
    /// Count failed and cancelled.
    pub show_closed: Option<bool>,
}

pub(super) fn card(t: &Ticket) -> Value {
    let p = &t.item.planning;
    json!({
        "key": t.key,
        "id": t.item.id,
        "kind": t.item.kind,
        "title": t.item.title,
        "state": t.item.state,
        "priority": t.item.priority,
        "assignee": t.item.assignee.as_ref().map(ToString::to_string),
        "estimate": p.estimate,
        "iteration": p.iteration,
        "due": p.due.map(|d| d.to_string()),
        "urgent": p.urgent,
        "state_verified": t.state_verified,
    })
}

impl IdeServer {
    /// The store, its items, the items under the filter, today and the user's board settings.
    pub(super) fn plan_board_input(
        &self,
        args: &PlanBoardArgs,
    ) -> Result<(tk::Store, Loaded, Vec<String>, Day, board::BoardSettings), McpError> {
        let today = match args.today.as_deref() {
            Some(s) => Day::parse(s.trim())
                .ok_or_else(|| invalid(format!("`today` is a date YYYY-MM-DD, not `{s}`")))?,
            None => Day::today(),
        };
        let grant_file = self.ticket_grant_file()?;
        let (settings, settings_problem) =
            board::load_board_settings(&board::boards_file(&grant_file), self.workspace.root());
        let (store, problem) = self.open_ticket_store()?;
        let loaded = store.load();
        let mut problems = loaded.problems.clone();
        problems.extend(problem);
        problems.extend(settings_problem);
        Ok((store, loaded, problems, today, settings))
    }

    pub(super) fn shown<'a>(
        &self,
        loaded: &'a Loaded,
        args: &PlanBoardArgs,
    ) -> Result<Vec<&'a Ticket>, McpError> {
        let filter = filter_of(&args.kind, &[], None, &args.assignee, &args.label, &None)?;
        Ok(
            match args.query.as_deref().filter(|q| !q.trim().is_empty()) {
                Some(q) => tk::search(&loaded.tickets, q, &filter)
                    .into_iter()
                    .map(|h| h.ticket)
                    .collect(),
                None => loaded
                    .tickets
                    .iter()
                    .filter(|t| filter.matches(t))
                    .collect(),
            },
        )
    }
}

#[tool_router(router = ticket_boards_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Scrum board of this workspace's tickets (SPEC-0352 v4): `backlog` (open items without an iteration or `carried_from` an ended one, by priority then age) with points and unestimated count; `iterations`; the chosen `iteration` (current, else next, else last) with `days_left` and `groups` to do / in progress / done with points; `days` (remaining, done, scope, ideal from the event log); `velocity` of the last six ended iterations, `velocity_mean` of three; `unestimated`, `unverified`. `today` YYYY-MM-DD. Filters: kind, assignee, label, query. Needs no right."
    )]
    async fn ticket_scrum(
        &self,
        Parameters(args): Parameters<PlanBoardArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, loaded, problems, today, settings) = self.plan_board_input(&args)?;
        let shown = self.shown(&loaded, &args)?;
        let s = pb::scrum(
            &loaded,
            &shown,
            args.iteration.as_deref(),
            today,
            args.show_closed.unwrap_or(false),
        )
        .map_err(invalid)?;
        let limit = args.limit.unwrap_or(50).clamp(1, 200);
        json_result(json!({
            "today": today,
            "estimate_unit": settings.estimate_unit.name(),
            "backlog": s.backlog.iter().take(limit).map(|r| {
                let mut c = card(r.ticket);
                c["carried_from"] = json!(r.carried_from);
                c
            }).collect::<Vec<_>>(),
            "backlog_total": s.backlog.len(),
            "backlog_points": s.backlog_points,
            "backlog_unestimated": s.backlog_unestimated,
            "iterations": loaded.iterations,
            "iteration": s.iteration,
            "days_left": s.days_left,
            "groups": s.groups.iter().map(|g| json!({
                "name": g.name,
                "points": g.points,
                "total": g.tickets.len(),
                "items": g.tickets.iter().take(limit).map(|t| card(t)).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "days": s.days,
            "velocity": s.velocity,
            "velocity_mean": s.velocity_mean,
            "unestimated": s.unestimated,
            "unverified": s.unverified,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }

    #[tool(
        description = "Gantt schedule of this workspace's tickets by the critical path method (SPEC-0352 v4): finish-to-start dependencies, duration due − start + 1, else `duration`, else 1 day, milestones 0; done items fixed from the event log. Per item: key, title, kind, state, duration, `start`/`finish` (earliest, finish exclusive), `latest_start`, `latest_finish`, `slack`, `critical`, `late_by`, `milestone`, `done`, depends_on; `critical_path` keys, `finish`, `cycles` left out. `today` YYYY-MM-DD. Filters choose rows. Needs no right. With `baseline` (v7): baseline_start, baseline_finish, variance_days per item, finish_variance_days."
    )]
    async fn gantt_schedule(
        &self,
        Parameters(args): Parameters<PlanBoardArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, loaded, problems, today, _) = self.plan_board_input(&args)?;
        let shown: std::collections::BTreeSet<&str> = self
            .shown(&loaded, &args)?
            .iter()
            .map(|t| t.item.id.as_str())
            .collect();
        let s = pb::schedule(&loaded, today);
        let base = args
            .baseline
            .as_deref()
            .map(|n| baseline::load(store.root(), n.trim()))
            .transpose()
            .map_err(invalid)?;
        let variance = base.as_ref().map(|b| baseline::variances(b, &s));
        let limit = args.limit.unwrap_or(200).clamp(1, 500);
        let key = |i: usize| s.bars[i].ticket.key.clone();
        let rows: Vec<Value> = s
            .bars
            .iter()
            .filter(|b| shown.contains(b.ticket.item.id.as_str()))
            .take(limit)
            .map(|b| {
                let mut row = json!({
                    "key": b.ticket.key,
                    "title": b.ticket.item.title,
                    "kind": b.ticket.item.kind,
                    "state": b.ticket.item.state,
                    "duration": b.duration,
                    "start": b.start,
                    "finish": b.finish,
                    "latest_start": b.latest_start,
                    "latest_finish": b.latest_finish,
                    "slack": b.slack,
                    "critical": b.critical,
                    "late_by": b.late_by,
                    "milestone": b.milestone(),
                    "done": b.done,
                    "due": b.ticket.item.planning.due,
                    "depends_on": b.depends_on.iter().map(|&d| key(d)).collect::<Vec<_>>(),
                });
                if let (Some(base), Some(v)) = (&base, &variance) {
                    let e = base.entry(&b.ticket.item.id);
                    row["baseline_start"] = json!(e.map(|e| e.start));
                    row["baseline_finish"] = json!(e.map(|e| e.finish));
                    row["variance_days"] = json!(v.get(&b.ticket.item.id));
                }
                row
            })
            .collect();
        let finish_variance = base.as_ref().and_then(|b| Some(s.finish?.0 - b.finish?.0));
        json_result(json!({
            "today": today,
            "baseline": base.as_ref().map(|b| &b.name),
            "finish_variance_days": finish_variance,
            "items": rows,
            "critical_path": s.critical_path.iter().map(|&i| key(i)).collect::<Vec<_>>(),
            "finish": s.finish,
            "cycles": s.cycles,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }

    #[tool(
        description = "Eisenhower matrix of this workspace's open tickets (SPEC-0352 v4): important = priority high or critical; urgent = `urgent` or due within `urgent_days` (default the user's setting) or past. Quadrants do_now, plan, hand_off, later with counts and items; no epics or milestones. Move with ticket_update `priority`, `urgent`. `today` YYYY-MM-DD. Needs no right."
    )]
    async fn ticket_eisenhower(
        &self,
        Parameters(args): Parameters<PlanBoardArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, loaded, problems, today, settings) = self.plan_board_input(&args)?;
        let days = match args.urgent_days {
            Some(d) if d > board::URGENT_DAYS_MAX => {
                return Err(invalid(format!(
                    "`urgent_days` is 0 to {}, not {d}",
                    board::URGENT_DAYS_MAX
                )));
            }
            Some(d) => d,
            None => settings.urgent_days,
        };
        let shown = self.shown(&loaded, &args)?;
        let limit = args.limit.unwrap_or(50).clamp(1, 200);
        let quadrants: Vec<Value> = pb::matrix(&shown, today, days)
            .into_iter()
            .map(|(q, items): (Quadrant, Vec<&Ticket>)| {
                json!({
                    "quadrant": q.name(),
                    "label": q.label(),
                    "total": items.len(),
                    "items": items.iter().take(limit).map(|t| card(t)).collect::<Vec<_>>(),
                })
            })
            .collect();
        json_result(json!({
            "today": today,
            "urgent_days": days,
            "quadrants": quadrants,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }

    #[tool(
        description = "Cumulative flow diagram of this workspace's tickets (SPEC-0352 v6): for `days` days (7 to 365) up to `today` the items per state at each day's end from the event log: `states` (failed, cancelled with `show_closed`), `days` with `day` and `counts`, `last`, `done_in_period`, `unverified`. Filters: kind, assignee, label, query. Needs no right."
    )]
    async fn ticket_flow(
        &self,
        Parameters(args): Parameters<TicketFlowArgs>,
    ) -> Result<CallToolResult, McpError> {
        let plan = PlanBoardArgs {
            today: args.today.clone(),
            kind: args.kind.clone(),
            assignee: args.assignee.clone(),
            label: args.label.clone(),
            query: args.query.clone(),
            ..PlanBoardArgs::default()
        };
        let (store, loaded, problems, today, settings) = self.plan_board_input(&plan)?;
        let (lo, hi) = cfd::DAYS_BOUNDS;
        let days = args.days.unwrap_or(settings.flow_days);
        if !(lo..=hi).contains(&days) {
            return Err(invalid(format!("`days` is {lo} to {hi}, not {days}")));
        }
        let shown = self.shown(&loaded, &plan)?;
        let c = cfd::cfd(&shown, today, days, args.show_closed.unwrap_or(false));
        let last: serde_json::Map<String, Value> = c
            .last()
            .into_iter()
            .map(|(s, n)| (s.name().to_owned(), json!(n)))
            .collect();
        json_result(json!({
            "today": today,
            "period_days": days,
            "states": c.states,
            "days": c.days,
            "last": last,
            "done_in_period": c.done_in_period,
            "unverified": c.unverified,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }
}
