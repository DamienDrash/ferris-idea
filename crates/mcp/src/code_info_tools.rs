//! The code information tools of the MCP server: safe delete, the colours of a document and the
//! authors of code. Their own tool router and their own rows of the effects table, the open-files
//! list, the groups and the sources of untrusted text: `build.rs` finds them (ADR-0035). Moved out
//! of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, Reach, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("code_authors", &[], Dry::None, &[], &[]),
    tool("document_colors", &[], Dry::None, &[], &[]),
    tool("safe_delete", &[Change::Files], Dry::DryRun(true), &[Reach::Process], &[WRITE]),
];

/// These tools edit an open file through its buffer (`SPEC-0220` v4 behaviour 11).
pub(crate) const THROUGH_BUFFER_TOOLS: &[&str] = &["safe_delete"];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("code_authors", Group::Navigation),
    ("document_colors", Group::Navigation),
    ("safe_delete", Group::Editing),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("code_authors", &[S::Git, S::Files]),
    ("document_colors", &[S::Files, S::LanguageServer]),
    ("safe_delete", &[S::Files, S::LanguageServer]),
];

/// Arguments of `safe_delete` (`SPEC-0095` v12 behaviour 15f).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SafeDeleteArgs {
    /// Workspace-relative file path.
    pub path: String,
    /// 0-based line of the symbol (its declaration or a usage).
    pub line: u64,
    /// 0-based character in the line (Unicode scalar values).
    pub character: u64,
    /// Only report the declaration, the usages and the text after the deletion (default true).
    pub dry_run: Option<bool>,
    /// Delete although usages were found (default false).
    pub force: Option<bool>,
}

/// Arguments of `code_authors` (`SPEC-0292` v4).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CodeAuthorsArgs {
    /// Workspace-relative file path.
    pub path: String,
}

#[tool_router(router = code_info_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Safe Delete of the symbol at a position of a workspace file: finds usages as find_usages does and removes the declaration's whole lines with the comment, doc and annotation lines above it. Returns `declaration` (0-based lines), `usages`, `source`, `applied`, `refused` and the file's resulting `text`. Locals, parameters and declarations sharing a line with other code are errors. Dry run by default; dry_run=false deletes only without usages or with `force`, as one undo step in the open editor or on disk (refused if the file changed)."
    )]
    async fn safe_delete(
        &self,
        Parameters(args): Parameters<SafeDeleteArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        let symbol = text
            .lines()
            .nth(args.line as usize)
            .map(|l| word_at(l, args.character as usize))
            .unwrap_or_default();
        if symbol.is_empty() {
            return Err(McpError::invalid_params("no symbol at that position", None));
        }
        let open: std::collections::HashMap<PathBuf, String> = self
            .documents
            .list()
            .into_iter()
            .map(|d| (d.path, d.text.to_string()))
            .collect();
        let plan = ferris_idea_languages::safe_delete::plan_in(
            &root,
            &file,
            Some(&text),
            args.line,
            args.character,
            &symbol,
            &open,
            ferris_idea_languages::find_usages::DEADLINE,
            None,
        )
        .await
        .map_err(|e| McpError::invalid_params(e, None))?;
        let new_text = plan.new_text();
        let blocked = !plan.usages.is_empty() && !args.force.unwrap_or(false);
        let dry = args.dry_run.unwrap_or(true);
        let applied = !dry && !blocked;
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&plan.path, &plan.text, &new_text)
                .await?;
        }
        let relative = |p: &Path| {
            p.strip_prefix(&root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/")
        };
        let usages: Vec<serde_json::Value> = plan
            .usages
            .iter()
            .map(|u| {
                let line = open
                    .get(&u.path)
                    .cloned()
                    .or_else(|| std::fs::read_to_string(&u.path).ok())
                    .and_then(|t| {
                        t.lines()
                            .nth(u.range.start_line as usize)
                            .map(str::to_owned)
                    })
                    .unwrap_or_default();
                serde_json::json!({
                    "path": relative(&u.path),
                    "line": u.range.start_line,
                    "character": u.range.start_character,
                    "text": line.trim(),
                })
            })
            .collect();
        let refused = (!dry && blocked).then(|| {
            format!(
                "{} usage(s) found: nothing was deleted; pass force=true to delete anyway",
                plan.usages.len()
            )
        });
        json_result(serde_json::json!({
            "declaration": {
                "name": plan.name,
                "kind": plan.kind,
                "path": relative(&plan.path),
                "first_line": plan.lines.0,
                "last_line": plan.lines.1,
            },
            "usages": usages,
            "source": plan.source,
            "applied": applied,
            "refused": refused,
            "text": new_text,
        }))
    }

    #[tool(
        description = "The colours in a CSS, SCSS, Less or HTML file, as the editor's gutter swatches show them: hex, `rgb()`, `hsl()` and named colours in values, variables, `<style>` blocks and `style` attributes (never selectors, comments, strings or `url(…)`). Returns `known` (false for other languages) and `colors` with 0-based `line`, char `start`/`end`, `text` and `hex`. Open files are read as the editor shows them. Read only."
    )]
    async fn document_colors(
        &self,
        Parameters(args): Parameters<RelatedFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, relative) = self.project_file(&args.path)?;
        let path = root.join(&relative);
        let language = ferris_idea_languages::LanguageId::detect(&path).map(|l| l.lsp_id());
        let known = language.is_some_and(ferris_idea_languages::css_colors::has_colors);
        let colors: Vec<serde_json::Value> = match language.filter(|_| known) {
            Some(language) => {
                let resolved = self.resolve(&args.path)?;
                let text = match self
                    .documents
                    .get(&resolved)
                    .or_else(|| self.documents.get(&path))
                {
                    Some(doc) => doc.text.to_string(),
                    None => std::fs::read_to_string(&path).map_err(|e| {
                        McpError::invalid_params(format!("{}: {e}", args.path), None)
                    })?,
                };
                ferris_idea_languages::css_colors::document_colors(language, &text)
                    .iter()
                    .map(|c| {
                        serde_json::json!({
                            "line": c.line,
                            "start": c.start,
                            "end": c.end,
                            "text": c.text,
                            "hex": c.hex(),
                        })
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        json_result(serde_json::json!({ "known": known, "colors": colors }))
    }

    #[tool(
        description = "Authors of the declarations of a workspace file, as the editor shows them at the end of each declaration's line: for every class, interface, method and function with committed lines, the main author (most lines in the blame at HEAD; ties go to the newer commit) with email, the number of other authors, whether a line of it changed since HEAD, and the label as drawn (`Anna Muster +1 *`). 0-based `line` of the name, `start`/`end` lines of the declaration. An open file is read as the editor shows it; an untracked file is an error."
    )]
    async fn code_authors(
        &self,
        Parameters(args): Parameters<CodeAuthorsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let repo = self.repo()?;
        let relative = self.repo_path(&repo, &args.path)?;
        let path = self.resolve(&args.path)?;
        let text = match self.documents.get(&path) {
            Some(doc) => doc.text.to_string(),
            None => std::fs::read_to_string(&path)
                .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?,
        };
        let blame = match repo.blame_head(&relative) {
            Ok(b) => b,
            Err(ferris_idea_vcs::GitError::NotCommitted(_)) => {
                return json_result(serde_json::json!({ "declarations": [] }));
            }
            Err(e @ ferris_idea_vcs::GitError::Untracked(_)) => {
                return Err(McpError::invalid_params(e.to_string(), None));
            }
            Err(e) => return Err(McpError::internal_error(e.to_string(), None)),
        };
        let declarations: Vec<ferris_idea_vcs::DeclarationLines> =
            ferris_idea_languages::syntax::declaration_spans_of(&path, &text, 200)
                .into_iter()
                .map(|s| ferris_idea_vcs::DeclarationLines {
                    name: s.name,
                    kind: s.kind,
                    line: s.line,
                    start: s.start_line,
                    end: s.end_line,
                })
                .collect();
        let authors = ferris_idea_vcs::declaration_authors(&blame, &text, &declarations);
        json_result(serde_json::json!({ "declarations": authors }))
    }
}
