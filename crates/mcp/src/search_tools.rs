//! The search tools of the MCP server: find and replace in files, folding ranges and Search
//! Everywhere. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = search_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Find text or a regular expression in the project's own source files. Virtual environments (`.venv`), installed dependencies (`node_modules`), build output and files ignored by Git are not searched unless `include_non_project` is true or `directory` names such a folder; `not_searched` says what was left out. Binary files and files over 10 MiB are skipped. Returns matches with path, 0-based line and column, `end_line` and `end_column` (0-based, just after the match; a match over a line break ends on a later line) and the text of the first line. An invalid regular expression is an error. Options: match case, whole words, file mask such as `*.rs, *.toml`."
    )]
    pub(crate) async fn search_in_files(
        &self,
        Parameters(args): Parameters<SearchInFilesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let query = ferris_idea_core::Query {
            pattern: args.pattern,
            regex: args.regex.unwrap_or(false),
            match_case: args.match_case.unwrap_or(false),
            whole_words: args.whole_words.unwrap_or(false),
        };
        use ferris_idea_languages::syntax::SearchContext;
        let context = match args.context.as_deref().unwrap_or("anywhere") {
            "anywhere" => SearchContext::Anywhere,
            "in_comments" => SearchContext::InComments,
            "in_strings" => SearchContext::InStrings,
            "except_comments" => SearchContext::ExceptComments,
            "except_strings" => SearchContext::ExceptStrings,
            "except_comments_and_strings" => SearchContext::ExceptCommentsAndStrings,
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown context: {other}"),
                    None,
                ));
            }
        };
        let scope = find_scope(
            args.file_mask.as_deref(),
            args.directory.as_deref(),
            args.include_non_project,
        );
        let mut found = ferris_idea_core::search_scope(
            &self.workspace,
            &query,
            &scope,
            args.max_matches.unwrap_or(1000),
        )
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if context != SearchContext::Anywhere {
            for f in &mut found.files {
                let Ok(text) = std::fs::read_to_string(self.workspace.root().join(&f.path)) else {
                    continue;
                };
                let kept = context.filter(
                    &f.path,
                    &text,
                    f.matches.iter().map(|m| m.start..m.end).collect(),
                );
                f.matches.retain(|m| kept.contains(&(m.start..m.end)));
            }
            found.files.retain(|f| !f.matches.is_empty());
        }
        // Files whose names commonly hold secrets give only their path (SPEC-0053 v6 behaviour 10).
        let mut withheld = Vec::new();
        found.files.retain(|f| {
            let path = f.path.to_string_lossy().into_owned();
            if self.withholds(&path) {
                withheld.push(path);
                return false;
            }
            true
        });
        self.log_withheld("search_in_files", &withheld);
        // Each match with its end (SPEC-0029 v6 behaviour 6a): on its first line from the line's
        // text; a match over a line break from the file's text.
        let root = self.workspace.root().to_path_buf();
        let matches: Vec<serde_json::Value> = found
            .files
            .iter()
            .flat_map(|f| {
                let mut text: Option<String> = None;
                f.matches
                    .iter()
                    .map(|m| {
                        let length = m.end.saturating_sub(m.start);
                        let (end_line, end_column) =
                            if m.column + length <= m.line_text.chars().count() {
                                (m.line, m.column + length)
                            } else {
                                let text = text.get_or_insert_with(|| {
                                    std::fs::read_to_string(root.join(&f.path)).unwrap_or_default()
                                });
                                match_end(text, m.end).unwrap_or((m.line, m.column + length))
                            };
                        serde_json::json!({"path": f.path.to_string_lossy(), "line": m.line,
                            "column": m.column, "end_line": end_line, "end_column": end_column,
                            "line_text": m.line_text})
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut out = serde_json::json!({
            "matches": matches, "skipped_files": found.skipped, "truncated": found.truncated,
            "not_searched": not_searched_json(&found),
        });
        withheld_note(&mut out, &withheld);
        json_result(out)
    }

    #[tool(
        description = "Preview a find-and-replace across the project's own source files: per file the replacements (line, old, new) and the number of changes. Nothing is written. Files that are not the project's own (virtual environments, installed dependencies, build output, ignored files) are changed only with `include_non_project`; without it a `directory` such as `.venv/lib` lists them under `not_changed` with the reason."
    )]
    pub(crate) async fn replace_in_files_preview(
        &self,
        Parameters(args): Parameters<ReplacePreviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let query = ferris_idea_core::Query {
            pattern: args.pattern,
            regex: args.regex.unwrap_or(false),
            match_case: args.match_case.unwrap_or(false),
            whole_words: args.whole_words.unwrap_or(false),
        };
        let finder = ferris_idea_core::Finder::new(&query)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let include_non_project = args.include_non_project.unwrap_or(false);
        let scope = find_scope(
            args.file_mask.as_deref(),
            args.directory.as_deref(),
            args.include_non_project,
        );
        let found = ferris_idea_core::search_scope(&self.workspace, &query, &scope, usize::MAX)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // A replacement never leaves the project's own sources unasked (SPEC-0029 v2
        // behaviour 9): a named directory shows what is there, it does not allow changing it.
        let own = ferris_idea_core::OwnSources::new(self.workspace.root());
        let mut files = Vec::new();
        let mut not_changed = Vec::new();
        let mut withheld = Vec::new();
        for f in &found.files {
            let path = f.path.to_string_lossy().into_owned();
            if self.withholds(&path) {
                withheld.push(path);
                continue;
            }
            if let Some(why) = ferris_idea_core::not_replaceable(&own, &f.path, include_non_project)
            {
                not_changed.push(serde_json::json!({
                    "path": f.path.to_string_lossy(), "matches": f.matches.len(),
                    "reason": why.reason(),
                }));
                continue;
            }
            let Some(text) = ferris_idea_core::searchable_text(&self.workspace, &f.path) else {
                continue;
            };
            let (list, _) = finder.replace(&text, &args.replacement);
            let changes: Vec<serde_json::Value> = list
                .iter()
                .map(|r| serde_json::json!({"line": r.found.line, "column": r.found.column, "old": r.old, "new": r.new}))
                .collect();
            files.push(serde_json::json!({"path": f.path.to_string_lossy(), "count": changes.len(), "changes": changes}));
        }
        let mut out = serde_json::json!({
            "files": files, "not_changed": not_changed,
            "not_searched": not_searched_json(&found),
        });
        if !not_changed.is_empty() {
            out["note"] = serde_json::json!(format!(
                "{} not changed: not the project's own sources. Pass `include_non_project: true` to replace there.",
                if not_changed.len() == 1 {
                    "1 file".to_owned()
                } else {
                    format!("{} files", not_changed.len())
                }
            ));
        }
        self.log_withheld("replace_in_files_preview", &withheld);
        withheld_note(&mut out, &withheld);
        json_result(out)
    }

    #[tool(
        description = "Folding regions of a workspace file from its syntax tree: 0-based start and end line and kind. Each has `collapsed_text` (the placeholder shown when folded) and, where the placeholder replaces the rest of the first line, `keep` (characters that stay). `doc` marks documentation comments and `outermost` the container Collapse All leaves open. Kinds: block, comment, imports, or a custom region."
    )]
    pub(crate) async fn folding_ranges(
        &self,
        Parameters(args): Parameters<FoldingRangesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let doc = self.syntax_document(&args.path)?;
        // One-line Java methods are folded when the file opens and show their statement
        // (SPEC-0083 v2 behaviour 8).
        let bodies = doc.one_line_bodies();
        let regions: Vec<serde_json::Value> = doc
            .folding()
            .into_iter()
            .map(|r| {
                let mut v = serde_json::json!(r);
                if let Some(b) = bodies
                    .iter()
                    .find(|b| b.start_line == r.start_line && b.end_line == r.end_line)
                {
                    v["collapsed_text"] = serde_json::json!(b.placeholder);
                }
                v
            })
            .collect();
        json_result(regions)
    }

    #[tool(
        description = "Search Everywhere: workspace files, classes, symbols (C, Go, Java, JavaScript, Python, Rust, TypeScript), IDE actions with shortcuts and text lines, by a few characters of the name. Query parts match word starts: camel humps (`OrSe` finds OrderService), `*` anywhere, `model.Ord` by package, `name:12` for line 12 (returned 0-based as `line`); arithmetic (`12*7`) returns `calculator`. Results grouped and ranked. Files exclude `.venv`, `node_modules`, build output and Git-ignored files unless `include_non_project`; `not_listed` says what was left out."
    )]
    pub(crate) async fn search_everywhere(
        &self,
        Parameters(args): Parameters<SearchEverywhereArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::everywhere::{Categories, TextOptions, search_everywhere};
        let want = |c: &str, default: bool| {
            args.categories
                .as_ref()
                .map_or(default, |cs| cs.iter().any(|x| x == c))
        };
        let categories = Categories {
            files: want("files", true),
            classes: want("classes", false),
            symbols: want("symbols", true),
            actions: want("actions", true),
            text: want("text", true),
        };
        let files = self.files()?;
        let keymap = self.user_keymap();
        let plugin_actions = self.plugin_actions();
        // The window's recent files (SPEC-0069) rank first, as in the popup.
        let recent: Vec<std::path::PathBuf> =
            std::fs::read_to_string(self.workspace.root().join(".ferris-idea/recent-files"))
                .unwrap_or_default()
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(std::path::PathBuf::from)
                .collect();
        // Files: the project's own sources unless asked otherwise (SPEC-0031 v5 behaviour 12).
        let (file_names, not_listed) = if !categories.files {
            (None, None)
        } else {
            let own = ferris_idea_core::OwnSources::new(self.workspace.root());
            if args.include_non_project.unwrap_or(false) {
                (Some(own.everything(None)), None)
            } else {
                let listing = own.listing(None);
                let line = listing.not_listed_line();
                (Some(listing.files), line)
            }
        };
        let mut found = search_everywhere(
            ferris_idea_languages::everywhere::Sources {
                root: self.workspace.root(),
                files: &files,
                keymap: &keymap,
                extra_actions: &plugin_actions,
                recent: &recent,
                text_options: TextOptions {
                    match_case: args.match_case.unwrap_or(false),
                    whole_words: args.whole_words.unwrap_or(false),
                    regex: args.regex.unwrap_or(false),
                },
                file_names: file_names.as_deref(),
            },
            &args.query,
            categories,
            args.limit.unwrap_or(20),
            None,
        );
        found.not_listed =
            not_listed.map(|l| format!("{l}. Pass `include_non_project: true` to list them."));
        let mut withheld = Vec::new();
        if let Some(text) = &mut found.text {
            text.retain(|hit| {
                if self.withholds(&hit.path) {
                    withheld.push(hit.path.clone());
                    return false;
                }
                true
            });
        }
        withheld.sort();
        withheld.dedup();
        self.log_withheld("search_everywhere", &withheld);
        let mut out = serde_json::to_value(&found)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        withheld_note(&mut out, &withheld);
        json_result(out)
    }
}
