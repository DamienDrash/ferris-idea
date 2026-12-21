//! The tools on the state of the running window: editor tabs and split groups, the Project tree,
//! the undo of its file operations and the tooltips. Their own tool router and their own rows of
//! the effects table, the open-files list, the groups and the sources of untrusted text:
//! `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, SETTINGS, ToolEffect, UI, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.2
/// behaviours 25, 31): `list` is the call without `action` and needs no right.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{bound, split};
    const STEP: &[Change] = &[Change::Files, Change::Ide];
    &[split("file_operation_undo", "action", &[
        bound("list", None, &[], Dry::None, &[], &[]),
        bound("undo", Some("undo"), STEP, Dry::None, &[], &[WRITE]),
        bound("redo", Some("redo"), STEP, Dry::None, &[], &[WRITE]),
    ])]
};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("editor_tabs", &[Change::Ide], Dry::None, &[], &[UI]),
    tool("file_operation_undo", &[Change::Files, Change::Ide], Dry::None, &[], &[WRITE]),
    tool("project_tree", &[Change::Settings, Change::Ide], Dry::None, &[], &[UI, SETTINGS]),
    tool("ui_tooltips", &[], Dry::None, &[], &[]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] =
    &[("file_operation_undo", "the window's own Project tree undo")];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("editor_tabs", Group::Ide),
    ("file_operation_undo", Group::Files),
    ("project_tree", Group::Files),
    ("ui_tooltips", Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("editor_tabs", &[S::Files]),
    ("file_operation_undo", &[]),
    ("project_tree", &[S::Files]),
    ("ui_tooltips", &[S::Files]),
];

/// Arguments of `editor_tabs` (`SPEC-0059` v9 behaviour 21, `SPEC-0112` v5 behaviour 11).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorTabsArgs {
    /// `list` (default), `open`, `activate`, `close`, `close_others`, `close_all`, `pin`, `unpin`,
    /// `reopen_closed`, `split_right`, `split_down`, `move_to_group` or `unsplit_all`.
    #[serde(default)]
    pub action: Option<String>,
    /// The group to act in, by its `id` from `list` (default: the group with the focus).
    #[serde(default)]
    pub group: Option<usize>,
    /// The tab's file, workspace-relative or absolute (default: the group's active tab).
    #[serde(default)]
    pub path: Option<String>,
    /// For `move_to_group`: the target group (default: the next group in reading order).
    #[serde(default)]
    pub to_group: Option<usize>,
}

/// Arguments of `project_tree` (`SPEC-0275` v10 behaviour 31).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProjectTreeArgs {
    /// `list` (default), `expand`, `collapse`, `select`, `compact`, `expand_all` or
    /// `collapse_all`.
    #[serde(default)]
    pub action: Option<String>,
    /// For `expand`, `collapse` and `select`: the file or folder, workspace-relative or absolute.
    /// Any folder of a compacted row means that row. For `expand_all`: the folder to open with
    /// every folder below it; without it the selected folder, as the header button.
    #[serde(default)]
    pub path: Option<String>,
    /// For `compact`: whether "Compact Middle Packages" is on.
    #[serde(default)]
    pub on: Option<bool>,
}

/// Arguments of `file_operation_undo` (`SPEC-0275` v16 behaviour 43).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FileOperationUndoArgs {
    /// `list` (default), `undo` or `redo`.
    #[serde(default)]
    pub action: Option<String>,
}

/// Arguments of `ui_tooltips` (`SPEC-0294` behaviour 10).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct UiTooltipsArgs {
    /// Only controls whose name contains this text (e.g. `debug-`, `stripe-`, `gutter-`).
    pub control: Option<String>,
}

#[tool_router(router = window_state_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The editor tabs and split groups of the running Ferris IDEA window. `list` (default) returns `groups` in reading order (id, place, focused, tabs with path, pinned, modified, active), plus `focused` and `reopenable`. Other actions act on tab `path` (default active) of `group` (default focused); `open` opens a workspace file in a tab, focuses it and brings the window to front. A tab with unsaved changes is never closed and is named in `kept_modified`. Changes only the view, needs no right. Served by the window over HTTP; unavailable over stdio."
    )]
    async fn editor_tabs(
        &self,
        Parameters(args): Parameters<EditorTabsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let action = args.action.unwrap_or_else(|| "list".into());
        if !window::EDITOR_TAB_ACTIONS.contains(&action.as_str()) {
            return Err(McpError::invalid_params(
                format!(
                    "unknown action `{action}`; one of {}",
                    window::EDITOR_TAB_ACTIONS.join(", ")
                ),
                None,
            ));
        }
        let Some(window) = self.window.clone() else {
            return Err(McpError::invalid_params(
                "no window: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); editor tabs are served by the window's MCP server over HTTP",
                None,
            ));
        };
        let path = if action == "open" {
            // A file of the workspace only, checked before the user or the window is asked
            // (SPEC-0094 v7 behaviour 21).
            Some(
                self.workspace_file(args.path.as_deref())?
                    .display()
                    .to_string(),
            )
        } else {
            args.path
                .as_deref()
                .map(|p| self.any_path(p).display().to_string())
        };
        if action != "list" {
            // Changing the user's tabs is operating the window (SPEC-0053 v8 behaviour 13).
            self.require(ferris_idea_core::Grant::Ui).await?;
        }
        let request = serde_json::json!({
            "action": action,
            "group": args.group,
            "path": path,
            "to_group": args.to_group,
        });
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.editor_tabs(self.workspace.root().to_path_buf(), request, reply);
        let state = answer
            .await
            .map_err(|_| McpError::internal_error("the window did not answer", None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(state)
    }

    #[tool(
        description = "The project tree of the running Ferris IDEA window. `list` (default) returns `compact_middle_packages`, the `view` and the visible `rows` in order (name, depth, kind, selected, workspace-relative path, expanded, project `role`, and `folders` for compacted rows, whose `path` is the innermost folder). `expand`, `collapse`, `select`, `expand_all` (at most 200 folders) and `collapse_all` change the view and need the `ui` right; `compact` toggles Compact Middle Packages in the IDE settings and needs `settings`. Served by the window over HTTP; unavailable over stdio."
    )]
    async fn project_tree(
        &self,
        Parameters(args): Parameters<ProjectTreeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let action = args.action.unwrap_or_else(|| "list".into());
        if !window::PROJECT_TREE_ACTIONS.contains(&action.as_str()) {
            return Err(McpError::invalid_params(
                format!(
                    "unknown action `{action}`; one of {}",
                    window::PROJECT_TREE_ACTIONS.join(", ")
                ),
                None,
            ));
        }
        let Some(window) = self.window.clone() else {
            return Err(McpError::invalid_params(
                "no window: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); the project tree is served by the window's MCP server over HTTP",
                None,
            ));
        };
        match action.as_str() {
            "list" => {}
            // Kept in the IDE settings, for every project (SPEC-0053 v8 behaviour 12).
            "compact" => self.require(ferris_idea_core::Grant::Settings).await?,
            // Changing what the tree shows is operating the window (behaviour 12).
            _ => self.require(ferris_idea_core::Grant::Ui).await?,
        }
        let path = args
            .path
            .as_deref()
            .map(|p| self.any_path(p).display().to_string());
        let request = serde_json::json!({ "action": action, "path": path, "on": args.on });
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.project_tree(self.workspace.root().to_path_buf(), request, reply);
        let state = answer
            .await
            .map_err(|_| McpError::internal_error("the window did not answer", None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(state)
    }

    #[tool(
        description = "Undo and redo of Project-tree file operations in the running window (New, Rename, Paste, Delete). `list` (default, no right) returns the next `undo` and `redo` steps with label, kind and paths. `undo` and `redo` skip the window's question, need the `write` right and are logged. A step is refused without touching anything when its items changed on disk, its target is taken or gone, an editor has unsaved changes, or the kept copy differs. Deleted items return only from `.ferris-idea/history/undo` (up to 64 MiB) to their old path. File tools (`create_file`, `delete_file`, ...) are not in this history. Window over HTTP only."
    )]
    async fn file_operation_undo(
        &self,
        Parameters(args): Parameters<FileOperationUndoArgs>,
    ) -> Result<CallToolResult, McpError> {
        let action = args.action.unwrap_or_else(|| "list".into());
        if !window::FILE_UNDO_ACTIONS.contains(&action.as_str()) {
            return Err(McpError::invalid_params(
                format!(
                    "unknown action `{action}`; one of {}",
                    window::FILE_UNDO_ACTIONS.join(", ")
                ),
                None,
            ));
        }
        let Some(window) = self.window.clone() else {
            return Err(McpError::invalid_params(
                "no window: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); the history of file operations is kept by the window and served by its MCP server over HTTP",
                None,
            ));
        };
        let changes = action != "list";
        if changes {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        let root = self.workspace.root().to_path_buf();
        let request = serde_json::json!({ "action": action });
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.file_operation_undo(root.clone(), request, reply);
        let answered = answer
            .await
            .map_err(|_| McpError::internal_error("the window did not answer", None))?;
        if changes {
            let said = match &answered {
                Ok(state) => state["done"].as_str().unwrap_or_default().to_owned(),
                Err(why) => why.clone(),
            };
            self.log(
                &root,
                serde_json::json!({
                    "time": unix_time(), "tool": "file_operation_undo",
                    "action": action, "ok": answered.is_ok(), "result": said,
                }),
            )?;
        }
        json_result(answered.map_err(|e| McpError::invalid_params(e, None))?)
    }

    #[tool(
        description = "The tooltips of the running Ferris IDEA window: `shown` is the tooltip on screen now (its `text` with title, shortcut of the keymap in use and detail lines, its box `x`, `y`, `width`, `height` in window coordinates, the `pointer` position and the `window` size) or null; `controls` lists every control drawn with a tooltip by `name` (element id: `debug-rerun`, `stripe-project`, `tab-0`, `gutter-breakpoint-12`, `status-caret`…) with its `text`. `control` keeps only names containing it. Read-only, needs no right. Served by the window over HTTP; a server without a window (stdio) cannot see it."
    )]
    async fn ui_tooltips(
        &self,
        Parameters(args): Parameters<UiTooltipsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let Some(window) = self.window.clone() else {
            return Err(McpError::invalid_params(
                "no window: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); tooltips are read through the window's MCP server over HTTP",
                None,
            ));
        };
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.tooltips(reply);
        let report = answer.await.map_err(|_| {
            McpError::internal_error("the window did not report its tooltips", None)
        })?;
        json_result(report.filtered(args.control.as_deref()))
    }
}
