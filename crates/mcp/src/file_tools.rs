//! The file tools of the MCP server: create, rename, delete, copy and move. Moved out of `lib.rs`
//! without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = file_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Create a file or folder in the workspace, as New in the project tree does. Refuses invalid names and never overwrites: an existing file or folder of that name is an error. Typed kinds add their extension; `java` writes a class of the file's name with the package of its folder. `text` gives the file's content in place of the kind's template. dry_run defaults to true and returns the path and the content it would have, creating nothing; dry_run=false creates it (needs the `write` right). Returns the workspace-relative path."
    )]
    pub(crate) async fn create_file(
        &self,
        Parameters(args): Parameters<CreateFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::file_ops::{self, NewKind};
        let kind = match args.kind.as_deref() {
            None => NewKind::File,
            Some(id) => NewKind::from_id(id)
                .ok_or_else(|| McpError::invalid_params(format!("unknown kind `{id}`"), None))?,
        };
        if kind == NewKind::Directory && args.text.is_some() {
            return Err(McpError::invalid_params(
                "a directory has no text; leave `text` out",
                None,
            ));
        }
        let root = self.canonical_root()?;
        let dir = match args.dir.as_str() {
            "" | "." => root.clone(),
            d => self.resolve(d)?,
        };
        let bad = |e: file_ops::FileOpError| McpError::invalid_params(e.to_string(), None);
        // While hybrid mode holds the call, the new file is held, not created (`SPEC-0340` v7
        // behaviour 63): checked as for the dry run.
        let held = !args.dry_run.unwrap_or(true) && change_sets::hybrid::holding();
        if args.dry_run.unwrap_or(true) || held {
            // What `create` checks, without creating anything (SPEC-0006 v56 behaviour 10).
            let name = args.name.trim_end();
            file_ops::validate_name(name, kind).map_err(bad)?;
            if !dir.is_dir() {
                return Err(McpError::invalid_params(
                    format!("{} is not a folder of the workspace", args.dir),
                    None,
                ));
            }
            let name = if kind == NewKind::Directory {
                name.to_owned()
            } else {
                file_ops::with_extension(name, kind)
            };
            let target = dir.join(&name);
            // The folders of the name may run through a link (SPEC-0006 v57 behaviour 5).
            let in_folder = if kind == NewKind::Directory {
                target.as_path()
            } else {
                target.parent().unwrap_or(&dir)
            };
            file_ops::stays_inside(&root, in_folder).map_err(bad)?;
            if target.symlink_metadata().is_ok() {
                return Err(McpError::invalid_params(
                    format!(
                        "{} exists; nothing is overwritten",
                        relative_to(&root, &target)
                    ),
                    None,
                ));
            }
            let text = match (&args.text, kind) {
                (_, NewKind::Directory) => None,
                (Some(t), _) => Some(t.clone()),
                (None, _) => {
                    let parent = target.parent().unwrap_or(&dir);
                    let file = target
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    Some(file_ops::template(&root, parent, &file, kind))
                }
            };
            if held {
                self.require(ferris_idea_core::Grant::Write).await?;
                let Some(text) = text else {
                    return Err(change_sets::hybrid::not_held("a new folder"));
                };
                self.hold_files(vec![(target.clone(), None, Some(text))])
                    .await?;
                return json_result(serde_json::json!({
                    "path": relative_to(&root, &target),
                    "kind": kind.id(),
                    "dry_run": false,
                }));
            }
            return json_result(serde_json::json!({
                "path": relative_to(&root, &target),
                "kind": kind.id(),
                "dry_run": true,
                "text": text,
            }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        let path = file_ops::create(&root, &dir, &args.name, kind).map_err(bad)?;
        if let Some(text) = &args.text {
            // The file was just created empty or from the template; nothing else has it open.
            std::fs::write(&path, text)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        // A session that collects records the new file in its change set (SPEC-0340 v5).
        if kind != NewKind::Directory {
            let text = std::fs::read_to_string(&path).ok();
            self.collect_written(vec![(path.clone(), None, text)]).await;
        }
        json_result(serde_json::json!({
            "path": relative_to(&root, &path),
            "kind": kind.id(),
            "dry_run": false,
        }))
    }

    #[tool(
        description = "Rename a workspace file or folder in place, like Rename… in the project tree: a name, not a path; refuses an existing name and the workspace folder itself. References in code are not updated (use rename_symbol or move_file for that). Returns the new workspace-relative path."
    )]
    pub(crate) async fn rename_file(
        &self,
        Parameters(args): Parameters<RenameFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let root = self.canonical_root()?;
        let from = self.resolve(&args.path)?;
        // Held: the file is held as deleted and its new name as new (`SPEC-0340` v7 behaviour 63).
        if change_sets::hybrid::holding() {
            let text = self.held_plain_text(&from)?;
            ferris_idea_core::file_ops::validate_name(
                &args.new_name,
                ferris_idea_core::file_ops::NewKind::File,
            )
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            let to = from.with_file_name(&args.new_name);
            self.hold_files(vec![
                (from, Some(text.clone()), None),
                (to.clone(), None, Some(text)),
            ])
            .await?;
            return json_result(serde_json::json!({"path": relative_to(&root, &to)}));
        }
        self.refuse_unsaved([from.as_path()])?;
        let text = self.collected_text(&from);
        let to = ferris_idea_core::file_ops::rename(&root, &from, &args.new_name)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        // A session that collects records the rename as a deletion and a new file (SPEC-0340 v5).
        if let Some(text) = text {
            self.collect_written(vec![
                (from, Some(text.clone()), None),
                (to.clone(), None, Some(text)),
            ])
            .await;
        }
        json_result(serde_json::json!({"path": relative_to(&root, &to)}))
    }

    #[tool(
        description = "Delete a workspace file or folder. dry_run defaults to true and only reports what would go: the number of files and folders inside and the question the IDE asks. dry_run=false deletes; every deleted file is first recorded in the Local History, so local_history/restore_local_revision bring it back. The workspace folder itself is refused. `paths` instead of `path` deletes several items: all are checked first, items inside a listed folder count once, the result lists each and one question names the count."
    )]
    pub(crate) async fn delete_file(
        &self,
        Parameters(args): Parameters<DeleteFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::file_ops;
        let root = self.canonical_root()?;
        let dry = args.dry_run.unwrap_or(true);
        if !dry {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        // Held: each plain file is held as deleted (`SPEC-0340` v7 behaviour 63).
        if !dry && change_sets::hybrid::holding() {
            let items =
                several(&args.path, &args.paths)?.unwrap_or_else(|| vec![args.path.clone()]);
            let mut held = Vec::new();
            for item in &items {
                let file = match self.resolve(item) {
                    Ok(file) => file,
                    Err(e) => self.held_new_file(item).ok_or(e)?,
                };
                held.push((file.clone(), Some(self.held_plain_text(&file)?), None));
            }
            self.hold_files(held).await?;
            return json_result(serde_json::json!({ "deleted": false, "held": items }));
        }
        if let Some(items) = several(&args.path, &args.paths)? {
            let paths = items
                .iter()
                .map(|p| self.resolve(p))
                .collect::<Result<Vec<_>, _>>()?;
            let texts: Vec<_> = if dry {
                Vec::new()
            } else {
                paths
                    .iter()
                    .filter_map(|p| Some((p.clone(), self.collected_text(p)?)))
                    .collect()
            };
            let plans = if dry {
                file_ops::delete_plans(&root, &paths)
            } else {
                self.refuse_unsaved(paths.iter().map(|p| p.as_path()))?;
                file_ops::delete_all(&root, &paths)
            }
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            self.collect_deleted(texts).await;
            let listed: Vec<_> = plans
                .iter()
                .map(|p| {
                    serde_json::json!({
                        "path": relative_to(&root, &p.path), "folder": p.dir,
                        "files": p.files, "folders": p.dirs,
                    })
                })
                .collect();
            return json_result(serde_json::json!({
                "deleted": !dry, "items": listed, "question": file_ops::delete_question(&plans),
            }));
        }
        let path = self.resolve(&args.path)?;
        let text = (!dry).then(|| self.collected_text(&path)).flatten();
        let plan = if dry {
            file_ops::delete_plan(&root, &path)
        } else {
            self.refuse_unsaved([path.as_path()])?;
            file_ops::delete(&root, &path)
        }
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        self.collect_deleted(text.map(|t| (path.clone(), t)).into_iter().collect())
            .await;
        json_result(serde_json::json!({
            "deleted": !dry,
            "path": relative_to(&root, &plan.path),
            "folder": plan.dir,
            "files": plan.files,
            "folders": plan.dirs,
            "question": plan.question(),
        }))
    }

    #[tool(
        description = "Copy a workspace file or folder into a workspace folder, as Copy and Paste in the project tree do: folders with everything in them, links as links. Never overwrites: an existing name is an error, and the dry run proposes a free name (`a_copy.txt`). A folder into itself is refused. dry_run defaults to true and reports the target, the number of files and folders and `free_name`; dry_run=false copies and records the new files in the Local History under a label. `paths` instead of `path` copies several items: all are checked first and nothing is written if one fails; each keeps its name or gets a free one; results per item."
    )]
    pub(crate) async fn copy_file(
        &self,
        Parameters(args): Parameters<CopyFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        let mode = ferris_idea_core::file_ops::Transfer::Copy;
        let dry = args.dry_run.unwrap_or(true);
        if let Some(items) = several(&args.path, &args.paths)? {
            no_new_name(args.new_name.as_deref())?;
            return self.transfer_several(&items, &args.target_dir, dry, mode);
        }
        self.transfer_files(
            &args.path,
            &args.target_dir,
            args.new_name.as_deref(),
            dry,
            mode,
        )
    }

    #[tool(
        description = "Move workspace files or folders into another folder and update references: language-server edits (Rust modules, Java packages, TypeScript imports) plus Ferris IDEA's rewriting of relative C/C++ includes and JS/TS imports, also in the moved file. Only project sources change; references elsewhere (`.venv`, dependencies, build output, ignored files) are listed as numbered `outside_project`, changed only via `include_outside`. Folders, or `update_references` false, move plainly like Cut and Paste (never overwriting). `paths` moves several items, all checked first. Dry run unless `dry_run` false. A single moved file is one `undo_refactoring` group."
    )]
    pub(crate) async fn move_file(
        &self,
        Parameters(args): Parameters<MoveFileArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::move_file;
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::Write).await?;
            // The moved files are renamed on the disk, which their editors do not follow yet;
            // the files referring to them change through the buffers (SPEC-0220 v4 behaviour 16).
            let items =
                several(&args.path, &args.paths)?.unwrap_or_else(|| vec![args.path.clone()]);
            let moved = items
                .iter()
                .map(|p| self.resolve(p))
                .collect::<Result<Vec<_>, _>>()?;
            self.refuse_unsaved(moved.iter().map(|p| p.as_path()))?;
        }
        if let Some(items) = several(&args.path, &args.paths)? {
            no_new_name(args.new_name.as_deref())?;
            let dry = args.dry_run.unwrap_or(true);
            let mode = ferris_idea_core::file_ops::Transfer::Move;
            if args.update_references == Some(false) {
                return self.transfer_several(&items, &args.target_dir, dry, mode);
            }
            if args.include_outside.as_ref().is_some_and(|i| !i.is_empty()) {
                return Err(McpError::invalid_params(
                    "include_outside needs a single `path`: the indexes belong to one plan",
                    None,
                ));
            }
            return self.move_several(&items, &args.target_dir, dry).await;
        }
        let (root, file) = self.source(&args.path)?;
        // The target folder, existing or not, stays inside the root, links followed (SPEC-0006
        // v57 behaviour 5).
        Self::target_inside(&root, &args.target_dir)?;
        if file.is_dir() || args.update_references == Some(false) {
            return self.transfer_files(
                &args.path,
                &args.target_dir,
                args.new_name.as_deref(),
                args.dry_run.unwrap_or(true),
                ferris_idea_core::file_ops::Transfer::Move,
            );
        }
        if args.new_name.is_some() {
            return Err(McpError::invalid_params(
                "new_name needs update_references: false (a plain move); use rename_file after a move with reference updates",
                None,
            ));
        }
        // Against the shown texts of the open files with unsaved changes (SPEC-0220 v4
        // behaviour 16).
        let seen = self.shown_texts(&file);
        let mut plan = Self::planned(
            &seen,
            move_file::plan_move(&root, &file, &args.target_dir, INSIGHT_WAIT),
        )
        .await
        .map_err(|e| McpError::invalid_params(e, None))?;
        // Files that are not the project's own change only when asked for by index (SPEC-0114 v3
        // behaviour 8).
        let include_outside = args.include_outside.unwrap_or_default();
        let mut all = plan.clone();
        move_file::include_outside(&mut all, &include_outside)
            .map_err(|e| McpError::invalid_params(e, None))?;
        let applied = if args.dry_run.unwrap_or(true) {
            false
        } else {
            // One group for `undo_refactoring` and `redo_refactoring`: the edits and the move
            // (SPEC-0114 v5 behaviour 10, SPEC-0193 v7 behaviour 12).
            let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).display().to_string();
            let name = format!(
                "Move {} to {}",
                all.from
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                all.to.parent().map(shown).unwrap_or_default()
            );
            let moves = [(all.from.clone(), all.to.clone())];
            self.apply_refactoring_moving(&root, &name, &all.files, &moves, &seen)
                .await?;
            // The moved file keeps its bookmarks (SPEC-0331 behaviour 9).
            ferris_idea_core::bookmarks::follow_move(self.workspace.root(), &all.from, &all.to);
            true
        };
        let root = root.canonicalize().unwrap_or(root);
        let outside_project = outside_json(&root, &plan.outside, &include_outside);
        let rel = |p: &mut std::path::PathBuf| {
            if let Ok(r) = p.strip_prefix(&root) {
                *p = r.to_path_buf();
            }
        };
        rel(&mut plan.from);
        rel(&mut plan.to);
        for f in &mut plan.files {
            rel(&mut f.path);
        }
        json_result(serde_json::json!({
            "applied": applied, "plan": plan, "outside_project": outside_project,
        }))
    }
}
