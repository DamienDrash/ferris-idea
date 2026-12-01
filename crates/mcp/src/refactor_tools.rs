//! The code action and refactoring tools of the MCP server: code and context actions, undo, redo
//! and rename. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = refactor_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Quick fixes and refactorings the file's language server offers at a position or selection: title, kind, preferred and the problems each fixes. Only applicable actions are listed unless `applicable_only` false, which appends the rest with the reason in `disabled` (apply_code_action refuses those). `refactoring` finds only that refactoring as its shortcut does: the places it can act on, or the editor's message when there is none. In Python, Ferris IDEA's own Extract variable/method/constant and Inline variable work without a language server. In Java, inline on a method lists the IntelliJ-style variants (all usages, keep or remove the method, this usage only). Apply with apply_code_action."
    )]
    pub(crate) async fn code_actions(
        &self,
        Parameters(args): Parameters<CodeActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        if let Some(name) = args.refactoring.as_deref() {
            use ferris_idea_languages::actions::{Refactoring, refactoring_targets};
            let refactoring = Refactoring::of_name(name).ok_or_else(|| {
                McpError::invalid_params(
                    format!("unknown refactoring {name:?}; use extract_variable, extract_constant, extract_field, extract_method, introduce_parameter, inline or any"),
                    None,
                )
            })?;
            let range = args.range();
            let targets =
                refactoring_targets(&root, &file, None, &range, refactoring, INSIGHT_WAIT)
                    .await
                    .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            let message = targets.is_empty().then(|| {
                // Ferris IDEA's own Python refactorings say themselves what they refuse (SPEC-0330).
                if let Some(own) =
                    ferris_idea_languages::actions::own_refusal(&file, None, &range, refactoring)
                {
                    return own;
                }
                let server = ferris_idea_languages::LanguageId::detect(&file)
                    .and_then(|l| ferris_idea_languages::servers::resolve_for(l, &root).ok())
                    .map(|s| s.candidate.program.to_owned())
                    .unwrap_or_else(|| "The language server".into());
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let selected = ferris_idea_languages::actions::text_of(&text, &range);
                refactoring
                    .none_message(&server, (!selected.is_empty()).then_some(selected.as_str()))
            });
            return json_result(serde_json::json!({ "targets": targets, "message": message }));
        }
        let actions =
            ferris_idea_languages::actions::code_actions(&root, &file, &args.range(), INSIGHT_WAIT)
                .await
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(ferris_idea_languages::actions::applicable_first(
            actions,
            args.applicable_only.unwrap_or(true),
        ))
    }

    #[tool(
        description = "Apply a quick fix or refactoring offered by code_actions, chosen by title. dry_run defaults to true and returns the edits per file; dry_run=false writes the files, refusing if any changed since. After an extract variable, constant or method, new_name gives the name the server chose (or, for the own Python extractions of SPEC-0330, the suggested name) and its line and character in the changed file (pass it to rename_symbol); otherwise null. In Java files the constant of an extract constant is already named after its place (the parameter the value is passed to, the variable or field it initialises, the method that returns it), so new_name is that name."
    )]
    pub(crate) async fn apply_code_action(
        &self,
        Parameters(args): Parameters<CodeActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let title = args
            .title
            .as_deref()
            .ok_or_else(|| McpError::invalid_params("title is required", None))?;
        // Against the shown texts of the file and the other unsaved files (SPEC-0220 v4
        // behaviour 13).
        let seen = self.shown_texts(&file);
        let shown = Self::text_in(&seen, &file);
        let mut files = Self::planned(
            &seen,
            ferris_idea_languages::actions::plan_code_action_in(
                &root,
                &file,
                shown.as_deref(),
                &args.range(),
                title,
                INSIGHT_WAIT,
            ),
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // The name an extraction introduced, for rename_symbol (SPEC-0095 v3 behaviour 9).
        let introduced = ferris_idea_languages::actions::introduces_name(title)
            .then(|| {
                let same = |p: &std::path::Path| {
                    p == file || p.canonicalize().ok() == file.canonicalize().ok()
                };
                let edits = &files.iter().find(|f| same(&f.path))?.edits;
                let before = match &shown {
                    Some(text) => text.clone(),
                    None => std::fs::read_to_string(&file).ok()?,
                };
                let after = ferris_idea_languages::rename::apply_edits(&before, edits).ok()?;
                let name = ferris_idea_languages::actions::introduced_name(&before, &after)?;
                let fresh = !ferris_idea_languages::actions::has_word(&before, &name.name);
                Some((name, fresh))
            })
            .flatten();
        let applied = !args.dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.apply_refactoring(&root, title, &files, &seen).await?;
            *self.introduced_name.lock().expect("introduced name") = introduced
                .as_ref()
                .filter(|(_, fresh)| *fresh)
                .map(|(n, _)| (file.clone(), n.name.clone()));
        }
        let new_name = introduced.map(|(n, _)| n);
        for f in &mut files {
            if let Ok(rel) = f.path.strip_prefix(&root) {
                f.path = rel.to_path_buf();
            }
        }
        json_result(serde_json::json!({"applied": applied, "files": files, "new_name": new_name}))
    }

    #[tool(
        description = "The ⌥↩ context actions at a caret position as the editor lists them: `run` (Run, Debug, Profile at a run-marker line with their configurations), `own` (Ferris IDEA's quick fixes, with fix-all options), `actions` (the language server's actions on the saved file, with options), `hidden` (intentions the user turned off) and `server_error`. Lines and characters 0-based. Read-only."
    )]
    pub(crate) async fn context_actions(
        &self,
        Parameters(args): Parameters<ContextActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::context_actions::{intention_options, is_intention};
        let (root, file) = self.source(&args.path)?;
        let text = self.read_document(&file)?;
        let run = self.context_run_entries(&root, &file, &text, args.line as usize)?;
        let own = Self::context_own(&file, &text, args.line, args.character);
        let disabled = self.intention_settings();
        let range = ferris_idea_languages::insight::Range {
            start_line: args.line,
            start_character: args.character,
            end_line: args.line,
            end_character: args.character,
        };
        let (actions, server_error) =
            match ferris_idea_languages::actions::code_actions(&root, &file, &range, INSIGHT_WAIT)
                .await
            {
                Ok(a) => (
                    ferris_idea_languages::actions::applicable_first(a, true),
                    None,
                ),
                Err(e) => (Vec::new(), Some(e.to_string())),
            };
        let (hidden, shown): (Vec<_>, Vec<_>) = actions
            .into_iter()
            .partition(|a| is_intention(a) && disabled.is_disabled(&a.title));
        let actions: Vec<serde_json::Value> = shown
            .iter()
            .map(|a| {
                let mut v = serde_json::to_value(a).unwrap_or_default();
                v["options"] = serde_json::json!(intention_options(a));
                v
            })
            .collect();
        let own: Vec<serde_json::Value> = own
            .iter()
            .map(|(id, fix, options)| {
                serde_json::json!({"title": fix.title, "inspection": id, "options": options})
            })
            .collect();
        let hidden: Vec<&str> = hidden.iter().map(|a| a.title.as_str()).collect();
        json_result(serde_json::json!({
            "run": run,
            "own": own,
            "actions": actions,
            "hidden": hidden,
            "server_error": server_error,
        }))
    }

    #[tool(
        description = "Apply a row of context_actions by title, or an option of its submenu. Dry run by default: returns the configuration a run row starts, or for a fix a per-file `preview` of changed lines. dry_run=false: `Run '…'` and `Profile '…'` run once (need `run` and a trusted project); `Debug '…'` is refused, use debug_start; own fixes, `Fix all…` and language-server actions write the file (`write`). `Disable '<title>'`/`Enable '<title>'` change the user's disabled intentions (`settings`); `Edit intention settings` returns that list."
    )]
    pub(crate) async fn apply_context_action(
        &self,
        Parameters(args): Parameters<ContextActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::context_actions::{
            IntentionOption, RunMode, byte_hunks, preview_files,
        };
        let (root, file) = self.source(&args.path)?;
        let title = args
            .title
            .clone()
            .ok_or_else(|| McpError::invalid_params("title is required", None))?;
        let dry_run = args.dry_run.unwrap_or(true);
        let text = self.read_document(&file)?;
        // A run row (behaviour 14).
        let run = self.context_run_entries(&root, &file, &text, args.line as usize)?;
        if let Some(entry) = run.into_iter().find(|e| e.title == title) {
            if dry_run {
                return json_result(serde_json::json!({"applied": false, "run": entry}));
            }
            if entry.mode == RunMode::Debug {
                return Err(McpError::invalid_params(
                    format!(
                        "a debug row is not started here: start `{}` with debug_start (its command is {:?})",
                        entry.config.name, entry.config.command
                    ),
                    None,
                ));
            }
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
            let config = entry.config.clone();
            let run_root = root.clone();
            let outcome = tokio::task::spawn_blocking(move || {
                if entry.mode == RunMode::Profile {
                    let name = config.name.clone();
                    let configs = ferris_idea_core::RunConfigs {
                        configs: vec![config],
                        problems: Vec::new(),
                    };
                    ferris_idea_profiler::profile_config_kind(
                        &run_root,
                        &configs,
                        &name,
                        ferris_idea_profiler::Kind::Cpu,
                    )
                    .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string()))
                } else {
                    serde_json::to_value(ferris_idea_core::run_one(&run_root, &config))
                        .map_err(|e| e.to_string())
                }
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(serde_json::json!({"applied": true, "outcome": outcome}));
        }
        // An intention's option (behaviour 15).
        if let Some(option) = args.option.as_deref()
            && let Some(chosen) = IntentionOption::of_label(&title, option)
        {
            let mut settings = self.intention_settings();
            if chosen == IntentionOption::Settings {
                return json_result(
                    serde_json::json!({"applied": false, "disabled": settings.disabled}),
                );
            }
            let changed = settings.set_enabled(&title, chosen == IntentionOption::Enable);
            if !dry_run {
                self.require(ferris_idea_core::Grant::Settings).await?;
                let file = self
                    .ide_settings_file
                    .clone()
                    .ok_or_else(|| McpError::internal_error("no settings folder", None))?;
                let mut all = ferris_idea_core::load_ide_settings(&file);
                all.intentions = settings.clone();
                ferris_idea_core::save_ide_settings(&file, &all)
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            }
            return json_result(serde_json::json!({
                "applied": !dry_run,
                "changed": changed,
                "disabled": settings.disabled,
            }));
        }
        // An own fix, or every finding of its kind in the file.
        let own = Self::context_own(&file, &text, args.line, args.character);
        if let Some((id, fix, options)) = own.into_iter().find(|(_, f, _)| f.title == title) {
            let edits = match args.option.as_deref() {
                None => fix.edits,
                Some(o) if options.iter().any(|l| l == o) => {
                    ferris_idea_languages::inspections::fix_all(&file, &text, id)
                }
                Some(o) => {
                    return Err(McpError::invalid_params(
                        format!("`{title}` has no option {o:?}; its options are {options:?}"),
                        None,
                    ));
                }
            };
            let new_text = ferris_idea_languages::jvm::apply(&text, &edits);
            let preview = [serde_json::json!({
                "path": args.path,
                "hunks": byte_hunks(&text, &edits),
            })];
            if !dry_run {
                self.require(ferris_idea_core::Grant::Write).await?;
                self.write_document(&file, &text, &new_text).await?;
            }
            return json_result(serde_json::json!({"applied": !dry_run, "preview": preview}));
        }
        if args.option.is_some() {
            return Err(McpError::invalid_params(
                format!("no option {:?} for `{title}` here", args.option),
                None,
            ));
        }
        // The language server's action, as apply_code_action.
        let code_args = || CodeActionArgs {
            path: args.path.clone(),
            start_line: args.line,
            start_character: args.character,
            end_line: None,
            end_character: None,
            title: Some(title.clone()),
            refactoring: None,
            dry_run: Some(dry_run),
            applicable_only: None,
        };
        if !dry_run {
            return self.apply_code_action(Parameters(code_args())).await;
        }
        let seen = self.shown_texts(&file);
        let shown = Self::text_in(&seen, &file);
        let files = Self::planned(
            &seen,
            ferris_idea_languages::actions::plan_code_action_in(
                &root,
                &file,
                shown.as_deref(),
                &code_args().range(),
                &title,
                INSIGHT_WAIT,
            ),
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let preview = preview_files(&files, &root, |p| {
            Self::text_in(&seen, p).or_else(|| std::fs::read_to_string(p).ok())
        });
        json_result(serde_json::json!({"applied": false, "preview": preview}))
    }

    #[tool(
        description = "Undo the newest refactoring applied through this server with rename_symbol or apply_code_action (dry_run=false), in all files it changed at once. Refuses, changing nothing, when one of those files changed since, and names it. Returns the refactoring's name and files; redo_refactoring applies it again."
    )]
    pub(crate) async fn undo_refactoring(&self) -> Result<CallToolResult, McpError> {
        let (name, files) = self.undo_or_redo_refactoring(false).await?;
        json_result(serde_json::json!({"undone": name, "files": files}))
    }

    #[tool(
        description = "Redo the refactoring undo_refactoring took back last, in all files it changed at once, as ⇧⌘Z does in an editor. Refuses, changing nothing, when one of those files changed since the undo, and names it; a refactoring applied after the undo ends redo. Every file is recorded in the local history under \"Redo <name>\". Returns the refactoring's name and files."
    )]
    pub(crate) async fn redo_refactoring(&self) -> Result<CallToolResult, McpError> {
        let (name, files) = self.undo_or_redo_refactoring(true).await?;
        json_result(serde_json::json!({"redone": name, "files": files}))
    }

    #[tool(
        description = "Rename the symbol at a position of a workspace file in all its usages, through the file's language server. Optional renames in comments, strings and text files are listed as numbered `occurrences` (`exclude` skips some). Usages outside the project's own sources (virtual environments, dependencies, build output, ignored files) are listed as numbered `outside_project` and changed only via `include_outside`. Dry run by default: returns edits per file; dry_run=false writes, refusing if any file changed. A Java type renamed in its own file renames the file (`renamed_files`; undo with undo_refactoring). CSS classes and ids are renamed by Ferris IDEA itself across stylesheets and HTML."
    )]
    pub(crate) async fn rename_symbol(
        &self,
        Parameters(args): Parameters<RenameSymbolArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::rename;
        let (root, file) = self.source(&args.path)?;
        // Against the shown texts of the file and the other unsaved files (SPEC-0220 v4
        // behaviour 13).
        let mut seen = self.shown_texts(&file);
        let shown = Self::text_in(&seen, &file);
        let mut plan = Self::planned(
            &seen,
            rename::plan_rename_in(
                &root,
                &file,
                shown.as_deref(),
                args.line,
                args.character,
                &args.new_name,
                INSIGHT_WAIT,
            ),
        )
        .await
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let introduced = self
            .introduced_name
            .lock()
            .expect("introduced name")
            .clone()
            .filter(|(p, name)| *p == file && *name == plan.old_name);
        if introduced.is_some()
            && let Ok(text) = self.read_document(&file)
        {
            ferris_idea_languages::actions::complete_introduced_rename(&mut plan, &file, &text);
        }
        // Usages outside the project's own sources are not part of the rename unless asked for
        // (SPEC-0148 v3 behaviour 7, OBS-0034 L14).
        let mut outside =
            ferris_idea_languages::rename_text::split_outside(&root, &mut plan, &file);
        let include_outside = args.include_outside.unwrap_or_default();
        if let Some(i) = include_outside.iter().find(|i| **i >= outside.len()) {
            return Err(McpError::invalid_params(
                format!(
                    "include_outside: no entry {i} in outside_project ({} entries)",
                    outside.len()
                ),
                None,
            ));
        }
        let options = ferris_idea_languages::rename_text::TextOptions {
            comments_and_strings: args.search_comments_and_strings.unwrap_or(false),
            text_files: args.search_text_occurrences.unwrap_or(false),
        };
        // In the shown text of open files, as the server got it (SPEC-0220 v4 behaviour 13).
        let mut occurrences =
            ferris_idea_languages::rename_text::find_occurrences(&root, &plan, options, &|p| {
                Self::text_in(&seen, p).or_else(|| self.editor_text(p))
            });
        let exclude = args.exclude.unwrap_or_default();
        let chosen: Vec<_> = occurrences
            .iter()
            .enumerate()
            .filter(|(i, _)| !exclude.contains(i))
            .map(|(_, o)| o.clone())
            .collect();
        // A Java type takes its file along (SPEC-0148 v2 behaviour 6, D29).
        let moves = ferris_idea_languages::rename::java_type_files(&plan, |p| {
            std::fs::read_to_string(p).ok()
        });
        let applied = if args.dry_run.unwrap_or(true) {
            false
        } else {
            self.require(ferris_idea_core::Grant::Write).await?;
            let mut all = plan.clone();
            let wanted: Vec<_> = outside
                .iter()
                .enumerate()
                .filter(|(i, _)| include_outside.contains(i))
                .map(|(_, f)| f.clone())
                .collect();
            ferris_idea_languages::rename_text::merge_outside(&mut all, &wanted);
            ferris_idea_languages::rename_text::merge(&mut all, &chosen);
            let name = format!("Rename {} to {}", all.old_name, all.new_name);
            // The edits refer to the shown texts; so do text occurrences in open files the
            // server did not change (SPEC-0220 v4 behaviour 13).
            let key = ferris_idea_editor::documents::DocumentRegistry::key;
            for o in &chosen {
                let by_server = plan.files.iter().any(|f| key(&f.path) == key(&o.path));
                if !by_server
                    && !seen.iter().any(|(p, _)| key(p) == key(&o.path))
                    && let Some(text) = self.editor_text(&o.path)
                {
                    seen.push((o.path.clone(), text));
                }
            }
            self.apply_refactoring_moving(&root, &name, &all.files, &moves, &seen)
                .await?;
            *self.introduced_name.lock().expect("introduced name") = None;
            true
        };
        let canonical_root = root.canonicalize().unwrap_or(root.clone());
        let shown = |p: &std::path::Path| {
            p.strip_prefix(&root)
                .or_else(|_| p.strip_prefix(&canonical_root))
                .unwrap_or(p)
                .display()
                .to_string()
        };
        let renamed_files: Vec<_> = moves
            .iter()
            .map(|(from, to)| serde_json::json!({"from": shown(from), "to": shown(to)}))
            .collect();
        // Workspace-relative paths in the answer.
        let canonical = root.canonicalize().unwrap_or(root.clone());
        let rel = |p: &mut std::path::PathBuf| {
            if let Ok(r) = p
                .strip_prefix(&root)
                .or_else(|_| p.strip_prefix(&canonical))
            {
                *p = r.to_path_buf();
            }
        };
        for f in &mut plan.files {
            rel(&mut f.path);
        }
        for o in &mut occurrences {
            rel(&mut o.path);
        }
        for f in &mut outside {
            rel(&mut f.path);
        }
        let outside_project: Vec<_> = outside
            .iter()
            .enumerate()
            .map(|(i, f)| {
                serde_json::json!({
                    "index": i, "path": f.path, "why": f.why, "reason": f.reason,
                    "edits": f.edits, "included": include_outside.contains(&i),
                })
            })
            .collect();
        let listed: Vec<_> = occurrences
            .iter()
            .enumerate()
            .map(|(i, o)| {
                serde_json::json!({
                    "index": i, "path": o.path, "kind": o.kind, "range": o.edit.range,
                    "line_text": o.line_text, "excluded": exclude.contains(&i),
                })
            })
            .collect();
        json_result(serde_json::json!({
            "applied": applied, "plan": plan, "occurrences": listed,
            "outside_project": outside_project, "renamed_files": renamed_files,
        }))
    }
}
