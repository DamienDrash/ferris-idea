//! The ticket tools `ticket_list`, `ticket_search`, `ticket_show`, `ticket_create`,
//! `ticket_comment`, `ticket_update` and `ticket_store` (`SPEC-0352` behaviours 15–29, ROADMAP
//! M20.1, M20.2): the work items of `ferris_idea_core::tickets` over MCP. Reading needs no right;
//! changing needs `ticket-write`, and some changes a person's confirmation in the window for that
//! one call. Ticket text is untrusted data in every answer. Their own tool router, joined to the
//! server's in [`IdeServer::all_tools`].

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::{
    self as tk, Actor, Criterion, EVENTS_SHOWN, Filter, ItemChange, Kind, Link, LinkKind, Loaded,
    NewItem, Plan, Priority, State, Store, StoreKind, Ticket, UNTRUSTED, board, costs,
};

use crate::effects::{ASKS, Change, Dry, SETTINGS, TICKET_WRITE, ToolEffect, tool};
use crate::{Asked, CALL, IdeServer, json_result, unix_time, window};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("ticket_board", &[Change::Settings], Dry::DryRun(true), &[], &[SETTINGS]),
    tool("ticket_comment", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
    tool("ticket_create", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
    tool("ticket_list", &[], Dry::None, &[], &[]),
    tool("ticket_search", &[], Dry::None, &[], &[]),
    tool("ticket_show", &[], Dry::None, &[], &[]),
    tool("ticket_store", &[Change::Settings], Dry::DryRun(true), &[], &[SETTINGS, ASKS]),
    tool("ticket_update", &[Change::Files], Dry::DryRun(true), &[], &[TICKET_WRITE]),
];

/// This module's tools that change only Ferris IDEA's own files and the like (`SPEC-0220`, ADR-0035).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    ("ticket_comment", "the ticket store: a new comment file"),
    ("ticket_create", "the ticket store: a new item folder"),
    (
        "ticket_update",
        "the ticket store, written only by the ticket tools",
    ),
];

/// Items one list or search answers by default and at most (behaviour 25).
const LIMIT_DEFAULT: usize = 50;
const LIMIT_MAX: usize = 200;

/// Counter for the keys of confirmations, so that no answer is remembered for another call
/// (behaviour 19).
static CONFIRMATIONS: AtomicU64 = AtomicU64::new(0);

/// A link in tool arguments.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkArg {
    /// branch, commit, pull-request, change-set, test-run, agent-session, ticket (a key or id of
    /// the store) or attachment (a workspace-relative path or an https:// address).
    pub kind: String,
    /// What it points to.
    pub target: String,
}

/// An acceptance criterion in tool arguments.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CriterionArg {
    /// What must hold (1 to 500 characters, one line).
    pub text: String,
    /// Whether it holds (default false).
    #[serde(default)]
    pub met: bool,
}

/// Arguments of `ticket_list`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketListArgs {
    /// Only these kinds: task, bug, finding, question, epic, milestone, incident, improvement.
    #[serde(default)]
    pub kind: Vec<String>,
    /// Only these states: proposed, ready, assigned, in_progress, in_review, done, blocked,
    /// failed, cancelled.
    #[serde(default)]
    pub state: Vec<String>,
    /// true: only open items (not done, cancelled or failed); false: only those.
    pub open: Option<bool>,
    /// Only items of this assignee, `person:<name>` or `agent:<name>`.
    pub assignee: Option<String>,
    /// Only items with this label.
    pub label: Option<String>,
    /// Only items of this priority: low, normal, high, critical.
    pub priority: Option<String>,
    /// Items to answer (default 50, at most 200).
    pub limit: Option<usize>,
    /// Items to skip first (default 0).
    pub offset: Option<usize>,
}

/// Arguments of `ticket_search`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketSearchArgs {
    /// Words that must all occur (ignoring case) in the key, kind, title, description, labels or
    /// comments.
    pub query: String,
    /// Only these kinds.
    #[serde(default)]
    pub kind: Vec<String>,
    /// Only these states.
    #[serde(default)]
    pub state: Vec<String>,
    /// true: only open items; false: only finished ones.
    pub open: Option<bool>,
    /// Only items of this assignee.
    pub assignee: Option<String>,
    /// Only items with this label.
    pub label: Option<String>,
    /// Only items of this priority.
    pub priority: Option<String>,
    /// Hits to answer (default 50, at most 200).
    pub limit: Option<usize>,
    /// Hits to skip first.
    pub offset: Option<usize>,
}

/// Arguments of `ticket_show`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketShowArgs {
    /// The item's key (`T-7K3QDX`, with or without prefix, any case, or a longer start) or id.
    pub key: String,
}

/// Arguments of `ticket_create`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketCreateArgs {
    /// task, bug, finding, question; epic, milestone, incident and improvement need a person's
    /// confirmation.
    pub kind: String,
    /// One line, 1 to 200 characters.
    pub title: String,
    /// Markdown, up to 64 KiB.
    pub description: Option<String>,
    /// low, normal (default), high, critical; other than normal needs a person's confirmation.
    pub priority: Option<String>,
    /// Labels (at most 20, each 1 to 40 characters without white space).
    #[serde(default)]
    pub labels: Vec<String>,
    /// `person:<name>` or `agent:<name>`; anyone but yourself needs a person's confirmation.
    pub assignee: Option<String>,
    /// Key or id of the parent item.
    pub parent: Option<String>,
    /// Keys or ids of items this one depends on.
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// Links to branches, commits, pull requests, change sets, test runs, agent sessions,
    /// other items and attachments.
    #[serde(default)]
    pub links: Vec<LinkArg>,
    /// Acceptance criteria, each one line; all must be met before `done`.
    #[serde(default)]
    pub criteria: Vec<String>,
    /// Also link this MCP session (`agent-session`) when the server records sessions.
    pub link_session: Option<bool>,
    /// Only show what would be written (default true); false writes and needs `ticket-write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `ticket_comment`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketCommentArgs {
    /// The item's key or id.
    pub key: String,
    /// Markdown, 1 byte to 64 KiB.
    pub text: String,
    /// Also link this MCP session (`agent-session`) when the server records sessions.
    pub link_session: Option<bool>,
    /// Only show what would be written (default true); false writes and needs `ticket-write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `ticket_update`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketUpdateArgs {
    /// The item's key or id.
    pub key: String,
    /// New kind: task, bug, finding, question, epic, milestone, incident, improvement; other
    /// than the first four needs a person's confirmation.
    pub kind: Option<String>,
    /// New title; of an item someone else created it needs a person's confirmation.
    pub title: Option<String>,
    /// New description; of an item someone else created it needs a person's confirmation.
    pub description: Option<String>,
    /// New state along the transition table; done and cancelled need a person's confirmation.
    pub state: Option<String>,
    /// New priority; needs a person's confirmation.
    pub priority: Option<String>,
    /// New assignee, `person:<name>` or `agent:<name>`, or "" to clear; anyone but yourself
    /// needs a person's confirmation.
    pub assignee: Option<String>,
    /// Labels to add.
    #[serde(default)]
    pub add_labels: Vec<String>,
    /// Labels to remove.
    #[serde(default)]
    pub remove_labels: Vec<String>,
    /// Key or id of the new parent, or "" to clear.
    pub parent: Option<String>,
    /// Keys or ids to depend on.
    #[serde(default)]
    pub add_depends_on: Vec<String>,
    /// Keys or ids to depend on no more.
    #[serde(default)]
    pub remove_depends_on: Vec<String>,
    /// Links to add.
    #[serde(default)]
    pub add_links: Vec<LinkArg>,
    /// Links to remove.
    #[serde(default)]
    pub remove_links: Vec<LinkArg>,
    /// The acceptance criteria, replacing all of them.
    pub criteria: Option<Vec<CriterionArg>>,
    /// Estimate 1 to 999 in the workspace's unit, 0 to clear; needs a person's confirmation.
    pub estimate: Option<u32>,
    /// Iteration name of the store, "" to clear; needs a person's confirmation.
    pub iteration: Option<String>,
    /// Start date `YYYY-MM-DD`, "" to clear; needs a person's confirmation.
    pub start: Option<String>,
    /// Due date `YYYY-MM-DD`, "" to clear; needs a person's confirmation.
    pub due: Option<String>,
    /// Duration in days 1 to 365, 0 to clear; needs a person's confirmation.
    pub duration: Option<u32>,
    /// Urgent for the Eisenhower matrix; needs a person's confirmation.
    pub urgent: Option<bool>,
    /// Rank it just before this item (key or id); needs a person's confirmation.
    pub rank_before: Option<String>,
    /// Rank it just after this item (key or id); needs a person's confirmation.
    pub rank_after: Option<String>,
    /// Also link this MCP session (`agent-session`) when the server records sessions.
    pub link_session: Option<bool>,
    /// Only show what would be written (default true); false writes and needs `ticket-write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `ticket_board`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketBoardArgs {
    /// Words that must all occur in a card's item (the search of ticket_search); cards then stand
    /// in the search's ranking.
    pub query: Option<String>,
    /// Only these kinds.
    #[serde(default)]
    pub kind: Vec<String>,
    /// Only items of this assignee, `person:<name>` or `agent:<name>`.
    pub assignee: Option<String>,
    /// Only items with this label.
    pub label: Option<String>,
    /// Only items of this priority.
    pub priority: Option<String>,
    /// Cards of done, failed and cancelled items too (default false: those columns only count).
    pub show_closed: Option<bool>,
    /// Cards per column (default 50, at most 200).
    pub limit: Option<usize>,
    /// Set WIP limits of open states: state name to limit (1 to 99, 0 removes it).
    pub set_wip: Option<std::collections::BTreeMap<String, u32>>,
    /// Set the swimlanes: none, assignee or kind.
    pub set_swimlanes: Option<String>,
    /// Set the board of the workspace: list, board (Kanban), scrum, gantt, eisenhower, flow, todo,
    /// scrumban, lean, roadmap.
    pub set_view: Option<String>,
    /// Set the unit of estimates: points or hours (only a label).
    pub set_estimate_unit: Option<String>,
    /// Set the days ahead of a due date that make an item urgent, 0 to 90.
    pub set_urgent_days: Option<u32>,
    /// Set the stages (SPEC-0352 v7): adjacent states proposed..blocked under a name with one
    /// WIP limit; an empty list removes them.
    pub set_stages: Option<Vec<StageArg>>,
    /// Set the roadmap's scale: months or quarters.
    pub set_roadmap_scale: Option<String>,
    /// Set the Lean board's period: 14, 30 or 90 days.
    pub set_lean_days: Option<u32>,
    /// Set Scrumban's planning trigger, 0 (off) to 99.
    pub set_ready_trigger: Option<u32>,
    /// Scrumban: the iteration shown (default: the current one).
    pub iteration: Option<String>,
    /// Scrumban: the day, YYYY-MM-DD (default today).
    pub today: Option<String>,
    /// With a set_ argument: only show what would change (default true); false needs the
    /// `settings` right.
    pub dry_run: Option<bool>,
}

/// A stage of `ticket_board`'s `set_stages`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StageArg {
    /// Its name, a label.
    pub name: String,
    /// Its states, adjacent in column order.
    pub states: Vec<String>,
    /// WIP limit over its states, 1 to 99.
    pub wip: Option<u32>,
}

/// Arguments of `ticket_store`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TicketStoreArgs {
    /// Choose the store: `private` (beside your settings, the default) or `repository`
    /// (`.ferris-idea/work/` in the project, readable by everyone who can read the repository).
    pub store: Option<String>,
    /// Only show what would change (default true); false needs the `settings` right, and
    /// choosing the repository store a person's confirmation in the window.
    pub dry_run: Option<bool>,
}

fn invalid(m: impl Into<String>) -> McpError {
    McpError::invalid_params(m.into(), None)
}

fn named<T>(
    what: &str,
    value: &str,
    from: fn(&str) -> Option<T>,
    all: String,
) -> Result<T, McpError> {
    from(value).ok_or_else(|| invalid(format!("`{value}` is no {what}; one of {all}")))
}

fn kind_named(v: &str) -> Result<Kind, McpError> {
    named("kind", v, Kind::from_name, Kind::names())
}

fn state_named(v: &str) -> Result<State, McpError> {
    named("state", v, State::from_name, State::names())
}

fn priority_named(v: &str) -> Result<Priority, McpError> {
    named("priority", v, Priority::from_name, Priority::names())
}

fn actor_named(v: &str) -> Result<Actor, McpError> {
    Actor::parse(v).map_err(invalid)
}

#[allow(clippy::too_many_arguments)]
fn filter_of(
    kind: &[String],
    state: &[String],
    open: Option<bool>,
    assignee: &Option<String>,
    label: &Option<String>,
    priority: &Option<String>,
) -> Result<Filter, McpError> {
    Ok(Filter {
        kinds: kind
            .iter()
            .map(|k| kind_named(k))
            .collect::<Result<_, _>>()?,
        states: state
            .iter()
            .map(|s| state_named(s))
            .collect::<Result<_, _>>()?,
        open,
        assignee: assignee.clone(),
        label: label.clone(),
        priority: priority.as_deref().map(priority_named).transpose()?,
    })
}

fn page(limit: Option<usize>, offset: Option<usize>) -> (usize, usize) {
    (
        limit.unwrap_or(LIMIT_DEFAULT).clamp(1, LIMIT_MAX),
        offset.unwrap_or(0),
    )
}

/// The calling agent: `agent:<client name>` (behaviour 5).
fn caller() -> Actor {
    let client = CALL.try_with(|c| c.client.clone()).unwrap_or_default();
    let name: String = client
        .chars()
        .filter(|c| !c.is_control())
        .take(tk::NAME_MAX)
        .collect();
    let name = name.trim();
    Actor::agent(if name.is_empty() {
        "an unnamed client"
    } else {
        name
    })
}

/// The caller's origin: its program, the model of its profile in the team and the host unless the
/// team says no (`SPEC-0360` behaviour 3).
fn caller_origin(store: &Store) -> tk::team::Origin {
    let program = CALL
        .try_with(|c| c.client.clone())
        .ok()
        .filter(|c| !c.is_empty());
    match store.team() {
        Ok(team) => team.origin_for(&caller(), program),
        Err(_) => tk::team::Origin {
            program,
            ..Default::default()
        }
        .cleaned(),
    }
}

/// The id of the item named by `key` in `loaded`.
fn id_of(loaded: &Loaded, key: &str) -> Result<String, McpError> {
    loaded
        .resolve(key)
        .map(|t| t.item.id.clone())
        .map_err(invalid)
}

fn link_of(loaded: &Loaded, l: &LinkArg) -> Result<Link, McpError> {
    let kind = named("link kind", &l.kind, LinkKind::from_name, LinkKind::names())?;
    let target = if kind == LinkKind::Ticket {
        id_of(loaded, &l.target)?
    } else {
        l.target.clone()
    };
    let link = Link { kind, target };
    tk::check_link(&link).map_err(invalid)?;
    Ok(link)
}

fn ticket_json(t: &Ticket, loaded: &Loaded) -> Value {
    let refer = |id: &String| match loaded.tickets.iter().find(|x| &x.item.id == id) {
        Some(x) => json!({"key": x.key, "id": id, "title": x.item.title, "state": x.item.state}),
        None => json!({"id": id, "missing": true}),
    };
    let mut v = tk::summary(t);
    v["description"] = json!(t.description);
    v["criteria"] = json!(t.item.criteria);
    v["links"] = json!(t.item.links);
    v["parent"] = json!(t.item.parent.as_ref().map(refer));
    v["depends_on"] = json!(t.item.depends_on.iter().map(refer).collect::<Vec<_>>());
    v["children"] = json!(
        loaded
            .tickets
            .iter()
            .filter(|x| x.item.parent.as_ref() == Some(&t.item.id))
            .map(|x| json!({"key": x.key, "title": x.item.title, "state": x.item.state}))
            .collect::<Vec<_>>()
    );
    v["comments"] = json!(
        t.comments
            .iter()
            .map(|c| json!({
                "id": c.id,
                "author": c.author,
                "created": tk::rfc3339(c.created),
                "text": c.text,
            }))
            .collect::<Vec<_>>()
    );
    let skip = t.events.len().saturating_sub(EVENTS_SHOWN);
    v["events"] = json!(
        t.events[skip..]
            .iter()
            .map(|e| {
                let mut x = json!({
                    "time": tk::rfc3339(e.time),
                    "actor": e.actor,
                    "field": e.field,
                    "old": e.old,
                    "new": e.new,
                });
                if let Some(a) = &e.approved_by {
                    x["approved_by"] = json!(a);
                }
                x
            })
            .collect::<Vec<_>>()
    );
    v["events_total"] = json!(t.events.len());
    v
}

fn plan_json(plan: &Plan, loaded: &Loaded) -> Value {
    let key = loaded
        .tickets
        .iter()
        .find(|t| t.item.id == plan.item.id)
        .map(|t| t.key.clone());
    json!({
        "key": key,
        "item": plan.item,
        "description": plan.description,
        "comment": plan.comment,
        "changes": plan.changed(),
        "approval_needed": plan.approval_needed,
    })
}

impl IdeServer {
    /// The grant file's path, beside which the store choice and the private stores live.
    fn ticket_grant_file(&self) -> Result<PathBuf, McpError> {
        self.permissions.file.clone().ok_or_else(|| {
            invalid(
                "no settings folder is known, so there is no ticket store (SPEC-0352 behaviour 15)",
            )
        })
    }

    /// The workspace's store and the problem met reading the choice (behaviour 15).
    fn open_ticket_store(&self) -> Result<(Store, Option<String>), McpError> {
        let grant_file = self.ticket_grant_file()?;
        let (store, problem) = tk::workspace_store(&grant_file, self.workspace.root());
        // References to other projects are resolved for the guard only for an agent that holds
        // the right `portfolio`; otherwise they read `not_read` and block (SPEC-0373 behaviour 15).
        let store = if self.holds(ferris_idea_core::Grant::Portfolio) {
            store.with_across(self.portfolio_snapshot(&grant_file))
        } else {
            store
        };
        Ok((store, problem))
    }

    /// Whether the agent holds `grant` without asking anybody: granted, or allowed "always" in
    /// this session.
    fn holds(&self, grant: ferris_idea_core::Grant) -> bool {
        self.permissions.allows(grant)
            || self
                .session
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .allowed
                .contains(grant.name())
    }

    /// A snapshot of the person's portfolio for this workspace, taken now (`SPEC-0373`).
    fn portfolio_snapshot(
        &self,
        grant_file: &std::path::Path,
    ) -> std::sync::Arc<tk::across::Across> {
        std::sync::Arc::new(tk::across::Across::read(
            grant_file,
            self.workspace.root(),
            crate::unix_time(),
        ))
    }

    /// The store's description in answers (behaviours 16, 26).
    fn ticket_store_json(&self, store: &Store) -> Value {
        let repository = tk::repository_store_dir(self.workspace.root());
        json!({
            "kind": store.kind().name(),
            "folder": store.root(),
            "repository_store_present": repository.join("items").is_dir(),
        })
    }

    /// The test history folder in the settings folder of the grant file (`SPEC-0088` behaviour 9).
    fn test_history_dir(&self) -> Option<PathBuf> {
        self.permissions
            .file
            .as_deref()
            .and_then(std::path::Path::parent)
            .map(ferris_idea_core::history_dir)
    }

    /// A link of the arguments; a `<configuration>@last` test run is written as the newest run
    /// of that configuration (`SPEC-0352` v8 behaviour 123).
    fn link_arg(&self, loaded: &Loaded, l: &LinkArg) -> Result<Link, McpError> {
        let mut link = link_of(loaded, l)?;
        if link.kind == LinkKind::TestRun
            && costs::split_run(&link.target).is_some_and(|(_, t)| t == costs::LAST)
        {
            let dir = self.test_history_dir().ok_or_else(|| {
                invalid("no settings folder is known, so there is no test history")
            })?;
            link.target =
                costs::resolve_last(&link.target, &dir, self.workspace.root()).map_err(invalid)?;
        }
        Ok(link)
    }

    /// The `agent-session` link to this MCP session for `link_session` (v8 behaviour 122).
    fn session_link(&self, wanted: Option<bool>) -> Result<Option<Link>, McpError> {
        if wanted != Some(true) {
            return Ok(None);
        }
        if !self.record_sessions {
            return Err(invalid(
                "`link_session`: this server does not record sessions (SPEC-0344), so there is no session to link; nothing was written",
            ));
        }
        let id = self.current_session_id().ok_or_else(|| {
            invalid("`link_session`: this session has recorded nothing yet (its record starts after its first tool call); call again; nothing was written")
        })?;
        Ok(Some(Link {
            kind: LinkKind::AgentSession,
            target: id,
        }))
    }

    /// The costs and test runs of `t` (v8 behaviours 121–124).
    fn ticket_costs_json(&self, t: &Ticket) -> Value {
        let sessions = self
            .permissions
            .file
            .as_deref()
            .map(ferris_idea_core::session_history::history_dir);
        let runs = self.test_history_dir();
        let c = costs::item_costs(
            &t.item,
            sessions.as_deref(),
            runs.as_deref(),
            self.workspace.root(),
        );
        let links = |v: Vec<(String, Value)>| -> Vec<Value> {
            v.into_iter()
                .map(|(target, r)| json!({"target": target, "result": r}))
                .collect()
        };
        json!({
            "cost": c.cost,
            "unpriced": c.unpriced,
            "sessions": c.sessions,
            "session_links": links(c.session_links.iter().map(|(t, r)| (t.clone(), json!(r))).collect()),
            "test_runs": links(c.run_links.iter().map(|(t, r)| (t.clone(), json!(r))).collect()),
        })
    }

    /// A person's confirmation in the window for this one call (behaviour 19): Deny, no window
    /// or no answer refuse.
    async fn confirm_in_window(&self, right: &str, what: &str) -> Result<(), McpError> {
        let n = CONFIRMATIONS.fetch_add(1, Ordering::Relaxed);
        let key = format!("confirm:{n}");
        match self
            .ask_user(&key, right, what, window::Scope::ThisCall)
            .await
        {
            Asked::Once | Asked::Always => Ok(()),
            Asked::Denied => Err(invalid(format!(
                "denied: the user denied this in the Ferris IDEA window ({what}); nothing was written"
            ))),
            Asked::Unanswered(why) => Err(invalid(format!(
                "needs a person's confirmation in the Ferris IDEA window ({what}), but {}; nothing was written. Ask the user to make this change, or call again while the Ferris IDEA window is open",
                if why.is_empty() {
                    "no Ferris IDEA window could ask (this server has none)"
                } else {
                    why
                }
            ))),
        }
    }

    /// Writes `plan` unless `dry_run` (default true): needs `ticket-write`, refuses secrets
    /// (behaviour 17) and asks a person when the plan needs it (behaviour 19).
    async fn write_ticket_plan(
        &self,
        store: &Store,
        loaded: &Loaded,
        plan: Plan,
        dry_run: Option<bool>,
    ) -> Result<CallToolResult, McpError> {
        self.write_ticket_plan_with(store, loaded, plan, dry_run, Value::Null)
            .await
    }

    /// [`IdeServer::write_ticket_plan`] with the fields of `extra` added to the answer; every line
    /// written carries the caller's origin (`SPEC-0360` behaviour 19).
    async fn write_ticket_plan_with(
        &self,
        store: &Store,
        loaded: &Loaded,
        plan: Plan,
        dry_run: Option<bool>,
        extra: Value,
    ) -> Result<CallToolResult, McpError> {
        self.write_ticket_plans(store, loaded, plan, Vec::new(), dry_run, extra)
            .await
    }

    /// [`IdeServer::write_ticket_plan_with`] that also writes the rank changes `also` of other
    /// items under the same confirmation (`SPEC-0352` v7 behaviours 96, 97).
    async fn write_ticket_plans(
        &self,
        store: &Store,
        loaded: &Loaded,
        mut plan: Plan,
        mut also: Vec<Plan>,
        dry_run: Option<bool>,
        extra: Value,
    ) -> Result<CallToolResult, McpError> {
        let secrets: Vec<String> = tk::new_texts(&plan)
            .into_iter()
            .filter(|(_, text)| ferris_idea_ai::context::mask_secrets(text).1 > 0)
            .map(|(field, _)| field)
            .collect();
        if !secrets.is_empty() {
            return Err(invalid(format!(
                "`{}` looks like it holds a secret (a password, token or key); tickets never hold secrets, in any store. Nothing was written; keep the secret in the keychain and refer to it by name",
                secrets.join("`, `")
            )));
        }
        let dry_run = dry_run.unwrap_or(true);
        let origin = caller_origin(store);
        plan.stamp(&origin);
        also.iter_mut().for_each(|p| p.stamp(&origin));
        let mut answer = plan_json(&plan, loaded);
        if !also.is_empty() {
            answer["also_ranks"] = also
                .iter()
                .map(|p| {
                    let key = loaded.resolve(&p.item.id).ok().map(|t| t.key.clone());
                    json!({"key": key, "rank": p.item.planning.rank})
                })
                .collect();
        }
        if let Value::Object(extra) = extra {
            for (k, v) in extra {
                answer[k] = v;
            }
        }
        answer["origin"] = json!(origin);
        answer["dry_run"] = json!(dry_run);
        answer["store"] = self.ticket_store_json(store);
        answer["untrusted_data"] = json!(UNTRUSTED);
        if dry_run {
            return json_result(answer);
        }
        self.require(Grant::TicketWrite).await?;
        let approved = !plan.approval_needed.is_empty();
        if approved {
            let title: String = plan.item.title.chars().take(80).collect();
            let key = answer["key"].as_str().unwrap_or("a new item").to_owned();
            let what = format!("{} on {key} \"{title}\"", plan.approval_needed.join("; "));
            self.confirm_in_window(Grant::TicketWrite.name(), &what)
                .await?;
            answer["approved_by"] = json!(tk::APPROVER);
        }
        for p in also.iter().chain(std::iter::once(&plan)) {
            store
                .apply(p, approved)
                .map_err(|e| McpError::internal_error(e, None))?;
        }
        let after = store.load();
        if let Some(t) = after.tickets.iter().find(|t| t.item.id == plan.item.id) {
            answer["key"] = json!(t.key);
        }
        json_result(answer)
    }

    fn listing(
        &self,
        filter: &Filter,
        query: Option<&str>,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<CallToolResult, McpError> {
        let (store, problem) = self.open_ticket_store()?;
        let loaded = store.load();
        let (limit, offset) = page(limit, offset);
        let (total, items): (usize, Vec<Value>) = match query {
            Some(q) => {
                let hits = tk::search(&loaded.tickets, q, filter);
                (
                    hits.len(),
                    hits.iter()
                        .skip(offset)
                        .take(limit)
                        .map(|h| {
                            let mut v = tk::summary(h.ticket);
                            v["score"] = json!(h.score);
                            v["snippet"] = json!(h.snippet);
                            v
                        })
                        .collect(),
                )
            }
            None => {
                let kept: Vec<&Ticket> = loaded
                    .tickets
                    .iter()
                    .filter(|t| filter.matches(t))
                    .collect();
                (
                    kept.len(),
                    kept.iter()
                        .skip(offset)
                        .take(limit)
                        .map(|t| tk::summary(t))
                        .collect(),
                )
            }
        };
        let mut problems = loaded.problems.clone();
        problems.extend(problem);
        json_result(json!({
            "items": items,
            "total": total,
            "offset": offset,
            "limit": limit,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        }))
    }
}

#[tool_router(router = tickets_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "List this workspace's tickets (SPEC-0352), newest first: key, id, kind, title, state, state_verified (false after a hand edit), priority, assignee, labels, created, created_by, comment count; `total`, `store` (private beside the user's settings by default, or the project's .ferris-idea/work), `problems`. Filters: `kind`, `state` (lists), `open`, `assignee` (person:<name>, agent:<name>), `label`, `priority`; `limit` (50, at most 200), `offset`. Needs no right."
    )]
    async fn ticket_list(
        &self,
        Parameters(args): Parameters<TicketListArgs>,
    ) -> Result<CallToolResult, McpError> {
        let filter = filter_of(
            &args.kind,
            &args.state,
            args.open,
            &args.assignee,
            &args.label,
            &args.priority,
        )?;
        self.listing(&filter, None, args.limit, args.offset)
    }

    #[tool(
        description = "Full-text search over the tickets of this workspace's store: every word of `query` must occur, ignoring case, in the key, kind, title, description, labels or comments; hits ranked by occurrences (title three times), then newest, each with `score` and a `snippet`. Same filters and paging as ticket_list. Needs no right."
    )]
    async fn ticket_search(
        &self,
        Parameters(args): Parameters<TicketSearchArgs>,
    ) -> Result<CallToolResult, McpError> {
        let filter = filter_of(
            &args.kind,
            &args.state,
            args.open,
            &args.assignee,
            &args.label,
            &args.priority,
        )?;
        self.listing(&filter, Some(&args.query), args.limit, args.offset)
    }

    #[tool(
        description = "One ticket by `key` (any case, a unique start) or id: fields, description, criteria, links (attachment links are references, never fetched), attachment files (name, bytes, sha256, text; never their content), parent, dependencies and children with key, title, state, comments, the last 100 history events (approved_by when a person confirmed), state_verified. Needs no right."
    )]
    async fn ticket_show(
        &self,
        Parameters(args): Parameters<TicketShowArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let t = loaded.resolve(&args.key).map_err(invalid)?;
        let mut v = ticket_json(t, &loaded);
        let (attached, problems) = store.attachments(t);
        v["attachments"] = json!(attached);
        v["attachments_folder"] = json!(store.attachments_dir(t));
        v["problems"] = json!(problems);
        v["costs"] = self.ticket_costs_json(t);
        v["store"] = self.ticket_store_json(&store);
        v["untrusted_data"] = json!(UNTRUSTED);
        json_result(v)
    }

    #[tool(
        description = "Create a ticket in this workspace's store; it starts as `proposed`. Dry run unless `dry_run` false: returns the item and `approval_needed`. A real call needs the `ticket-write` right, and kinds other than task/bug/finding/question, a non-normal priority, or another assignee need a person's confirmation in the Ferris IDEA window. Secret-looking text is refused. At most 50 items per agent and hour. Logged."
    )]
    async fn ticket_create(
        &self,
        Parameters(args): Parameters<TicketCreateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let mut new = NewItem::new(kind_named(&args.kind)?, args.title.clone());
        new.description = args.description.clone().unwrap_or_default();
        if let Some(p) = &args.priority {
            new.priority = priority_named(p)?;
        }
        new.labels = args.labels.iter().cloned().collect();
        new.assignee = args.assignee.as_deref().map(actor_named).transpose()?;
        new.parent = args
            .parent
            .as_deref()
            .map(|p| id_of(&loaded, p))
            .transpose()?;
        new.depends_on = args
            .depends_on
            .iter()
            .map(|d| id_of(&loaded, d))
            .collect::<Result<BTreeSet<_>, _>>()?;
        new.links = args
            .links
            .iter()
            .map(|l| self.link_arg(&loaded, l))
            .collect::<Result<BTreeSet<_>, _>>()?;
        new.links.extend(self.session_link(args.link_session)?);
        new.criteria = args
            .criteria
            .iter()
            .map(|t| Criterion {
                text: t.clone(),
                met: false,
            })
            .collect();
        let plan = store
            .plan_create(&loaded, new, &caller(), unix_time())
            .map_err(invalid)?;
        self.write_ticket_plan(&store, &loaded, plan, args.dry_run)
            .await
    }

    #[tool(
        description = "Comment on a ticket of this workspace's store: `key` (or id) and `text` (Markdown, up to 64 KiB); `link_session: true` also links this session; each comment is a file of its own. dry_run defaults to true; dry_run=false needs the user-granted `ticket-write` right. Text that looks like a secret is refused. Logged in `.ferris-idea/agent-log.jsonl`."
    )]
    async fn ticket_comment(
        &self,
        Parameters(args): Parameters<TicketCommentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let now = unix_time();
        let mut plan = store
            .plan_comment(&loaded, &args.key, &args.text, &caller(), now)
            .map_err(invalid)?;
        // `link_session` (v8 behaviour 122): the comment and a link not yet on the item are one
        // write, under the same right; the link counts toward the item's 100 links.
        if let Some(link) = self
            .session_link(args.link_session)?
            .filter(|l| !plan.item.links.contains(l))
        {
            let change = ItemChange {
                add_links: vec![link],
                ..ItemChange::default()
            };
            let linked = store
                .plan_update(&loaded, &args.key, change, &caller(), now)
                .map_err(invalid)?;
            plan.item = linked.item;
            plan.events.extend(linked.events);
            plan.approval_needed.extend(linked.approval_needed);
        }
        self.write_ticket_plan(&store, &loaded, plan, args.dry_run)
            .await
    }

    #[tool(
        description = "Change a ticket in this workspace's store by `key` (or id); empty `assignee` or `parent` clears it. Planning fields (SPEC-0352 v4): `estimate`, `iteration`, `start`, `due` (YYYY-MM-DD), `duration` (days), `urgent`, `rank_before`/`rank_after` (a key); \"\" or 0 clears; an agent's planning change needs a person's confirmation. States: proposed → ready → assigned → in_progress → in_review → done, plus blocked, failed, cancelled; `assigned` needs an assignee, `done` every criterion met. Dry run by default: returns the changes and `approval_needed`; dry_run=false needs the `ticket-write` right, plus a person's confirmation in the window to finish or cancel, change priority, assign someone else, or edit another's title or description, or change the kind to one other than task, bug, finding or question. Each change is logged in the item's history."
    )]
    async fn ticket_update(
        &self,
        Parameters(args): Parameters<TicketUpdateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (store, _) = self.open_ticket_store()?;
        let loaded = store.load();
        let blank = |s: &Option<String>| s.as_deref().map(str::trim).map(str::is_empty);
        let change = ItemChange {
            kind: args.kind.as_deref().map(kind_named).transpose()?,
            title: args.title.clone(),
            description: args.description.clone(),
            state: args.state.as_deref().map(state_named).transpose()?,
            priority: args.priority.as_deref().map(priority_named).transpose()?,
            assignee: match blank(&args.assignee) {
                None => None,
                Some(true) => Some(None),
                Some(false) => Some(Some(actor_named(args.assignee.as_deref().unwrap_or(""))?)),
            },
            parent: match blank(&args.parent) {
                None => None,
                Some(true) => Some(None),
                Some(false) => Some(Some(id_of(&loaded, args.parent.as_deref().unwrap_or(""))?)),
            },
            add_labels: args.add_labels.clone(),
            remove_labels: args.remove_labels.clone(),
            add_depends_on: args
                .add_depends_on
                .iter()
                .map(|d| id_of(&loaded, d))
                .collect::<Result<_, _>>()?,
            remove_depends_on: args
                .remove_depends_on
                .iter()
                .map(|d| id_of(&loaded, d))
                .collect::<Result<_, _>>()?,
            add_links: args
                .add_links
                .iter()
                .map(|l| self.link_arg(&loaded, l))
                .chain(
                    self.session_link(args.link_session)?
                        .filter(|l| {
                            !loaded
                                .resolve(&args.key)
                                .is_ok_and(|t| t.item.links.contains(l))
                        })
                        .map(Ok),
                )
                .collect::<Result<_, _>>()?,
            remove_links: args
                .remove_links
                .iter()
                .map(|l| link_of(&loaded, l))
                .collect::<Result<_, _>>()?,
            criteria: args.criteria.as_ref().map(|c| {
                c.iter()
                    .map(|c| Criterion {
                        text: c.text.clone(),
                        met: c.met,
                    })
                    .collect()
            }),
            planning: plan::planning_change(&args)?,
        };
        let (rank, also) = plan::rank_plans(&store, &loaded, &args, unix_time())?;
        let mut change = change;
        if rank.is_some() {
            change.planning.rank = rank;
        }
        let mut plan = store
            .plan_update(&loaded, &args.key, change, &caller(), unix_time())
            .map_err(invalid)?;
        if plan.events.is_empty() {
            return Err(invalid("nothing would change"));
        }
        if also.iter().any(|p| !p.approval_needed.is_empty()) {
            let keys: Vec<String> = also
                .iter()
                .filter_map(|p| loaded.resolve(&p.item.id).ok().map(|t| t.key.clone()))
                .collect();
            plan.approval_needed
                .push(format!("ranking {} above it", keys.join(", ")));
        }
        self.write_ticket_plans(&store, &loaded, plan, also, args.dry_run, Value::Null)
            .await
    }

    #[tool(
        description = "Kanban board of this workspace's tickets (SPEC-0352 v3): a column per state in table order with `total` (whatever the filter hides), `wip_limit`, `over_limit`, `hidden` (closed cards without show_closed) and cards (key, id, kind, title, priority, assignee, state_verified, lane), at most `limit` each; `lanes` by the user's swimlanes. Filters as ticket_list plus `query` and `show_closed`. Move a card with ticket_update `state`. A stage (v7) is one column over several states; a card dropped there takes the first state the table allows. `set_wip`, `set_stages`, `set_swimlanes`, `set_view` (list, board, scrum, gantt, eisenhower, flow, todo, scrumban, lean, roadmap), `set_estimate_unit`, `set_urgent_days`, `set_ready_trigger`, `set_lean_days`, `set_roadmap_scale` change the user's board settings: dry run unless dry_run=false (needs `settings`). Scrumban (v7): with view scrumban the columns hold the `iteration`'s items, plus `backlog`, `planning_due`, `days_left`. Reading needs no right."
    )]
    async fn ticket_board(
        &self,
        Parameters(args): Parameters<TicketBoardArgs>,
    ) -> Result<CallToolResult, McpError> {
        let grant_file = self.ticket_grant_file()?;
        let root = self.workspace.root();
        let file = board::boards_file(&grant_file);
        let (mut settings, settings_problem) = board::load_board_settings(&file, root);
        let mut changed = false;
        if let Some(wip) = &args.set_wip {
            for (state, &limit) in wip {
                settings
                    .set_wip(state_named(state)?, limit)
                    .map_err(invalid)?;
            }
            changed = true;
        }
        if let Some(v) = &args.set_view {
            settings.view = board::View::from_name(v).ok_or_else(|| {
                invalid(format!(
                    "`{v}` is no board; list, board, scrum, gantt, eisenhower, flow, todo, scrumban, lean or roadmap"
                ))
            })?;
            changed = true;
        }
        if let Some(u) = &args.set_estimate_unit {
            settings.estimate_unit = board::EstimateUnit::from_name(u)
                .ok_or_else(|| invalid(format!("`{u}` is no unit; points or hours")))?;
            changed = true;
        }
        if let Some(d) = args.set_urgent_days {
            settings.set_urgent_days(d).map_err(invalid)?;
            changed = true;
        }
        if let Some(stages) = &args.set_stages {
            let stages = stages
                .iter()
                .map(|a| {
                    Ok(tk::stages::Stage {
                        name: a.name.trim().to_owned(),
                        states: a
                            .states
                            .iter()
                            .map(|s| state_named(s))
                            .collect::<Result<_, McpError>>()?,
                        wip: a.wip,
                    })
                })
                .collect::<Result<Vec<_>, McpError>>()?;
            settings.set_stages(stages).map_err(invalid)?;
            changed = true;
        }
        if let Some(s) = &args.set_roadmap_scale {
            settings.roadmap_scale = board::RoadmapScale::from_name(s)
                .ok_or_else(|| invalid(format!("`{s}` is no scale; months or quarters")))?;
            changed = true;
        }
        if let Some(d) = args.set_lean_days {
            settings.set_lean_days(d).map_err(invalid)?;
            changed = true;
        }
        if let Some(n) = args.set_ready_trigger {
            settings.set_ready_trigger(n).map_err(invalid)?;
            changed = true;
        }
        if let Some(l) = &args.set_swimlanes {
            settings.lanes = board::Lanes::from_name(l).ok_or_else(|| {
                invalid(format!(
                    "`{l}` is no swimlane choice; none, assignee or kind"
                ))
            })?;
            changed = true;
        }
        let dry_run = args.dry_run.unwrap_or(true);
        if changed && !dry_run {
            self.require(Grant::Settings).await?;
            board::save_board_settings(&file, root, &settings)
                .map_err(|e| McpError::internal_error(e, None))?;
        }
        let (store, problem) = self.open_ticket_store()?;
        let loaded = store.load();
        let show_closed = args.show_closed.unwrap_or(false);
        let mut filter = filter_of(
            &args.kind,
            &[],
            None,
            &args.assignee,
            &args.label,
            &args.priority,
        )?;
        if !show_closed {
            filter.open = Some(true);
        }
        let shown: Vec<&Ticket> = match args.query.as_deref().filter(|q| !q.trim().is_empty()) {
            Some(q) => tk::search(&loaded.tickets, q, &filter)
                .into_iter()
                .map(|h| h.ticket)
                .collect(),
            None => loaded
                .tickets
                .iter()
                .filter(|t| filter.matches(t))
                .collect(),
        };
        let (limit, _) = page(args.limit, None);
        let card = |t: &Ticket| {
            json!({
                "key": t.key,
                "id": t.item.id,
                "kind": t.item.kind,
                "title": t.item.title,
                "priority": t.item.priority,
                "assignee": t.item.assignee.as_ref().map(ToString::to_string),
                "state_verified": t.state_verified,
                "lane": settings.lanes.lane_of(t),
            })
        };
        let mut scrumban_json = None;
        let b = if settings.view == board::View::Scrumban {
            let today = match args.today.as_deref() {
                Some(d) => tk::planning::Day::parse(d)
                    .ok_or_else(|| invalid(format!("`{d}` is no day; YYYY-MM-DD")))?,
                None => tk::planning::Day::today(),
            };
            let s = tk::scrumban::scrumban(
                &loaded,
                &shown,
                args.iteration.as_deref(),
                false,
                show_closed,
                &settings,
                today,
            )
            .map_err(invalid)?;
            scrumban_json = Some(json!({
                "iteration": s.iteration.map(|i| &i.name),
                "backlog": s.backlog.iter().take(limit).map(|t| card(t)).collect::<Vec<_>>(),
                "backlog_total": s.backlog.len(),
                "planning_due": s.planning_due.map(|p| json!({
                    "ready": p.ready,
                    "trigger": p.trigger,
                })),
                "days_left": s.days_left,
            }));
            s.board
        } else {
            board::board(&loaded.tickets, &shown, show_closed, &settings)
        };
        let columns: Vec<Value> = b
            .columns
            .iter()
            .map(|c| {
                json!({
                    "state": c.state,
                    "stage": c.stage,
                    "states": c.states,
                    "total": c.total,
                    "shown": c.cards.len(),
                    "wip_limit": c.wip,
                    "over_limit": c.over_limit(),
                    "hidden": c.hidden,
                    "cards": c.cards.iter().take(limit).map(|t| card(t)).collect::<Vec<_>>(),
                })
            })
            .collect();
        let mut problems = loaded.problems.clone();
        problems.extend(problem);
        problems.extend(settings_problem);
        let mut answer = json!({
            "columns": columns,
            "swimlanes": b.grouping.name(),
            "view": settings.view.name(),
            "estimate_unit": settings.estimate_unit.name(),
            "urgent_days": settings.urgent_days,
            "stages": settings.stages,
            "ready_trigger": settings.ready_trigger,
            "lean_days": settings.lean_days,
            "roadmap_scale": settings.roadmap_scale.name(),
            "lanes": b.lanes,
            "settings_file": file,
            "store": self.ticket_store_json(&store),
            "problems": problems,
            "untrusted_data": UNTRUSTED,
        });
        if let (Some(Value::Object(extra)), Some(a)) = (scrumban_json, answer.as_object_mut()) {
            a.extend(extra);
        }
        if changed {
            answer["dry_run"] = json!(dry_run);
        }
        json_result(answer)
    }

    #[tool(
        description = "Where this workspace's tickets live: `store` in use (private by default, beside the user's settings; repository: `.ferris-idea/work/`, readable by everyone with the repository), both folders, `repository_store_present`, the choice file (never in the project). `store` changes the choice; no item moves. dry_run defaults to true; dry_run=false needs the `settings` right, and `repository` also a person's confirmation in the window (refused without one)."
    )]
    async fn ticket_store(
        &self,
        Parameters(args): Parameters<TicketStoreArgs>,
    ) -> Result<CallToolResult, McpError> {
        let grant_file = self.ticket_grant_file()?;
        let root = self.workspace.root();
        let (store, problem) = self.open_ticket_store()?;
        let choice = tk::choice_file(&grant_file);
        let mut answer = json!({
            "store": self.ticket_store_json(&store),
            "private_folder": tk::private_store_dir(&grant_file, root),
            "repository_folder": tk::repository_store_dir(root),
            "choice_file": choice,
            "problems": problem.into_iter().collect::<Vec<_>>(),
        });
        let Some(wanted) = &args.store else {
            return json_result(answer);
        };
        let kind = match wanted.as_str() {
            "private" => StoreKind::Private,
            "repository" => StoreKind::Repository,
            other => {
                return Err(invalid(format!(
                    "`{other}` is no store; private or repository"
                )));
            }
        };
        let dry_run = args.dry_run.unwrap_or(true);
        answer["dry_run"] = json!(dry_run);
        answer["chosen"] = json!(kind.name());
        answer["changed"] = json!(kind != store.kind());
        let warning = "every ticket will be readable by everyone who can read this repository, and stays in its history even when deleted later";
        if kind == StoreKind::Repository {
            answer["warning"] = json!(warning);
        }
        if dry_run || kind == store.kind() {
            return json_result(answer);
        }
        self.require(Grant::Settings).await?;
        if kind == StoreKind::Repository {
            let n = CONFIRMATIONS.fetch_add(1, Ordering::Relaxed);
            let what = format!(
                "keep this workspace's tickets in the repository (.ferris-idea/work): {warning}"
            );
            match self
                .ask_user(
                    &format!("confirm:{n}"),
                    Grant::Settings.name(),
                    &what,
                    window::Scope::ThisCall,
                )
                .await
            {
                Asked::Once | Asked::Always => {}
                Asked::Denied => {
                    return Err(invalid(
                        "denied: the user kept the private store in the Ferris IDEA window; nothing was changed",
                    ));
                }
                Asked::Unanswered(why) => {
                    return Err(invalid(format!(
                        "choosing the repository store needs a person's confirmation in the Ferris IDEA window, but {}; nothing was changed",
                        if why.is_empty() {
                            "no Ferris IDEA window could ask (this server has none)"
                        } else {
                            why
                        }
                    )));
                }
            }
        }
        tk::save_store_choice(&choice, root, kind)
            .map_err(|e| McpError::internal_error(e, None))?;
        let (now, _) = self.open_ticket_store()?;
        answer["store"] = self.ticket_store_json(&now);
        json_result(answer)
    }
}

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("ticket_board", crate::groups::Group::Ide),
    ("ticket_comment", crate::groups::Group::Ide),
    ("ticket_create", crate::groups::Group::Ide),
    ("ticket_list", crate::groups::Group::Ide),
    ("ticket_search", crate::groups::Group::Ide),
    ("ticket_show", crate::groups::Group::Ide),
    ("ticket_store", crate::groups::Group::Ide),
    ("ticket_update", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("ticket_board", &[crate::untrusted::Source::Records]),
    ("ticket_comment", &[crate::untrusted::Source::Records]),
    ("ticket_create", &[crate::untrusted::Source::Records]),
    ("ticket_list", &[crate::untrusted::Source::Records]),
    ("ticket_search", &[crate::untrusted::Source::Records]),
    ("ticket_show", &[crate::untrusted::Source::Records]),
    ("ticket_store", &[]),
    ("ticket_update", &[crate::untrusted::Source::Records]),
];

pub(crate) mod attach;
pub(crate) mod baseline;
pub(crate) mod boards;
pub(crate) mod export;
pub(crate) mod finding;
pub(crate) mod graph;
pub(crate) mod lean;
pub(crate) mod messages;
pub(crate) mod plan;
pub(crate) mod roadmap;
pub(crate) mod runs;
pub(crate) mod team;
pub(crate) mod trackers;
