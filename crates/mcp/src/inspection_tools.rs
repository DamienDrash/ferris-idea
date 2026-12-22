//! The inspection tools of the MCP server: inspect, highlighting level, problem preview, reference
//! index, fixes, suppression, profiles and copyright. Moved out of `lib.rs` without a change
//! (ROADMAP M8.8).

use crate::*;

#[tool_router(router = inspection_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Run Ferris IDEA's own code inspections (as Code | Inspect Code) over the project or a file or folder. The inspection profile and `//noinspection`/`@SuppressWarnings` apply. Project-wide runs skip non-project files (summarised in `not_inspected`). Returns `findings` with path, 0-based line and column, inspection id, level, message and quick-fix title (apply with `fix_inspection`). Checks: Java checks (unused code, redundant casts, null dereferences, string ==, …), Kotlin empty catch, Python bare except, JS/TS coercing ==, merge markers, .properties problems, and repeated words, a/an and typos in text."
    )]
    pub(crate) async fn inspect_code(
        &self,
        Parameters(args): Parameters<InspectCodeArgs>,
    ) -> Result<CallToolResult, McpError> {
        // The whole project: its own sources. A file or folder named on purpose: whatever it is
        // (SPEC-0098 v8 behaviour 16).
        let path = args.path.as_deref().filter(|p| !p.is_empty());
        if let Some(path) = path {
            self.resolve(path)?;
        }
        let scope = ferris_idea_languages::inspections::inspection_files(
            self.workspace.root(),
            path.map(Path::new),
        );
        let only = match args.id.as_deref() {
            Some(id) => Some(ferris_idea_languages::inspections::known_id(id).ok_or_else(
                || McpError::invalid_params(format!("unknown inspection `{id}`"), None),
            )?),
            None => None,
        };
        // The grammar scope of the settings (SPEC-0155 v8 behaviour 14).
        self.load_grammar_scope();
        let findings = ferris_idea_languages::inspections::inspect_project_only(
            self.workspace.root(),
            &scope.files,
            only,
        );
        let mut out = serde_json::json!({ "findings": findings });
        if let Some(line) = scope.not_inspected {
            out["not_inspected"] = serde_json::json!(format!(
                "{line}. Name a file or folder as `path` to inspect it."
            ));
        }
        json_result(out)
    }

    #[tool(
        description = "The highlighting level of a file, as the editor's problem indicator offers it: `none` (no problems shown), `syntax` (errors only), `essential` (errors and warnings) or `all` (default). Without `level` it is only read; with `level` it is set for the file and stored in `.ferris-idea/highlighting.json`, which the window reads. Returns the path, the level, what it shows and whether the file was written. The analysis itself is not affected: `file_diagnostics` and `inspect_code` still report everything."
    )]
    pub(crate) async fn highlighting_level(
        &self,
        Parameters(args): Parameters<HighlightingLevelArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::highlighting::{HighlightLevel, LEVELS_FILE, level, set_level};
        let file = self.resolve(&args.path)?;
        if !file.is_file() {
            return Err(McpError::invalid_params(
                format!("{} is not a file", args.path),
                None,
            ));
        }
        let root = self.workspace.root().to_path_buf();
        let rel = Path::new(&args.path);
        let written = match args.level.as_deref() {
            Some(name) => {
                let new = HighlightLevel::parse(name).ok_or_else(|| {
                    McpError::invalid_params(
                        format!("unknown level `{name}`: use none, syntax, essential or all"),
                        None,
                    )
                })?;
                self.require(ferris_idea_core::Grant::Write).await?;
                set_level(&root, rel, new)
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                true
            }
            None => false,
        };
        let now = level(&root, rel);
        json_result(serde_json::json!({
            "path": args.path,
            "level": now.as_str(),
            "shows": now.shows(),
            "file": LEVELS_FILE,
            "written": written,
        }))
    }

    #[tool(
        description = "The editor preview of a problem as the Problems tool window shows it: the lines around a 0-based line of a workspace file (`radius` lines above and below, default 5), read as the window shows an open file. Returns the first line's 0-based number, the problem's line and column, and each line with its 0-based number and text."
    )]
    pub(crate) async fn problem_preview(
        &self,
        Parameters(args): Parameters<ProblemPreviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let path = self.resolve(&args.path)?;
        let text = match self.documents.get(&path) {
            Some(doc) => doc.text.to_string(),
            None => std::fs::read_to_string(&path)
                .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?,
        };
        let line_count = text.split('\n').count();
        if args.line >= line_count {
            return Err(McpError::invalid_params(
                format!(
                    "{} has {line_count} lines; line {} is past its end",
                    args.path, args.line
                ),
                None,
            ));
        }
        let radius = args.radius.unwrap_or(5).min(50);
        let (first, lines) =
            ferris_idea_languages::inspections::preview_lines(&text, args.line, radius);
        let lines: Vec<serde_json::Value> = lines
            .into_iter()
            .enumerate()
            .map(|(i, l)| serde_json::json!({"line": first + i, "text": l}))
            .collect();
        json_result(serde_json::json!({
            "path": args.path,
            "first_line": first,
            "problem_line": args.line,
            "column": args.column.unwrap_or(0),
            "lines": lines,
        }))
    }

    #[tool(
        description = "The project-wide reference index of Java and Kotlin declarations and the uses of every name in Java, Kotlin and class-naming text files; refreshed incrementally and cached. Always returns statistics. With `name`: that simple name's declarations (path, 0-based line and column, kind, enclosing type) and the files using it with counts. With `unused`: the unused declarations (entry points, annotated members and overrides excluded; suppressions and profile apply), optionally limited by `path`, placed as `inspect_code` places findings. Text files: Gradle, XML, properties, YAML, META-INF/services and similar."
    )]
    pub(crate) async fn reference_index(
        &self,
        Parameters(args): Parameters<ReferenceIndexArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        // The own sources and merely ignored files (SPEC-0316 v2 behaviour 7).
        let all = ferris_idea_languages::reference_index::project_files(&root);
        let mut out = ferris_idea_languages::reference_index::with_project_index(
            &root,
            &all,
            |index, stats| {
                let mut out = serde_json::json!({ "stats": stats });
                if let Some(name) = args.name.as_deref() {
                    let declarations: Vec<serde_json::Value> = index
                        .declarations_of(name)
                        .into_iter()
                        .map(|(p, d)| {
                            serde_json::json!({
                                "path": p,
                                "line": d.line,
                                "column": d.column,
                                "kind": d.kind,
                                "container": d.container,
                            })
                        })
                        .collect();
                    let uses: Vec<serde_json::Value> = index
                        .uses_of(name)
                        .into_iter()
                        .map(|(p, n)| serde_json::json!({"path": p, "count": n}))
                        .collect();
                    out["name"] = serde_json::json!({
                        "name": name,
                        "declarations": declarations,
                        "uses": uses,
                    });
                }
                out
            },
        );
        if args.unused {
            // Unused declarations are listed for the project's own files, or for a place named
            // on purpose, as `inspect_code` chooses them (SPEC-0098 v8 behaviour 16).
            let path = args.path.as_deref().filter(|p| !p.is_empty());
            if let Some(path) = path {
                self.resolve(path)?;
            }
            let scope =
                ferris_idea_languages::inspections::inspection_files(&root, path.map(Path::new))
                    .files;
            // Java's and Kotlin's (SPEC-0316 v4 behaviour 9), each file with its language's id.
            let mut unused = Vec::new();
            for (ext, id) in [
                (
                    "java",
                    ferris_idea_languages::reference_index::UNUSED_DECLARATION,
                ),
                (
                    "kt",
                    ferris_idea_languages::reference_index::KOTLIN_UNUSED_DECLARATION,
                ),
            ] {
                unused.extend(ferris_idea_languages::inspections::inspect_project_only(
                    &root,
                    &scope
                        .iter()
                        .filter(|f| f.extension().is_some_and(|e| e == ext))
                        .cloned()
                        .collect::<Vec<_>>(),
                    Some(id),
                ));
            }
            out["unused"] = serde_json::to_value(unused)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        json_result(out)
    }

    #[tool(
        description = "Apply the quick fix of one finding of Ferris IDEA's own inspections (`inspect_code` names it), by file, 0-based line and column and inspection id; `all` fixes every finding of that inspection in the file, overlaps skipped. With several fixes at a place `title` picks one, else the first. Grammar findings also offer `Ignore '<text>'`, `Disable rule '<name>'` and `Apply all writing suggestions in file`; a key missing in its resource bundle offers `Add missing translation to <locales>`. Dry run by default: returns title, count, edits and new text; dry_run=false writes, refusing if the file changed."
    )]
    pub(crate) async fn fix_inspection(
        &self,
        Parameters(args): Parameters<FixInspectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        self.load_grammar_scope();
        let (title, edits, count) = if args.all {
            // A duplicate property key is removed place by place (SPEC-0155 v2 behaviour 6).
            if !ferris_idea_languages::inspections::fix_all_applies(&args.id) {
                // A missing bundle key is added key by key (SPEC-0163 v3 behaviour 3).
                let why = if args.id == "properties.missing-in-bundle" {
                    "add one key at a time with its line and column"
                } else {
                    "remove one place at a time, the one to keep is your choice"
                };
                return Err(McpError::invalid_params(
                    format!("`{}` has no fix for the whole file: {why}", args.id),
                    None,
                ));
            }
            // SPEC-0125 v2 behaviour 8: every fix of the inspection in the file.
            let edits = ferris_idea_languages::inspections::fix_all(&file, &text, &args.id);
            if edits.is_empty() {
                return Err(McpError::invalid_params(
                    format!("no `{}` finding with a quick fix in {}", args.id, args.path),
                    None,
                ));
            }
            let name = match ferris_idea_languages::inspections::known_id(&args.id) {
                Some(id) => ferris_idea_languages::inspections::name_of(id),
                None => args.id.as_str(),
            };
            let title = format!("Fix all '{name}' problems in file");
            let count = edits.len();
            (title, edits, count)
        } else {
            let (Some(line), Some(column)) = (args.line, args.column) else {
                return Err(McpError::invalid_params(
                    "line and column are needed unless all=true",
                    None,
                ));
            };
            let fix = fix_at(
                &file,
                &args.path,
                &text,
                line,
                column,
                &args.id,
                args.title.as_deref(),
            )?;
            // A fix that keeps something in the project (SPEC-0155 v3 behaviour 10).
            if let Some(keep) = fix.keep.clone() {
                return self
                    .keep_finding(&file, &fix.title, keep, args.dry_run)
                    .await;
            }
            // A key added to the other files of the bundle (SPEC-0163 v3 behaviour 3).
            if let Some(key) = fix.bundle_key.as_deref() {
                return self
                    .add_missing_bundle_key(&file, &fix.title, key, args.dry_run)
                    .await;
            }
            // A fix that runs an action (SPEC-0098 v9 behaviour 17): Optimize Imports.
            if fix.action == Some("OptimizeImports") {
                return self
                    .optimize_imports(Parameters(JvmFileArgs {
                        path: args.path.clone(),
                        dry_run: args.dry_run,
                    }))
                    .await;
            }
            // "Apply all writing suggestions in file" counts each finding it fixes.
            let count = if fix.title == ferris_idea_languages::inspections::APPLY_ALL_WRITING {
                fix.edits.len()
            } else {
                1
            };
            (fix.title, fix.edits, count)
        };
        let new_text = ferris_idea_languages::jvm::apply(&text, &edits);
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({
            "applied": applied,
            "fix": title,
            "fixes": count,
            "edits": edits,
            "text": new_text,
        }))
    }

    #[tool(
        description = "Suppress one finding of Ferris IDEA's Java or Kotlin inspections, identified by file, 0-based line and column and inspection id from `inspect_code`. Java adds a `//noinspection` comment or `@SuppressWarnings` on the method or class; Kotlin adds `@Suppress` on the declaration or class, or `@file:Suppress`. Dry run unless `dry_run` false, which writes the file and refuses if it changed meanwhile."
    )]
    pub(crate) async fn suppress_inspection(
        &self,
        Parameters(args): Parameters<SuppressInspectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::inspections::SuppressScope;
        let (_, file) = self.source(&args.path)?;
        // Java, and Kotlin since SPEC-0098 v13 behaviour 28.
        let kotlin = file.extension().is_some_and(|e| e == "kt");
        if file.extension().is_none_or(|e| e != "java") && !kotlin {
            return Err(McpError::invalid_params(
                "suppression is available for Java and Kotlin files only",
                None,
            ));
        }
        if kotlin != args.id.starts_with("kotlin.") {
            return Err(McpError::invalid_params(
                format!("`{}` is not an inspection of this file's language", args.id),
                None,
            ));
        }
        let scope_name = args.scope.as_deref().unwrap_or("statement");
        // `all`: every inspection for the class (SPEC-0125 v3 behaviour 8).
        let all = scope_name.eq_ignore_ascii_case("all");
        // `file` and `declaration` are Kotlin's; Java has `statement`, `method`, `class`, `all`.
        let parsed = SuppressScope::parse(scope_name).filter(|s| {
            kotlin || (*s != SuppressScope::File && !scope_name.eq_ignore_ascii_case("declaration"))
        });
        let scope = match parsed {
            Some(s) => s,
            None if all && !kotlin => SuppressScope::Class,
            None => {
                let choices = if kotlin {
                    "declaration, class or file"
                } else {
                    "statement, method, class or all"
                };
                return Err(McpError::invalid_params(
                    format!("unknown scope `{scope_name}`: use {choices}"),
                    None,
                ));
            }
        };
        let text = self.read_document(&file)?;
        // The global unused declarations are no findings of the file alone (SPEC-0316): they are
        // placed by line and column.
        let global = [
            ferris_idea_languages::reference_index::UNUSED_DECLARATION,
            ferris_idea_languages::reference_index::KOTLIN_UNUSED_DECLARATION,
        ]
        .contains(&args.id.as_str());
        let start = match finding_at(&file, &args.path, &text, args.line, args.column, &args.id) {
            Ok(f) => f.start,
            Err(_) if global => byte_at(&text, args.line, args.column).ok_or_else(|| {
                McpError::invalid_params(
                    format!("no place {}:{} in {}", args.line, args.column, args.path),
                    None,
                )
            })?,
            Err(e) => return Err(e),
        };
        let suppressed = if all { "ALL" } else { args.id.as_str() };
        let edits = ferris_idea_languages::inspections::suppress(&text, start, suppressed, scope)
            .ok_or_else(|| {
            McpError::invalid_params(
                format!(
                    "`{}` cannot be suppressed for the {scope_name} here",
                    args.id
                ),
                None,
            )
        })?;
        let new_text = ferris_idea_languages::jvm::apply(&text, &edits);
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, &new_text).await?;
        }
        json_result(serde_json::json!({
            "applied": applied,
            "scope": scope_name,
            "edits": edits,
            "text": new_text,
        }))
    }

    #[tool(
        description = "The project's inspection profile, stored as the reference stores it in `.idea/inspectionProfiles/Project_Default.xml`: lists every Ferris IDEA inspection. With `id` only that inspection; with `id` and `enabled` and/or `severity` (`error`, `warning`, `weak`) it changes the profile and writes the file; `reset=true` with `id` returns the inspection to its default. Changes apply to `inspect_code`, `fix_inspection` and the editor. Fields: with id, short name, name, language, default level, whether it is enabled, its current level, whether it differs from the default, and its description."
    )]
    pub(crate) async fn inspection_profile(
        &self,
        Parameters(args): Parameters<InspectionProfileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::inspection_profile as profile;
        use ferris_idea_languages::inspections::{Level, catalogue, description};
        let root = self.workspace.root().to_path_buf();
        let mut current = profile::load(&root).map_err(|e| {
            McpError::invalid_params(format!("{}: {e}", profile::PROFILE_FILE), None)
        })?;
        let all = catalogue();
        let info = match args.id.as_deref() {
            Some(id) => Some(all.iter().find(|i| i.id == id).ok_or_else(|| {
                McpError::invalid_params(format!("unknown inspection `{id}`"), None)
            })?),
            None => None,
        };
        let severity = match args.severity.as_deref() {
            Some(s) => Some(Level::parse(s).ok_or_else(|| {
                McpError::invalid_params(
                    format!("unknown severity `{s}`: use error, warning, weak or info"),
                    None,
                )
            })?),
            None => None,
        };
        let change = args.reset || args.enabled.is_some() || severity.is_some();
        if change {
            let Some(info) = info else {
                return Err(McpError::invalid_params(
                    "changing the profile needs an `id`",
                    None,
                ));
            };
            self.require(ferris_idea_core::Grant::Write).await?;
            if args.reset {
                current.reset(info.id);
            }
            if args.enabled.is_some() || severity.is_some() {
                current.set(info.id, args.enabled, severity);
            }
            profile::save(&root, &current)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        let entry = |i: &ferris_idea_languages::inspections::InspectionInfo| {
            let (enabled, level) = current.state(i.id);
            serde_json::json!({
                "id": i.id,
                "short_name": i.short_name,
                "name": i.name,
                "language": i.language,
                "default_level": i.level,
                "enabled": enabled,
                "level": level,
                "changed": current.is_changed(i.id),
                "description": description(i.id),
            })
        };
        let inspections: Vec<serde_json::Value> = match info {
            Some(i) => vec![entry(i)],
            None => all.iter().map(entry).collect(),
        };
        json_result(serde_json::json!({
            "profile": profile::PROFILE_NAME,
            "file": profile::PROFILE_FILE,
            "exists": root.join(profile::PROFILE_FILE).exists(),
            "written": change,
            "inspections": inspections,
        }))
    }

    #[tool(
        description = "Write or update the copyright notice at the top of workspace files from the project's profile, replacing `$today.year`, `$file.fileName`, `$project.name`, `$username`. Written as the language's comment after any shebang or declaration line, or in place of a leading comment holding the keyword. `scope`: `file`, `folder` or `project`. Dry run by default; dry_run=false needs the `write` right and is refused if a file changed meanwhile. Profile: `.ferris-idea/copyright.txt` or `.idea/copyright/`."
    )]
    pub(crate) async fn update_copyright(
        &self,
        Parameters(args): Parameters<UpdateCopyrightArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::copyright;
        let root = self.workspace.root().to_path_buf();
        let profile = copyright::load_profile(&root).ok_or_else(|| {
            McpError::invalid_params(
                "no copyright profile: add .ferris-idea/copyright.txt or .idea/copyright/",
                None,
            )
        })?;
        let year = args.year.unwrap_or_else(copyright::current_year);
        let dry_run = args.dry_run.unwrap_or(true);
        let scope = args.scope.as_deref().unwrap_or("file");
        if scope != "file" {
            // A folder or the whole project (SPEC-0155 v5 behaviour 11).
            let below = match (scope, args.path.as_deref()) {
                ("project", _) => None,
                ("folder", Some(path)) => {
                    let (_, dir) = self.source(path)?;
                    if !dir.is_dir() {
                        return Err(McpError::invalid_params(
                            format!("{path} is not a folder"),
                            None,
                        ));
                    }
                    Some(dir)
                }
                ("folder", None) => {
                    return Err(McpError::invalid_params(
                        "scope `folder` needs `path`, the folder",
                        None,
                    ));
                }
                (other, _) => {
                    return Err(McpError::invalid_params(
                        format!("unknown scope `{other}`: `file`, `folder` or `project`"),
                        None,
                    ));
                }
            };
            let (canonical, _) = self.source(".")?;
            let mut writes: Vec<(PathBuf, String, String)> = Vec::new();
            let mut unchanged = 0usize;
            for rel in copyright::scope_files(&canonical, below.as_deref()) {
                let file = canonical.join(&rel);
                let Ok(text) = self.read_document(&file) else {
                    unchanged += 1;
                    continue;
                };
                let values = copyright::values(&root, &file, year);
                match copyright::update(&file, &text, &profile, &values) {
                    Some(new) => writes.push((file, text, new)),
                    None => unchanged += 1,
                }
            }
            let applied = !dry_run && !writes.is_empty();
            if applied {
                self.require(ferris_idea_core::Grant::Write).await?;
                self.write_documents(&writes, Some("Update Copyright"))
                    .await?;
            }
            let files: Vec<String> = writes.iter().map(|(f, ..)| self.shown_path(f)).collect();
            return json_result(serde_json::json!({
                "scope": scope,
                "changed": !files.is_empty(),
                "applied": applied,
                "files": files,
                "unchanged": unchanged,
                "notice": profile.render(&copyright::values(&root, &root, year)),
            }));
        }
        let path = args
            .path
            .as_deref()
            .ok_or_else(|| McpError::invalid_params("scope `file` needs `path`, the file", None))?;
        let (_, file) = self.source(path)?;
        let text = self.read_document(&file)?;
        let values = copyright::values(&root, &file, year);
        let new_text = copyright::update(&file, &text, &profile, &values);
        let applied = !dry_run && new_text.is_some();
        if let (true, Some(new)) = (applied, &new_text) {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.write_document(&file, &text, new).await?;
        }
        json_result(serde_json::json!({
            "changed": new_text.is_some(),
            "applied": applied,
            "notice": profile.render(&values),
            "text": new_text.unwrap_or(text),
        }))
    }
}
