//! Comparison runs (`SPEC-0375` v2, ROADMAP M15.2): one prompt to several configured agents, one
//! after the other, each in an agent worktree of its own from the same commit, within a budget;
//! the answer sets their outcomes, times, costs and changes side by side. Every start, prompt and
//! stop goes through the agent host tools, so their rights, limits, budgets and logs hold. A person
//! reviews the branches; nothing is merged. Its own tool router and rows of the effects table:
//! `build.rs` finds both (ADR-0035).

use std::time::{Duration, Instant};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::agent_worktree;

use super::{
    AgentHostPromptArgs, AgentHostStartArgs, AgentHostStopArgs, AgentState, blocking, invalid,
};
use crate::effects::{AGENTS, Change, Dry, Reach, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The row of `agent_compare` in the effects table: it starts, prompts and stops hosted agents.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_compare", &[Change::Processes], Dry::DryRun(true), &[Reach::Process, Reach::Agents], &[AGENTS]),
];

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("agent_compare", crate::groups::Group::Ide),
];

/// Where the untrusted text of the answer comes from: the agents (stop reasons, file names).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("agent_compare", &[crate::untrusted::Source::Agents])];

/// Agents of one comparison (behaviour 10).
pub const AGENTS_COMPARED: (usize, usize) = (2, 4);
/// Bounds and default of the wait for one run's turn, in seconds (behaviour 12).
pub const RUN_WAIT: (u64, u64, u64) = (1, 600, 120);

/// Arguments of `agent_compare`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentCompareArgs {
    /// Two to four ids of agents in `agent-host.toml`, each once, run in this order.
    pub agents: Vec<String>,
    /// The one prompt every agent gets (1 to 20000 characters).
    pub prompt: String,
    /// The comparison's budget in millionths of a US dollar; at most what the budget across
    /// agents has left.
    pub budget_micros: u64,
    /// Seconds each run's turn may take (default 120, 1 to 600).
    pub wait_seconds: Option<u64>,
    /// Only show the plan (default true); false runs the agents and needs the `agents` right.
    pub dry_run: Option<bool>,
}

/// The JSON a tool answered.
fn answer_of(r: &CallToolResult) -> Value {
    serde_json::to_value(r)
        .ok()
        .and_then(|v| v["content"][0]["text"].as_str().map(str::to_owned))
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// What the budget across agents has left for `caller`, or why a comparison cannot run
/// (behaviour 11).
fn room(view: &Value, caller: &str) -> Result<u64, String> {
    if let Some(p) = view["problem"].as_str() {
        return Err(format!("the budget across agents cannot be read: {p}"));
    }
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let total = view["total_micros"]
        .as_u64()
        .map(|t| t.saturating_sub(n(&view["spent_micros"])));
    let own = view["per_conductor_micros"]
        .as_u64()
        .map(|c| c.saturating_sub(n(&view["conductors"][caller]["spent_micros"])));
    match (total, own) {
        (None, None) => Err(
            "a comparison needs a budget across agents in agent-host.toml ([budget] total_micros or per_conductor_micros): use is counted only with one".into(),
        ),
        (a, b) => Ok(a.unwrap_or(u64::MAX).min(b.unwrap_or(u64::MAX))),
    }
}

#[tool_router(router = agent_compare_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Comparison run (SPEC-0375 v2): `prompt` to each of `agents` (2 to 4 ids of agent-host.toml), one after the other, each in an agent worktree of its own from the workspace's current commit, within `budget_micros` (needs a budget across agents in agent-host.toml; at most what is left). Each run's turn may take `wait_seconds` (default 120); then the agent is stopped and its worktree and branch stay. Answers per run its outcome, turn time, spending, branch and changed files with lines (never contents); agents not started once the budget is spent are listed. Starts go through agent_host_start, so its limits hold. A person reviews; nothing is merged. Dry run by default; `dry_run: false` needs the `agents` right."
    )]
    async fn agent_compare(
        &self,
        Parameters(args): Parameters<AgentCompareArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (lo, hi) = AGENTS_COMPARED;
        if !(lo..=hi).contains(&args.agents.len()) {
            return Err(invalid(format!(
                "a comparison takes {lo} to {hi} agents, not {}",
                args.agents.len()
            )));
        }
        for (i, a) in args.agents.iter().enumerate() {
            if args.agents[..i].contains(a) {
                return Err(invalid(format!("`{a}` is named twice")));
            }
        }
        let chars = args.prompt.chars().count();
        if !(1..=20_000).contains(&chars) {
            return Err(invalid(format!(
                "the prompt must be 1 to 20000 characters, not {chars}"
            )));
        }
        let (wlo, whi, wdefault) = RUN_WAIT;
        let wait = args.wait_seconds.unwrap_or(wdefault);
        if !(wlo..=whi).contains(&wait) {
            return Err(invalid(format!(
                "wait_seconds must be {wlo} to {whi}, not {wait}"
            )));
        }
        if args.budget_micros == 0 {
            return Err(invalid("budget_micros must be at least 1"));
        }
        let loaded = self.agent_host_config()?;
        if let Some(p) = &loaded.problem {
            return Err(invalid(format!("{}: {p}", loaded.file.display())));
        }
        let mut headless = Vec::new();
        for a in &args.agents {
            let def = loaded.config.get(a).ok_or_else(|| {
                invalid(format!("`{a}` is no agent of {}", loaded.file.display()))
            })?;
            if !def.worktree {
                return Err(invalid(format!(
                    "`{a}` works in the workspace (worktree = false); a comparison runs each agent in a worktree of its own"
                )));
            }
            headless.push(def.adapter.headless.is_some());
        }
        let root = self.workspace.root().to_path_buf();
        if !agent_worktree::in_repository(&root) {
            return Err(invalid(
                "the workspace is not in a Git repository, so the agents would share it; a comparison needs a worktree for each",
            ));
        }
        let base = agent_worktree::head(&root).map_err(invalid)?;
        let caller = self.caller();
        let left = room(&self.agent_host.budget_view(), &caller).map_err(invalid)?;
        if args.budget_micros > left {
            return Err(invalid(format!(
                "budget_micros {} is more than the budget across agents has left ({left})",
                args.budget_micros
            )));
        }
        let mut answer = json!({
            "dry_run": args.dry_run.unwrap_or(true),
            "agents": args.agents,
            "base": base,
            "budget_micros": args.budget_micros,
            "left_micros": left,
            "wait_seconds": wait,
            "decides": "a person reviews each agent's branch; nothing was merged or integrated",
        });
        if args.dry_run.unwrap_or(true) {
            return json_result(answer);
        }
        self.require(Grant::Agents).await?;
        let mut runs = Vec::new();
        let mut spent: u64 = 0;
        for (agent, headless) in args.agents.iter().zip(headless) {
            if spent >= args.budget_micros {
                runs.push(json!({"agent": agent, "outcome": "not started: the comparison's budget is spent"}));
                continue;
            }
            runs.push(
                self.compare_run(agent, &args.prompt, headless, wait, &base)
                    .await,
            );
            spent = spent.saturating_add(
                runs.last()
                    .and_then(|r| r["spent_micros"].as_u64())
                    .unwrap_or(0),
            );
        }
        answer["runs"] = json!(runs);
        answer["spent_micros"] = json!(spent);
        answer["over_micros"] = json!(spent.saturating_sub(args.budget_micros));
        json_result(answer)
    }
}

impl IdeServer {
    /// One run of a comparison (behaviours 12 and 13): start, prompt, wait, stop, measure.
    async fn compare_run(
        &self,
        agent: &str,
        prompt: &str,
        headless: bool,
        wait: u64,
        base: &str,
    ) -> Value {
        let begun = Instant::now();
        let started = self
            .agent_host_start(Parameters(AgentHostStartArgs {
                agent: agent.to_owned(),
                dry_run: Some(false),
                wait_seconds: Some(30),
                ticket: None,
                prompt: headless.then(|| prompt.to_owned()),
            }))
            .await;
        let id = match started.map(|r| answer_of(&r)) {
            Ok(a) => match a["hosted"]["id"].as_str() {
                Some(id) => id.to_owned(),
                None => {
                    return json!({"agent": agent, "outcome": "refused: the start answered no hosted agent"});
                }
            },
            Err(e) => return json!({"agent": agent, "outcome": format!("refused: {}", e.message)}),
        };
        let mut turn_from = begun;
        if !headless {
            turn_from = Instant::now();
            let prompted = self
                .agent_host_prompt(Parameters(AgentHostPromptArgs {
                    id: id.clone(),
                    text: prompt.to_owned(),
                    wait_seconds: Some(0),
                }))
                .await;
            if let Err(e) = prompted {
                self.compare_stop(&id).await;
                return json!({"agent": agent, "hosted": id, "outcome": format!("refused: {}", e.message)});
            }
        }
        let until = turn_from + Duration::from_secs(wait);
        let wid = id.clone();
        let ended = blocking(&self.agent_host, move |h| {
            h.wait(&wid, until.saturating_duration_since(Instant::now()), |s| {
                s.exited || (s.turns > 0 && s.state != AgentState::Working)
            })
        })
        .await;
        let turn_ms = turn_from.elapsed().as_millis() as u64;
        let snapshot = match ended {
            Ok(s) => s,
            Err(e) => {
                self.compare_stop(&id).await;
                return json!({"agent": agent, "hosted": id, "outcome": format!("failed: {}", e.message)});
            }
        };
        let finished =
            snapshot.exited || (snapshot.turns > 0 && snapshot.state != AgentState::Working);
        // What its turn reported, read before it is stopped.
        let spent = self.agent_host.counted(&id).unwrap_or(0);
        self.compare_stop(&id).await;
        let mut run = json!({
            "agent": agent,
            "hosted": id,
            "outcome": if finished {
                format!("ended: {}", snapshot.last_stop_reason.as_deref().unwrap_or("no stop reason"))
            } else {
                "stopped: the wait was over".to_owned()
            },
            "turn_ms": finished.then_some(turn_ms),
            "spent_micros": spent,
            "worktree": snapshot.worktree,
            "branch": snapshot.worktree.as_ref().map(|w| format!("{}{w}", agent_worktree::BRANCH_PREFIX)),
        });
        match agent_worktree::changes_since(&snapshot.cwd, base) {
            Ok(c) => run["changes"] = json!(c),
            Err(e) => run["changes"] = json!({"value": null, "reason": e}),
        }
        run
    }

    /// Stops hosted agent `id` through `agent_host_stop`; its worktree stays.
    async fn compare_stop(&self, id: &str) {
        let _ = self
            .agent_host_stop(Parameters(AgentHostStopArgs { id: id.to_owned() }))
            .await;
    }
}
