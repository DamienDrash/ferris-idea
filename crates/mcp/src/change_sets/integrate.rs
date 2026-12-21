//! The tool `agent_worktree_integrate` (`SPEC-0365` v2 behaviours 11–16, ADR-0023 rule 6): an
//! agent's branch `agent/<name>` comes into the workspace as a change set, merged with `HEAD` by
//! Git in memory, reviewed and applied per file or hunk with the change-set tools and the Change
//! Sets window, all or nothing against the text each file has at `HEAD`. Its own tool router and
//! rows of the shared tables: `build.rs` finds them (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::agent_worktree::integrate;
use ferris_idea_vcs::change_set::{ChangeSet, Edit};

use super::{SETS, masked, masked_meta, set_error, worktree_notice};
use crate::effects::{Change, Dry, Reach, ToolEffect, VCS_WRITE, tool};
use crate::{IdeServer, json_result, unix_time};

/// The row of the tool in the effects table (`SPEC-0053` v8 behaviour 13): Git adds the merged
/// trees to the repository's object store, and the real call writes a change set's record, with
/// `vcs-write`.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_worktree_integrate", &[Change::Files, Change::Repository], Dry::DryRun(true), &[Reach::Process], &[VCS_WRITE]),
];

/// The file it changes is its own (`SPEC-0220` v4 behaviour 11).
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[(
    "agent_worktree_integrate",
    "a new change set's record in .ferris-idea/change-sets/; the project's files change only when the set is applied",
)];

/// Its group (`SPEC-0006` v58 behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("agent_worktree_integrate", crate::groups::Group::Vcs)];

/// Its untrusted text (`SPEC-0006` v60 behaviour 25): paths and Git's messages.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("agent_worktree_integrate", &[crate::untrusted::Source::Git])];

/// Arguments of `agent_worktree_integrate`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AgentWorktreeIntegrateArgs {
    /// The agent worktree's name; its branch `agent/<name>` is integrated.
    pub name: String,
    /// The task the change belongs to, kept with the set.
    pub task: Option<String>,
    /// Only check and list the files (default true); false makes the change set.
    pub dry_run: Option<bool>,
}

#[tool_router(router = agent_integrate_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Integrate an agent's branch agent/<name> (from agent_worktree_create or a hosted agent's worktree) into the workspace as a change set: Git merges it with HEAD in memory, no working tree, index or ref changes, no hooks. Refused on a merge conflict (naming the files; the agent merges HEAD first), when a changed file differs from HEAD in the workspace, or for files outside the workspace, binary files or links. Dry run lists `files` unless `dry_run` false, which makes the set (`id`) to review with change_set_diff and take per file or hunk with change_set_apply (needs `write`) or the Change Sets window. Making the set needs `vcs-write`; secret-like files need `secret-read`."
    )]
    async fn agent_worktree_integrate(
        &self,
        Parameters(args): Parameters<AgentWorktreeIntegrateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(ferris_idea_core::Grant::VcsWrite).await?;
        }
        let root = self.workspace.root().to_path_buf();
        let name = args.name.clone();
        let plan = tokio::task::spawn_blocking(move || integrate::plan(&root, &name))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|why| McpError::invalid_params(why, None))?;
        let files = self
            .integration_files(&plan, "agent_worktree_integrate")
            .await?;
        let listed = listed(&files);
        if dry_run {
            return json_result(json!({
                "dry_run": true, "branch": plan.branch, "head": plan.head, "tip": plan.tip,
                "files": listed,
            }));
        }
        let (set, removed) = self
            .integration_set(
                &plan,
                files,
                args.task.as_deref(),
                "agent_worktree_integrate",
            )
            .await?;
        json_result(json!({
            "dry_run": false,
            "id": set.id,
            "name": set.name,
            "branch": plan.branch,
            "head": plan.head,
            "tip": plan.tip,
            "files": listed,
            "worktree": set.worktree,
            "notice": worktree_notice(set.worktree.as_ref()),
            "removed": removed,
        }))
    }
}

/// One file of an integration: its workspace-relative path, its text now (that of `HEAD`) and its
/// merged text, `None` for a new or a deleted file.
pub(super) type IntegrationFile = (String, Option<String>, Option<String>);

/// The files of an integration as its answers list them.
pub(super) fn listed(files: &[IntegrationFile]) -> Vec<serde_json::Value> {
    files
        .iter()
        .map(|(p, before, after)| {
            json!({"path": p, "new_file": before.is_none(), "delete": after.is_none()})
        })
        .collect()
}

impl IdeServer {
    /// The files of `plan` checked against the workspace (`SPEC-0365` behaviours 13 and 14): each
    /// inside the workspace, secret-like names only with `secret-read`, and each holding its `HEAD`
    /// text in the workspace, else a conflict naming the files.
    pub(super) async fn integration_files(
        &self,
        plan: &integrate::Integration,
        tool: &str,
    ) -> Result<Vec<IntegrationFile>, McpError> {
        let mut files = Vec::new();
        let mut changed = Vec::new();
        for f in &plan.files {
            let (rel, file) = self.set_file_path(&f.path)?;
            let current = self.set_current_text(&file)?;
            if current != f.before {
                changed.push(rel.clone());
            }
            files.push((rel, current, f.after.clone()));
        }
        let named: Vec<&str> = files.iter().map(|(p, ..)| p.as_str()).collect();
        self.guard_set_secrets(tool, &named).await?;
        if !changed.is_empty() {
            return Err(McpError::invalid_params(
                format!(
                    "conflict: {} differ from HEAD in the workspace; commit or set aside those changes, then integrate {} again; nothing was made",
                    changed.join(", "),
                    plan.branch
                ),
                None,
            ));
        }
        Ok(files)
    }

    /// Makes the change set of `plan` with `files` (`SPEC-0365` behaviour 15) and logs it for
    /// `tool`; answers the set and the ids of older sets removed to make room.
    pub(super) async fn integration_set(
        &self,
        plan: &integrate::Integration,
        files: Vec<IntegrationFile>,
        task: Option<&str>,
        tool: &str,
    ) -> Result<(ChangeSet, Vec<String>), McpError> {
        let _one = SETS.lock().await;
        let caller = self.client_name();
        let meta = masked_meta(task, &plan.branch, None, None);
        let name = masked(&format!("Integrate {} at {}", plan.branch, &plan.tip[..12]));
        let worktree = self.worktree_of();
        let mut set = ChangeSet::new(
            &name,
            &self.canonical_root()?.to_string_lossy(),
            meta,
            worktree,
        );
        let paths: Vec<String> = files.iter().map(|(p, ..)| p.clone()).collect();
        for (path, current, after) in files {
            let edit = after.map_or(Edit::Delete, Edit::Text);
            set.propose(&path, current, edit).map_err(set_error)?;
        }
        set.note("integrate", &caller, paths);
        let store = self.set_store();
        let removed = store.make_room().map_err(set_error)?;
        store.create(&mut set).map_err(set_error)?;
        self.log_set(json!({
            "time": unix_time(),
            "tool": tool,
            "change_set": set.id,
            "branch": plan.branch,
            "tip": plan.tip,
            "files": set.files.len(),
        }))?;
        Ok((set, removed))
    }
}
