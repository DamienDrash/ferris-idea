//! The formatter helpers of the MCP server: where the Python tools are looked for, formatting with
//! the Python formatter or Prettier, and optimizing imports in Python, scripts and Rust (`SPEC-0075` v8).
//! Moved out of `lib.rs` without a change (ROADMAP M8.8); the methods are `pub(crate)` so the tool
//! modules keep calling them.

use crate::*;

impl IdeServer {
    /// Where the Python tools of the workspace are looked for, with the trust this server
    /// applies (`SPEC-0329` behaviours 1–2).
    pub(crate) fn python_tool_search(
        &self,
        root: &std::path::Path,
    ) -> ferris_idea_languages::python_tools::ToolSearch {
        ferris_idea_languages::python_tools::ToolSearch {
            trusted: self.require_trusted().is_ok(),
            ..ferris_idea_languages::python_tools::ToolSearch::for_workspace(root)
        }
    }

    /// `format_file` for a Python file (`SPEC-0329` behaviours 4 and 8).
    pub(crate) async fn python_format_file(
        &self,
        root: &std::path::Path,
        file: &std::path::Path,
        range: Option<ferris_idea_languages::insight::Range>,
        dry_run: bool,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::python_tools::{self, ToolKind};
        let search = self.python_tool_search(root);
        let tool = python_tools::find_formatter(&search).ok_or_else(|| {
            McpError::invalid_params(
                python_tools::missing(&search, &[ToolKind::Ruff, ToolKind::Black]),
                None,
            )
        })?;
        let text = self.read_document(file)?;
        let (t, f, x) = (tool.clone(), file.to_path_buf(), text.clone());
        let formatted =
            tokio::task::spawn_blocking(move || python_tools::format(&t, &f, &x, range.as_ref()))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e, None))?;
        let mut plan = python_tools::plan(file, &text, &formatted);
        let applied = !dry_run;
        if applied && formatted != text {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(file, &text, &formatted).await?;
        }
        if let Ok(rel) = plan.edits.path.strip_prefix(root) {
            plan.edits.path = rel.to_path_buf();
        }
        json_result(serde_json::json!({
            "applied": applied,
            "plan": plan,
            "formatter": tool.kind,
            "formatter_path": tool.bin,
        }))
    }

    /// `format_file` with the project's Prettier (`SPEC-0123` v4 behaviour 5a): the plan of
    /// `SPEC-0043` behaviour 3 from Prettier's text.
    pub(crate) async fn prettier_format_file(
        &self,
        root: &std::path::Path,
        file: &std::path::Path,
        tool: ferris_idea_languages::js_tools::JsTool,
        dry_run: bool,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::js_tools;
        let text = self.read_document(file)?;
        let (t, f, x) = (tool.clone(), file.to_path_buf(), text.clone());
        let formatted = tokio::task::spawn_blocking(move || js_tools::prettier_format(&t, &f, &x))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        let mut plan = ferris_idea_languages::python_tools::plan(file, &text, &formatted);
        let applied = !dry_run;
        if applied && formatted != text {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(file, &text, &formatted).await?;
        }
        if let Ok(rel) = plan.edits.path.strip_prefix(root) {
            plan.edits.path = rel.to_path_buf();
        }
        json_result(serde_json::json!({
            "applied": applied,
            "plan": plan,
            "formatter": "prettier",
            "formatter_path": tool.bin,
        }))
    }

    /// `optimize_imports` for a Python file (`SPEC-0329` behaviours 5, 6 and 8).
    pub(crate) async fn python_optimize_imports(
        &self,
        path: &str,
        dry_run: bool,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::python_tools;
        let (root, file) = self.source(path)?;
        let text = self.read_document(&file)?;
        let search = self.python_tool_search(&root);
        let ruff_waits = python_tools::ruff_waits_for_trust(&search);
        let done = match python_tools::find_ruff(&search) {
            Some(ruff) => {
                let (f, x) = (file.clone(), text.clone());
                tokio::task::spawn_blocking(move || python_tools::ruff_imports(&ruff, &f, &x))
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?
            }
            None => {
                python_tools::language_server_imports_in(&root, &file, &text, INSIGHT_WAIT).await
            }
        }
        .map_err(|e| McpError::invalid_params(e, None))?;
        let changed = done.text != text;
        let applied = changed && !dry_run;
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &done.text).await?;
        }
        json_result(serde_json::json!({
            "changed": changed,
            "applied": applied,
            "removed": done.removed,
            "left": done.left,
            "by": done.by,
            "sorted": done.sorted,
            "summary": python_tools::summary(&done, changed, ruff_waits),
            "text": done.text,
        }))
    }

    /// `optimize_imports` on the editor's text for JavaScript, TypeScript, Vue, Svelte
    /// (`SPEC-0123` v4 behaviour 6) and Rust (`SPEC-0075` v8 behaviour 9).
    pub(crate) async fn js_optimize_imports(
        &self,
        path: &str,
        dry_run: bool,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::format::organize_imports_beside;
        let (root, file) = self.source(path)?;
        let text = self.read_document(&file)?;
        let (done, summary) =
            organize_imports_beside(self.shown_texts(&file), &root, &file, &text, INSIGHT_WAIT)
                .await
                .map_err(|e| McpError::invalid_params(e, None))?;
        let changed = done.text != text;
        let applied = changed && !dry_run;
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &done.text).await?;
        }
        json_result(serde_json::json!({
            "changed": changed,
            "applied": applied,
            "removed": done.removed,
            "left": done.left,
            "by": done.by,
            "sorted": done.sorted,
            "summary": summary,
            "text": done.text,
        }))
    }
}
