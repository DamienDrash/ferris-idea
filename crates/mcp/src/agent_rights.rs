//! The MCP tool `agent_rights` (`SPEC-0388` behaviour 65): the table of Settings › Tools ›
//! Permissions & Access as data, and the state of the two switches that let agents in from outside.
//! It only reads: no tool grants a right or switches one of them on. Its own tool router and rows
//! of the effects table: `build.rs` finds both (ADR-0035).

use std::path::PathBuf;

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::{
    Grant, RightsByProject, load_ide_settings, load_recent_projects, rights_by_project,
};

use crate::effects::{Dry, RECENT_PROJECTS, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// It reads; `scope: all` names the folders of other projects and needs the right for them.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_rights", &[], Dry::None, &[], &[RECENT_PROJECTS]),
];

/// The group of this module's tool (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("agent_rights", crate::groups::Group::Ide)];

/// It gives no untrusted text (`SPEC-0006` behaviour 25): the person's own files.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[("agent_rights", &[])];

/// Arguments of `agent_rights`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentRightsArgs {
    /// `own` (default): this workspace; `all`: every project of the grant file and the recent ones
    /// too, by folder, needs the `recent-projects` right.
    pub scope: Option<String>,
}

#[tool_router(router = agent_rights_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The table of Settings › Tools › Permissions & Access: `rights` names every right of agents (`right` as in the grant file, its plain `name`, what it `allows`, whether it `lowers_security`), `projects` the rights `granted` in this workspace; with `scope` `all` also in the user's other projects, which needs the `recent-projects` right. `switches` says whether MCP over HTTP is served and whether agents may operate the window at all. Read only: only the user grants a right or switches these on, in the window."
    )]
    async fn agent_rights(
        &self,
        Parameters(args): Parameters<AgentRightsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let all = match args.scope.as_deref() {
            None | Some("own") => false,
            Some("all") => true,
            Some(other) => {
                let text = format!("no scope `{other}`; one of own, all");
                return Err(McpError::invalid_params(text, None));
            }
        };
        if all {
            // The folders of other projects lie outside the workspace (SPEC-0094 v9 behaviour 23).
            self.require(Grant::RecentProjects).await?;
        }
        let recent: Vec<PathBuf> = (self.recent_projects_file.as_deref().filter(|_| all))
            .map(load_recent_projects)
            .unwrap_or_default();
        let file = self.permissions.file.as_deref();
        let mut table = file
            .map(|f| rights_by_project(f, std::slice::from_ref(&root), &recent))
            .unwrap_or_else(|| RightsByProject {
                projects: vec![(root.clone(), Default::default())],
                problem: None,
            });
        if !all {
            table.projects.truncate(1);
        }
        if all {
            self.log(
                &root,
                json!({
                    "time": unix_time(), "tool": "agent_rights", "count": table.projects.len(),
                    "right": Grant::RecentProjects.name(),
                }),
            )?;
        }
        let projects: Vec<Value> = (table.projects.iter().enumerate())
            .map(|(i, (path, held))| {
                let granted: Vec<&str> = (Grant::ALL.iter())
                    .filter(|g| held.contains(g))
                    .map(|g| g.name())
                    .collect();
                json!({"project": path, "this_workspace": i == 0, "granted": granted})
            })
            .collect();
        let rights = Grant::ALL.map(|g| {
            json!({
                "right": g.name(),
                "name": g.plain_name(),
                "allows": g.meaning(),
                "lowers_security": g.lowers_security(),
            })
        });
        let switches = self.ide_settings_file.as_deref().map(|f| {
            let now = load_ide_settings(f);
            json!({"mcp_over_http": now.mcp.http, "operate_window": now.ui.driver.external})
        });
        json_result(json!({
            "rights": rights,
            "projects": projects,
            "switches": switches,
            "file": file,
            "problem": table.problem,
            "changed_by": "only the user: a right is granted in the window's question or the grant file and taken back in Settings › Tools › Permissions & Access",
        }))
    }
}
