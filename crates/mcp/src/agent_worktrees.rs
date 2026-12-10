//! The agent-worktree tools `agent_worktrees`, `agent_worktree_create` and
//! `agent_worktree_remove` (`SPEC-0340` v2 behaviours 27–34, ADR-0014 rule 3, ADR-0023 rule 6):
//! the worktrees of `ferris_idea_core::agent_worktree` over MCP, dry runs by default, the real
//! calls with the `vcs-write` right and a line in the agent log. Their own tool router and rows of
//! the effects table ([`TOOL_EFFECTS`]): `build.rs` finds both (ADR-0035).

use std::path::PathBuf;

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::agent_worktree;

use crate::effects::{Change, Dry, Reach, ToolEffect, VCS_WRITE, tool};
use crate::{IdeServer, json_result, unix_time};

/// The rows of the agent-worktree tools in the effects table (`SPEC-0053` v8 behaviour 13):
/// listing reads through Git; making and removing change the repository and its files with
/// `vcs-write`, dry runs by default.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_worktree_create", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE]),
    tool("agent_worktree_remove", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE]),
    tool("agent_worktrees", &[], Dry::None, &[Reach::Process], &[]),
];

/// The files these tools change are their own (`SPEC-0220`): a new worktree folder in
/// `.ferris-idea/worktrees/`, which no editor can have open yet, and an agent worktree removed only
/// while Git reports no changed file in it.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    (
        "agent_worktree_create",
        "a new folder .ferris-idea/worktrees/<name> checked out by Git; a folder that exists is refused",
    ),
    (
        "agent_worktree_remove",
        "an agent worktree in .ferris-idea/worktrees/ with no changed files; any other worktree is refused",
    ),
];

/// Arguments of `agent_worktrees`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AgentWorktreesArgs {}

/// Arguments of `agent_worktree_create`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AgentWorktreeCreateArgs {
    /// The worktree's name: lowercase letters, digits and `-`, at most 40 characters; the branch
    /// is `agent/<name>`.
    pub name: String,
    /// The commit to start from (default `HEAD`).
    pub base: Option<String>,
    /// Only check and show what would be made (default true); false makes it, which needs the
    /// `vcs-write` right.
    pub dry_run: Option<bool>,
}

/// Arguments of `agent_worktree_remove`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AgentWorktreeRemoveArgs {
    /// The agent worktree's name.
    pub name: String,
    /// Only check and show what would be removed (default true); false removes it, which needs
    /// the `vcs-write` right.
    pub dry_run: Option<bool>,
}

/// Runs a blocking Git step off the async runtime; its refusal as invalid parameters.
async fn blocking<T: Send + 'static>(
    step: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, McpError> {
    tokio::task::spawn_blocking(step)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|why| McpError::invalid_params(why, None))
}

impl IdeServer {
    /// The workspace folder the tools work in.
    fn worktree_workspace(&self) -> PathBuf {
        self.workspace.root().to_path_buf()
    }
}

#[tool_router(router = agent_worktrees_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The Git worktrees of the workspace's repository, read only: per worktree `path`, `branch`, `head`, `main`, `locked`, `prunable` and `ours` (an agent worktree made by agent_worktree_create in .ferris-idea/worktrees/); an agent worktree also has `name`, the agent's `workspace` folder in it, `changed` files and commits `ahead` of the workspace's HEAD. Git runs without hooks. Needs no right."
    )]
    async fn agent_worktrees(
        &self,
        Parameters(_args): Parameters<AgentWorktreesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.worktree_workspace();
        let list = blocking(move || agent_worktree::list(&root)).await?;
        json_result(json!({ "worktrees": list }))
    }

    #[tool(
        description = "Make an agent its own linked Git worktree: .ferris-idea/worktrees/<name> on a new branch agent/<name> from `base` (default HEAD), so an agent with the right to write works apart from the main working tree. Git runs without hooks, no project code runs. Dry run (checks and shows `path`, `branch`, `base` commit and the agent's `workspace` folder) unless `dry_run` false, which needs the `vcs-write` right and is logged in .ferris-idea/agent-log.jsonl."
    )]
    async fn agent_worktree_create(
        &self,
        Parameters(args): Parameters<AgentWorktreeCreateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.worktree_workspace();
        let dry_run = args.dry_run.unwrap_or(true);
        let (name, base) = (args.name, args.base);
        if dry_run {
            let plan = blocking(move || agent_worktree::plan_create(&root, &name, base.as_deref()))
                .await?;
            return json_result(answer(&plan, true));
        }
        self.require(ferris_idea_core::Grant::VcsWrite).await?;
        let at = root.clone();
        let plan = blocking(move || agent_worktree::create(&at, &name, base.as_deref())).await?;
        self.log(
            &root,
            json!({
                "time": unix_time(),
                "tool": "agent_worktree_create",
                "name": plan.name,
                "branch": plan.branch,
                "base": plan.base,
            }),
        )?;
        json_result(answer(&plan, false))
    }

    #[tool(
        description = "Remove an agent worktree made by agent_worktree_create. Only one in .ferris-idea/worktrees/ that is not locked and has no changed (modified, staged or untracked) files; never the main working tree. The branch agent/<name> and its commits stay; the answer says how many commits it is `ahead`. Dry run unless `dry_run` false, which needs the `vcs-write` right and is logged in .ferris-idea/agent-log.jsonl."
    )]
    async fn agent_worktree_remove(
        &self,
        Parameters(args): Parameters<AgentWorktreeRemoveArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.worktree_workspace();
        let name = args.name;
        if args.dry_run.unwrap_or(true) {
            let w = blocking(move || agent_worktree::plan_remove(&root, &name)).await?;
            return json_result(json!({ "dry_run": true, "would_remove": w }));
        }
        self.require(ferris_idea_core::Grant::VcsWrite).await?;
        let at = root.clone();
        let w = blocking(move || agent_worktree::remove(&at, &name)).await?;
        self.log(
            &root,
            json!({
                "time": unix_time(),
                "tool": "agent_worktree_remove",
                "name": w.name,
                "branch": w.branch,
            }),
        )?;
        json_result(json!({ "dry_run": false, "removed": w, "branch_kept": w.branch }))
    }
}

/// The answer of `agent_worktree_create`.
fn answer(plan: &agent_worktree::Plan, dry_run: bool) -> Value {
    let mut v = serde_json::to_value(plan).unwrap_or_default();
    v["dry_run"] = dry_run.into();
    v
}

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("agent_worktree_create", crate::groups::Group::Vcs),
    ("agent_worktree_remove", crate::groups::Group::Vcs),
    ("agent_worktrees", crate::groups::Group::Vcs),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// branch names, paths and Git's own messages.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("agent_worktree_create", &[crate::untrusted::Source::Git]),
    ("agent_worktree_remove", &[crate::untrusted::Source::Git]),
    ("agent_worktrees", &[crate::untrusted::Source::Git]),
];
