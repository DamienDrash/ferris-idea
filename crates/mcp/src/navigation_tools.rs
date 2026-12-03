//! The navigation tools of the MCP server: quick definition, the header or source of a C/C++ file,
//! the test of a class and its creation, and related files. Their own tool router and their own
//! rows of the effects table, the open-files list, the groups and the sources of untrusted text:
//! `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, Reach, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("create_test", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("goto_test", &[], Dry::None, &[], &[]),
    tool("header_source", &[], Dry::None, &[], &[]),
    tool("quick_definition", &[], Dry::None, &[Reach::Process], &[]),
    tool("related_files", &[], Dry::None, &[], &[]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] =
    &[("create_test", "never overwrites: new files only")];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("create_test", Group::Editing),
    ("goto_test", Group::Navigation),
    ("header_source", Group::Files),
    ("quick_definition", Group::Navigation),
    ("related_files", Group::Files),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("create_test", &[S::Files]),
    ("goto_test", &[S::Files, S::LanguageServer]),
    ("header_source", &[S::Files]),
    ("quick_definition", &[S::Files, S::LanguageServer]),
    ("related_files", &[S::Files]),
];

/// Arguments of `quick_definition` (`SPEC-0081` v4 behaviour 7).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct QuickDefinitionArgs {
    /// Workspace-relative file path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character in the line (Unicode scalar values).
    pub character: u64,
}

/// Arguments of `create_test` (`SPEC-0122` v10 behaviour 4a).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CreateTestArgs {
    /// Workspace-relative path of the Java or Kotlin class.
    pub path: String,
    /// Only report where the test is and what a new one holds (default true).
    pub dry_run: Option<bool>,
}

#[tool_router(router = navigation_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Quick Definition for the symbol at a position (saved content): the source of its implementations from the language server, else its definition (`kind`). `targets` sorted by path and line, each with 0-based lines and the enclosing declaration's text (cut after 40 lines; else 12 lines). `outside` names non-file targets such as library classes. Read-only."
    )]
    async fn quick_definition(
        &self,
        Parameters(args): Parameters<QuickDefinitionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let found = ferris_idea_languages::quick_definition::targets(
            &root,
            &file,
            None,
            args.line,
            args.character,
            INSIGHT_WAIT,
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let targets: Vec<serde_json::Value> = found
            .locations
            .iter()
            .filter_map(|l| {
                let text = std::fs::read_to_string(&l.path).ok()?;
                let source = ferris_idea_languages::quick_definition::source_at(
                    &l.path,
                    &text,
                    l.range.start_line as usize,
                )?;
                let path = l
                    .path
                    .strip_prefix(&root)
                    .unwrap_or(&l.path)
                    .to_string_lossy()
                    .replace('\\', "/");
                Some(serde_json::json!({
                    "path": path,
                    "line": source.line,
                    "end_line": source.end_line,
                    "text": source.text,
                    "truncated": source.truncated,
                }))
            })
            .collect();
        json_result(serde_json::json!({
            "kind": found.kind,
            "targets": targets,
            "outside": found.outside,
        }))
    }

    #[tool(
        description = "Header/Source for a workspace file: the headers of a C, C++ or Objective-C source file, or the sources of a header, by file names alone among the project's own files. Headers are .h .hh .hpp .hxx .h++ .inl, sources .c .cc .cpp .cxx .c++ .m .mm; the counterpart has the same name without the extension. Returns `known` (false for a file of another language), `is_header` and `candidates`: workspace-relative paths, those sharing the most folder names with the file first, then by path. Reads only file names."
    )]
    async fn header_source(
        &self,
        Parameters(args): Parameters<RelatedFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, relative) = self.project_file(&args.path)?;
        let Some(is_header) = ferris_idea_languages::related::is_header(&relative) else {
            return json_result(serde_json::json!({ "known": false, "candidates": [] }));
        };
        let files = ferris_idea_core::OwnSources::new(&root).files();
        let candidates: Vec<String> =
            ferris_idea_languages::related::header_source(&relative, &files)
                .unwrap_or_default()
                .iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .collect();
        json_result(serde_json::json!({
            "known": true,
            "is_header": is_header,
            "candidates": candidates,
        }))
    }

    #[tool(
        description = "Go to Test for a workspace file: the tests of a source file, or the files a test file tests, by file names alone among the project's own files. Test names: `test_x.py` and `x_test.py`, `x_test.go`, `x.test.*` and `x.spec.*` of JavaScript and TypeScript, `XTest` and `XTests` of Java, Kotlin, Groovy, Scala, C#, PHP and Swift. Returns `known` (false for a file whose language has no naming rule), `is_test`, `subject` (the name without the test affix) and `candidates`: workspace-relative paths, those sharing the most folder names with the file first, then by path. Reads only file names; creates nothing."
    )]
    async fn goto_test(
        &self,
        Parameters(args): Parameters<RelatedFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, relative) = self.project_file(&args.path)?;
        let Some(name) = ferris_idea_languages::related::test_name(&relative) else {
            return json_result(serde_json::json!({ "known": false, "candidates": [] }));
        };
        let files = ferris_idea_core::OwnSources::new(&root).files();
        let candidates: Vec<String> =
            ferris_idea_languages::related::counterparts(&relative, &files)
                .unwrap_or_default()
                .iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .collect();
        json_result(serde_json::json!({
            "known": true,
            "is_test": name.is_test,
            "subject": name.subject,
            "candidates": candidates,
        }))
    }

    #[tool(
        description = "Test… of Generate for a Java or Kotlin class: its test class, the project's own (found by name as goto_test does) or a new one in the test root (`src/test/<lang>` beside `src/main/<lang>`, `test/` beside `src/`, else beside the class) with the class's package. Returns `path`, `exists`, `class`, `text` (of a new class) and `created`. dry_run defaults to true; dry_run=false writes a new class, never over a file."
    )]
    async fn create_test(
        &self,
        Parameters(args): Parameters<CreateTestArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, relative) = self.project_file(&args.path)?;
        let text = self.read_document(&root.join(&relative))?;
        let files = ferris_idea_core::OwnSources::new(&root).files();
        let plan = ferris_idea_languages::test_class::plan(&root, &relative, &text, &files)
            .map_err(|e| McpError::invalid_params(e, None))?;
        let created = !plan.exists && !args.dry_run.unwrap_or(true);
        if created {
            self.require(ferris_idea_core::Grant::Write).await?;
            let file = root.join(&plan.path);
            ferris_idea_core::file_ops::stays_inside(&root, &file)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            let written = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| {
                    use std::io::Write as _;
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&file)
                        .and_then(|mut f| f.write_all(plan.text.as_bytes()))
                });
            written.map_err(|e| McpError::invalid_params(format!("{}: {e}", plan.path), None))?;
        }
        json_result(serde_json::json!({
            "path": plan.path,
            "exists": plan.exists,
            "class": plan.class,
            "text": plan.text,
            "created": created,
        }))
    }

    #[tool(
        description = "Go to Related for a workspace file: the files Ferris IDEA's own model relates to it. For an HTML file the project's stylesheets it links with `<link rel=\"stylesheet\">`, in the order of the links (`relation: stylesheet`); for a CSS, SCSS or Less file the project's HTML files that link it, by path (`relation: linked_from`; at most 500 HTML files are read). Returns `known` (false for a file of another kind) and `files`, each with a workspace-relative `path` and `relation`. Reads only."
    )]
    async fn related_files(
        &self,
        Parameters(args): Parameters<RelatedFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, relative) = self.project_file(&args.path)?;
        let found =
            ferris_idea_languages::related::related_files(&root, &root.join(&relative), None);
        let files: Vec<serde_json::Value> = found
            .iter()
            .flatten()
            .map(|(path, relation)| {
                serde_json::json!({
                    "path": path.to_string_lossy().replace('\\', "/"),
                    "relation": relation,
                })
            })
            .collect();
        json_result(serde_json::json!({ "known": found.is_some(), "files": files }))
    }
}
