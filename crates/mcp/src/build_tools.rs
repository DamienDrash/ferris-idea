//! The build and plugin tools of the MCP server: plugins, dependency trees, build models, tasks and
//! plugin actions. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = build_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Installed plugins (sandboxed WebAssembly modules): name, version, description, file, actions, `extensions`, `file_types`, requested and granted permissions, files that failed to load, and `disabled` ones. `file_refusals` lists the last 200 file requests refused to plugins with the reason. Installing, enabling, removing and granting are left to the user."
    )]
    pub(crate) async fn plugins(&self) -> Result<CallToolResult, McpError> {
        let (plugins, problems) = self.installed_plugins();
        let list: Vec<serde_json::Value> = plugins
            .iter()
            .map(|p| {
                let actions: Vec<serde_json::Value> = p
                    .manifest
                    .actions
                    .iter()
                    .map(|a| {
                        serde_json::json!({
                            "id": ferris_idea_plugins::action_id(p, &a.id),
                            "title": a.title, "kind": a.kind,
                        })
                    })
                    .collect();
                let granted: Vec<&str> = p
                    .manifest
                    .permissions
                    .iter()
                    .filter(|perm| {
                        self.plugins_dir
                            .as_deref()
                            .is_some_and(|d| ferris_idea_plugins::granted(d, &p.file(), **perm))
                    })
                    .map(|perm| perm.name())
                    .collect();
                serde_json::json!({
                    "name": p.manifest.name, "version": p.manifest.version,
                    "description": p.manifest.description,
                    "file": p.path.display().to_string(), "actions": actions,
                    "permissions": p.manifest.permissions, "granted": granted,
                    "extensions": ferris_idea_plugins::contributions(&p.manifest),
                    "file_types": p.manifest.file_types,
                })
            })
            .collect();
        let disabled: Vec<serde_json::Value> = self
            .plugins_dir
            .as_deref()
            .map(ferris_idea_plugins::installed)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.enabled)
            .map(|p| {
                serde_json::json!({
                    "file": p.file,
                    "name": p.manifest.map(|m| m.name),
                    "problem": p.problem,
                })
            })
            .collect();
        let file_refusals = self
            .plugins_dir
            .as_deref()
            .map(|d| ferris_idea_plugins::file_refusals(d, None, 200))
            .unwrap_or_default();
        json_result(serde_json::json!({
            "folder": self.plugins_dir.as_ref().map(|d| d.display().to_string()),
            "plugins": list, "problems": problems, "disabled": disabled,
            "file_refusals": file_refusals,
        }))
    }

    #[tool(
        description = "The plugin file type of a workspace file: the plugin and file type that highlight it (none when Ferris IDEA has a language of its own for the file), its line comment, and the highlighted runs with 0-based line, column, character range and kind (comment, string, number, keyword)."
    )]
    pub(crate) async fn plugin_file_type(
        &self,
        Parameters(args): Parameters<PluginPathArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_, file) = self.source(&args.path)?;
        let (plugins, _) = self.installed_plugins();
        let builtin = ferris_idea_languages::LanguageId::detect(&file);
        let Some((plugin, file_type)) =
            ferris_idea_plugins::file_type_for(&plugins, &file, builtin.is_some())
        else {
            return json_result(serde_json::json!({
                "file_type": null,
                "builtin": builtin.map(|l| l.lsp_id()),
            }));
        };
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let chars: Vec<char> = text.chars().collect();
        let spans: Vec<serde_json::Value> = ferris_idea_plugins::highlight(file_type, &text)
            .into_iter()
            .map(|(r, kind)| {
                let before = &chars[..r.start];
                let line = before.iter().filter(|c| **c == '\n').count();
                let column = before.iter().rev().take_while(|c| **c != '\n').count();
                serde_json::json!({
                    "line": line, "column": column, "start": r.start, "end": r.end,
                    "kind": kind, "text": chars[r.clone()].iter().collect::<String>(),
                })
            })
            .collect();
        json_result(serde_json::json!({
            "plugin": plugin.manifest.name, "file_type": file_type.name,
            "line_comment": file_type.line_comment, "spans": spans,
        }))
    }

    #[tool(
        description = "Inspect a plugin module (`.wasm`) of the workspace without installing it: its manifest, what it contributes, the permissions it asks for and whether they are granted, and what installing it would do against the installed plugins (`install`, `update`, `reinstall` or `downgrade` with the installed version, or `replace` with `from_name` and `from` when a different plugin — another manifest name — is installed under the same file name; grants carry over only to the same plugin, so `granted` is false for `install` and `replace`). A file that is no valid plugin returns the reason. Installing stays with the user."
    )]
    pub(crate) async fn inspect_plugin_file(
        &self,
        Parameters(args): Parameters<PluginPathArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (_, file) = self.source(&args.path)?;
        let dir = self
            .plugins_dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("ferris-idea-no-plugins"));
        match ferris_idea_plugins::review(&dir, &file) {
            Ok(review) => json_result(serde_json::json!({
                "headline": review.headline(), "review": review,
            })),
            Err(e) => json_result(serde_json::json!({ "problem": e.to_string() })),
        }
    }

    #[tool(
        description = "Dependency tree and tasks of one module, as the build tools window shows them: transitive dependencies from Cargo.lock or package-lock.json (each package expanded once, later occurrences marked repeated); for Maven and Gradle from the build tool's resolution (Gradle per classpath configuration, `a → b` where Gradle chose another version), kept until the build file changes, made now with resolve=true (needs the `run` right) — `resolved` says whether the tree is current; direct dependencies with locked versions otherwise; tasks with their commands."
    )]
    pub(crate) async fn dependency_tree(
        &self,
        Parameters(args): Parameters<DependencyTreeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root();
        let model = ferris_idea_core::read_project(root, &files);
        let module = match args.module.as_deref() {
            Some(dir) => model.modules.iter().find(|m| m.dir == dir),
            None => model.modules.first(),
        }
        .ok_or_else(|| McpError::invalid_params("no such module (see project_model)", None))?;
        let resolvable = ferris_idea_core::jvmdeps::cache_file(root, module).is_some();
        if args.resolve.unwrap_or(false) && resolvable {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
            self.log(
                root,
                serde_json::json!({
                    "time": unix_time(), "tool": "dependency_tree", "resolve": module.dir,
                }),
            )?;
            let (r, m) = (root.to_path_buf(), module.clone());
            tokio::task::spawn_blocking(move || ferris_idea_core::jvmdeps::resolve(&r, &m))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e, None))?;
        }
        let resolved = resolvable.then(|| ferris_idea_core::jvmdeps::is_resolved(root, module));
        let mut tree = ferris_idea_core::dependency_tree(root, module);
        if let Ok(t) = &mut tree {
            ferris_idea_core::buildtools::unmark_modules(&model, t);
        }
        let tasks: Vec<serde_json::Value> = ferris_idea_core::module_tasks(module)
            .into_iter()
            .map(|(name, command)| serde_json::json!({ "name": name, "command": command }))
            .collect();
        // The window's groups (Maven lifecycle and plugins, Gradle task groups run from the
        // build's root) and the artifacts the build tool could not find (SPEC-0100 v2).
        let groups = ferris_idea_core::buildtools::task_groups(root, module);
        let missing = tree
            .as_ref()
            .map(|t| ferris_idea_core::buildtools::missing_artifacts(t))
            .unwrap_or_default();
        json_result(serde_json::json!({
            "module": module.name, "dir": module.dir, "kind": module.kind,
            "dependencies": tree.as_ref().ok(), "problem": tree.as_ref().err(),
            "resolved": resolved, "tasks": tasks, "task_groups": groups, "missing": missing,
        }))
    }

    #[tool(
        description = "Options of the build tools window that every Maven and Gradle run from it and every dependency resolution gets: offline (Maven -o, Gradle --offline), skip_tests (Maven -DskipTests) and the Maven profiles of the project with their default and current state (-P a,!b). Without arguments it only reads them; setting needs the `write` right and is kept in .ferris-idea/build-tools.toml."
    )]
    pub(crate) async fn build_tool_options(
        &self,
        Parameters(args): Parameters<BuildToolOptionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let mut options = ferris_idea_core::buildtools::BuildOptions::load(root);
        let change = args.offline.is_some() || args.skip_tests.is_some() || args.profiles.is_some();
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let profiles = ferris_idea_core::buildtools::project_profiles(
            &ferris_idea_core::read_project(root, &files),
        );
        if change {
            self.require(ferris_idea_core::Grant::Write).await?;
            if let Some(v) = args.offline {
                options.offline = v;
            }
            if let Some(v) = args.skip_tests {
                options.skip_tests = v;
            }
            for (id, value) in args.profiles.unwrap_or_default() {
                if !profiles.iter().any(|(p, _)| *p == id) {
                    return Err(McpError::invalid_params(
                        format!("no profile '{id}' in the project's POMs"),
                        None,
                    ));
                }
                match value {
                    Some(on) => options.profiles.insert(id, on),
                    None => options.profiles.remove(&id),
                };
            }
            options
                .save(root)
                .map_err(|e| McpError::internal_error(e, None))?;
        }
        let listed: Vec<serde_json::Value> = profiles
            .iter()
            .map(|(id, default)| {
                serde_json::json!({
                    "id": id, "default": default, "active": options.profile_active(id, *default),
                })
            })
            .collect();
        json_result(serde_json::json!({
            "offline": options.offline, "skip_tests": options.skip_tests, "profiles": listed,
            "example": options.apply(&["mvn".to_owned(), "package".to_owned()], &profiles),
        }))
    }

    /// The project model of the workspace.
    pub(crate) fn build_model(&self) -> Result<ferris_idea_core::ProjectModel, McpError> {
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(ferris_idea_core::read_project(
            self.workspace.root(),
            &files,
        ))
    }

    #[tool(
        description = "Suggestions of the build tools window's Execute field: for the word at the end of `line` the Maven phases and plugin goals or the Gradle tasks of the module, the build tool's options when the word starts with `-` (with their meaning), the project's Maven profiles after `-P`; words already on the line are left out, prefix matches first, at most ten. Each has `text`, `kind` (phase, goal, task, option, profile) and `detail`; `completed` is the line with the first suggestion taken."
    )]
    pub(crate) async fn build_command_suggestions(
        &self,
        Parameters(args): Parameters<BuildCommandSuggestionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let model = self.build_model()?;
        let module = match args.module.as_deref() {
            Some(dir) => model.modules.iter().find(|m| m.dir == dir),
            None => model.modules.first(),
        }
        .ok_or_else(|| McpError::invalid_params("no such module (see project_model)", None))?;
        let profiles = ferris_idea_core::buildtools::project_profiles(&model);
        let list = ferris_idea_core::buildtasks::command_suggestions(
            self.workspace.root(),
            module,
            &profiles,
            &args.line,
        );
        let completed = list
            .first()
            .map(|s| ferris_idea_core::buildtasks::complete_line(&args.line, &s.text));
        json_result(serde_json::json!({
            "module": module.dir, "suggestions": list, "completed": completed,
        }))
    }

    #[tool(
        description = "Dependency analyzer of the build tools window (SPEC-0100 v3, IMP-0341): for a Maven or Gradle module's resolved tree the artifacts reached in more than one version (`conflict`), the version on the classpath (`chosen`), and every place each is reached with the version asked for there, its status (`used`, `replaced by …`, `omitted for conflict with …`, `omitted for duplicate`), its path from the module and the direct dependency it starts with. `all` adds the artifacts without conflict, `artifact` narrows to one, `diagram` adds the tree as Mermaid text (IMP-0339). `resolve: true` lets the build tool resolve first (`run` right); without a resolution the answer says so."
    )]
    pub(crate) async fn dependency_analysis(
        &self,
        Parameters(args): Parameters<DependencyAnalysisArgs>,
    ) -> Result<CallToolResult, McpError> {
        let model = self.build_model()?;
        let root = self.workspace.root();
        let jvm = |m: &&ferris_idea_core::Module| {
            matches!(
                m.kind,
                ferris_idea_core::ModuleKind::Maven | ferris_idea_core::ModuleKind::Gradle
            )
        };
        let module = match args.module.as_deref() {
            Some(dir) => model.modules.iter().filter(jvm).find(|m| m.dir == dir),
            None => model.modules.iter().find(jvm),
        }
        .ok_or_else(|| McpError::invalid_params("no such Maven or Gradle module", None))?;
        if args.resolve.unwrap_or(false) {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
            self.log(
                root,
                serde_json::json!({
                    "time": unix_time(), "tool": "dependency_analysis", "resolve": module.dir,
                }),
            )?;
            let (r, m) = (root.to_path_buf(), module.clone());
            tokio::task::spawn_blocking(move || ferris_idea_core::jvmdeps::resolve(&r, &m))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e, None))?;
        }
        let Some(mut tree) = ferris_idea_core::jvmdeps::resolved_tree(root, module) else {
            return json_result(serde_json::json!({
                "module": module.dir, "resolved": false,
                "problem": "not resolved yet: call with resolve=true or reload the build tools window",
            }));
        };
        ferris_idea_core::buildtools::unmark_modules(&model, &mut tree);
        let label = module.short_name().to_owned();
        let artifacts: Vec<ferris_idea_core::depanalysis::Artifact> =
            ferris_idea_core::depanalysis::analyze(&label, &tree)
                .into_iter()
                .filter(|a| args.all.unwrap_or(false) || a.conflict)
                .filter(|a| args.artifact.as_deref().is_none_or(|n| a.name == n))
                .collect();
        let diagram = args
            .diagram
            .unwrap_or(false)
            .then(|| ferris_idea_core::depanalysis::mermaid(&label, &tree));
        json_result(serde_json::json!({
            "module": module.dir, "resolved": true,
            "conflicts": artifacts.iter().filter(|a| a.conflict).count(),
            "artifacts": artifacts, "diagram": diagram,
        }))
    }

    #[tool(
        description = "Sources and documentation of the Maven and Gradle libraries: per resolved library whether its `-sources.jar` and `-javadoc.jar` are in the local caches (Maven repository, Gradle cache) with their paths, and a `summary`. `download: true` first runs the build tools with the build tools window's options (Maven `dependency:sources` and `dependency:resolve -Dclassifier=javadoc` per module, a Gradle init script task per build; `run` right, logged); `dry_run` only lists those commands."
    )]
    pub(crate) async fn library_sources(
        &self,
        Parameters(args): Parameters<LibrarySourcesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let model = self.build_model()?;
        let root = self.workspace.root().to_path_buf();
        let mut failures: Vec<String> = Vec::new();
        if args.dry_run.unwrap_or(false) {
            let options = ferris_idea_core::buildtools::BuildOptions::load(&root);
            let commands = ferris_idea_core::jvmsources::download_commands(&root, &model, &options)
                .map_err(|e| McpError::internal_error(e, None))?;
            return json_result(serde_json::json!({ "commands": commands }));
        }
        if args.download.unwrap_or(false) {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
            self.log(
                &root,
                serde_json::json!({
                    "time": unix_time(), "tool": "library_sources", "download": true,
                }),
            )?;
            let (r, m) = (root.clone(), model.clone());
            failures =
                tokio::task::spawn_blocking(move || ferris_idea_core::jvmsources::download(&r, &m))
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?
                    .map_err(|e| McpError::invalid_params(e, None))?;
        }
        let states = ferris_idea_core::jvmsources::library_states(&root, &model);
        json_result(serde_json::json!({
            "summary": ferris_idea_core::jvmsources::summary(&states),
            "libraries": states, "failures": failures,
        }))
    }

    #[tool(
        description = "Build files linked and module folders unlinked by hand in the build tools window: `link` reads a build file even in an ignored or excluded folder and undoes an unlink of its folder; `unlink` leaves a module folder and the modules inside it out of the project model. Both need the `write` right and are kept in .ferris-idea/build-tools.toml. Returns the lists and the modules now in the model."
    )]
    pub(crate) async fn build_tool_links(
        &self,
        Parameters(args): Parameters<BuildToolLinksArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let mut options = ferris_idea_core::buildtools::BuildOptions::load(root);
        if args.link.is_some() || args.unlink.is_some() {
            self.require(ferris_idea_core::Grant::Write).await?;
            if let Some(file) = &args.link {
                options
                    .link(root, file)
                    .map_err(|e| McpError::invalid_params(e, None))?;
            }
            if let Some(dir) = &args.unlink {
                options.unlink(dir.trim_end_matches('/'));
            }
            options
                .save(root)
                .map_err(|e| McpError::internal_error(e, None))?;
        }
        let model = self.build_model()?;
        let modules: Vec<serde_json::Value> = model
            .modules
            .iter()
            .map(|m| serde_json::json!({ "dir": m.dir, "name": m.name, "kind": m.kind }))
            .collect();
        json_result(serde_json::json!({
            "linked": options.linked, "unlinked": options.unlinked, "modules": modules,
        }))
    }

    #[tool(
        description = "A task of the build tools window: its run configuration, debug variant (attach with `debug_attach` once the agent listens), triggers and keymap action id for `set_shortcut`. `before_sync`, `after_sync`, `before_build`, `after_build`, `before_run` switch its triggers (`write` right). Without `task`: the triggers and the Build Project chain. With `file`: `recompile`, the build of the innermost Maven, Gradle, Cargo or Go module holding it (null if none), without running it."
    )]
    pub(crate) async fn build_task(
        &self,
        Parameters(args): Parameters<BuildTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::buildtasks::{self, When};
        let model = self.build_model()?;
        let root = self.workspace.root();
        let mut options = ferris_idea_core::buildtools::BuildOptions::load(root);
        // SPEC-0100 v5 behaviour 22: the step of Recompile, read only.
        if let Some(file) = args.file.as_deref() {
            let path = self.resolve(file)?;
            let step = buildtasks::recompile_step(root, &model, &options, &path);
            return json_result(serde_json::json!({ "recompile": step }));
        }
        let Some(label) = args.task.as_deref() else {
            let chain = buildtasks::build_project_chain(root, &model, &options);
            return json_result(serde_json::json!({
                "triggers": options.triggers, "build_project": chain,
            }));
        };
        let module = match args.module.as_deref() {
            Some(dir) => model.modules.iter().find(|m| m.dir == dir),
            None => model.modules.first(),
        }
        .ok_or_else(|| McpError::invalid_params("no such module (see project_model)", None))?;
        let task = buildtasks::find_task(root, module, label).ok_or_else(|| {
            McpError::invalid_params(
                format!(
                    "no task '{label}' in {} (see dependency_tree task_groups)",
                    module.dir
                ),
                None,
            )
        })?;
        let changes = [
            (When::BeforeSync, args.before_sync),
            (When::AfterSync, args.after_sync),
            (When::BeforeBuild, args.before_build),
            (When::AfterBuild, args.after_build),
            (When::BeforeRun, args.before_run),
        ];
        if changes.iter().any(|(_, v)| v.is_some()) {
            self.require(ferris_idea_core::Grant::Write).await?;
            for (when, value) in changes {
                if let Some(on) = value {
                    options.set_trigger(when, &module.dir, label, on);
                }
            }
            options
                .save(root)
                .map_err(|e| McpError::internal_error(e, None))?;
        }
        let profiles = ferris_idea_core::buildtools::project_profiles(&model);
        let config = buildtasks::task_config(&module.dir, &task, &options, &profiles);
        let port = args.debug_port.unwrap_or(5005);
        let debug = buildtasks::debug_config(root, &config, port).ok();
        json_result(serde_json::json!({
            "module": module.dir, "task": label, "run": config,
            "debug": debug.map(|d| serde_json::json!({
                "run": d, "port": port,
                "attach": {"runtime": "java", "address": format!("localhost:{port}")},
            })),
            "triggers": options.trigger_labels(&module.dir, label),
            "action": buildtasks::task_action_id(&module.dir, label),
        }))
    }

    #[tool(
        description = "Run the inspections installed plugins offer for a workspace file: each plugin `inspect` action whose `files` match, in the plugin's sandbox with the inspection budget; findings with action, 0-based line and column, character range, message, level and quick fix (edits in characters), and the errors of plugins that failed. A file a plugin may not read — a name that commonly holds secrets (`.env`, `*.pem`, `credentials.json`) or a file that is not one of the project's own sources — is refused unless `allow_secret_file` is true, which is noted in `file-audit.jsonl`. Nothing is written."
    )]
    pub(crate) async fn plugin_inspections(
        &self,
        Parameters(args): Parameters<PluginInspectionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (root, file) = self.source(&args.path)?;
        let (plugins, _) = self.installed_plugins();
        // A file a plugin may not read goes to the plugins only on purpose (SPEC-0156 v4
        // behaviour 13).
        let inspecting: Vec<String> = plugins
            .iter()
            .filter(|p| p.manifest.actions.iter().any(|a| a.inspects(&file)))
            .map(ferris_idea_plugins::Plugin::file)
            .collect();
        self.plugin_file_guard(
            "plugin_inspections",
            &inspecting,
            &args.path,
            &file,
            args.allow_secret_file.unwrap_or(false),
        )?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let context = ferris_idea_plugins::InspectContext {
            path: args.path.clone(),
            language: ferris_idea_languages::LanguageId::detect(&file)
                .map(|l| l.lsp_id().to_owned()),
            text: text.clone(),
        };
        let mut findings = Vec::new();
        let mut errors = Vec::new();
        let line_col = |chars: usize| {
            let before: String = text.chars().take(chars).collect();
            let line = before.matches('\n').count();
            let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count());
            (line, column)
        };
        for plugin in &plugins {
            for action in plugin.manifest.actions.iter().filter(|a| a.inspects(&file)) {
                let project_read = plugin
                    .manifest
                    .permissions
                    .contains(&ferris_idea_plugins::Permission::ProjectRead)
                    && self.plugins_dir.as_deref().is_some_and(|d| {
                        ferris_idea_plugins::granted(
                            d,
                            &plugin.file(),
                            ferris_idea_plugins::Permission::ProjectRead,
                        )
                    });
                let access = ferris_idea_plugins::Access {
                    root: Some(root.clone()),
                    project_read,
                    network: None,
                    log: self.plugin_file_log(),
                };
                match plugin.run_inspect(&action.id, &context, access) {
                    Ok(found) => findings.extend(found.into_iter().map(|f| {
                        let (line, column) = line_col(f.start);
                        serde_json::json!({
                            "action": ferris_idea_plugins::action_id(plugin, &action.id),
                            "line": line, "column": column,
                            "start": f.start, "end": f.end,
                            "message": f.message, "level": f.level, "fix": f.fix,
                        })
                    })),
                    Err(e) => errors.push(e.to_string()),
                }
            }
        }
        json_result(serde_json::json!({ "findings": findings, "errors": errors }))
    }

    #[tool(
        description = "Run a plugin action in its sandbox (no network or clock, limited memory) and return its output: replacement text or message for `input`; for `edit` on `path` with a selection, its edits and the edited text; `complete` items at `offset`; `status` text; `panel` rows. The plugin reads project files only with the user-granted `project-read`. Secret-looking files (`.env`, `*.pem`, ...) or files outside the project's sources are refused unless `allow_secret_file` true (audited). Nothing is written."
    )]
    pub(crate) async fn run_plugin_action(
        &self,
        Parameters(args): Parameters<RunPluginActionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (plugins, _) = self.installed_plugins();
        let found = ferris_idea_plugins::find_action(&plugins, &args.action)
            .map(|(p, a)| (p.clone(), a.clone()));
        let Some((plugin, action)) = found else {
            return Err(McpError::invalid_params(
                format!("no plugin action `{}` (see plugins)", args.action),
                None,
            ));
        };
        let id = action.id.clone();
        let access = self.plugin_access(&plugin);
        use ferris_idea_plugins::ActionKind;
        if action.kind == ActionKind::Connector {
            // Network only through a connection and its grants (SPEC-0314).
            return Err(McpError::invalid_params(
                "a database connector: save a connection of its system and use test_connection",
                None,
            ));
        }
        if action.kind == ActionKind::RunConfig {
            // Suggestions only with the user's grant (SPEC-0276 behaviour 2).
            return Err(McpError::invalid_params(
                "a run configuration type: use plugin_run_configurations",
                None,
            ));
        }
        // The file named for the action goes to the plugin only when a plugin may read it, or on
        // purpose (SPEC-0156 v4 behaviour 13).
        if let Some(rel) = args.path.as_deref().filter(|_| {
            matches!(
                action.kind,
                ActionKind::Complete | ActionKind::Panel | ActionKind::Edit | ActionKind::Status
            )
        }) {
            let (_, file) = self.source(rel)?;
            self.plugin_file_guard(
                "run_plugin_action",
                &[plugin.file()],
                rel,
                &file,
                args.allow_secret_file.unwrap_or(false),
            )?;
        }
        if matches!(action.kind, ActionKind::Complete | ActionKind::Panel) {
            // Extension points (SPEC-0210 behaviours 1, 5): completion at an offset of a workspace
            // file, a tool window section for the project.
            let kind = action.kind;
            let context = match (&args.path, kind) {
                (Some(rel), ActionKind::Complete) => {
                    let (_, file) = self.source(rel)?;
                    let text = std::fs::read_to_string(&file)
                        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
                    let chars: Vec<char> = text.chars().collect();
                    let offset = args.offset.unwrap_or(chars.len()).min(chars.len());
                    let start = chars[..offset]
                        .iter()
                        .rposition(|c| !(c.is_alphanumeric() || *c == '_'))
                        .map_or(0, |i| i + 1);
                    Ok(ferris_idea_plugins::CompleteContext {
                        path: rel.clone(),
                        language: ferris_idea_languages::LanguageId::detect(&file)
                            .map(|l| l.lsp_id().to_owned()),
                        prefix: chars[start..offset].iter().collect(),
                        text,
                        offset,
                    })
                }
                (None, ActionKind::Complete) => Err(McpError::invalid_params(
                    "a complete action needs `path`",
                    None,
                )),
                _ => Ok(ferris_idea_plugins::CompleteContext {
                    path: args.path.clone().unwrap_or_default(),
                    language: None,
                    text: String::new(),
                    offset: 0,
                    prefix: String::new(),
                }),
            }?;
            let panel = ferris_idea_plugins::PanelContext {
                project: self
                    .workspace
                    .root()
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                active: args.path.clone(),
            };
            let result = tokio::task::spawn_blocking(move || {
                if kind == ActionKind::Complete {
                    plugin
                        .run_complete(&id, &context, access)
                        .map(|items| serde_json::json!({"items": items}))
                } else {
                    plugin
                        .run_panel(&id, &panel, access)
                        .map(|rows| serde_json::json!({"rows": rows}))
                }
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            return json_result(serde_json::json!({ "kind": kind, "result": result }));
        }
        if matches!(action.kind, ActionKind::Edit | ActionKind::Status) {
            // The editor context of a workspace file; project access only as the user granted it.
            let rel = args.path.ok_or_else(|| {
                McpError::invalid_params("an edit or status action needs `path`", None)
            })?;
            let (_, file) = self.source(&rel)?;
            let text = std::fs::read_to_string(&file)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            let len = text.chars().count();
            let start = args.selection_start.unwrap_or(0).min(len);
            let end = args.selection_end.unwrap_or(start).clamp(start, len);
            let before: String = text.chars().take(start).collect();
            let line = before.matches('\n').count();
            let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count());
            let context = ferris_idea_plugins::EditorContext {
                path: rel.clone(),
                language: ferris_idea_languages::LanguageId::detect(&file)
                    .map(|l| l.lsp_id().to_owned()),
                text: text.clone(),
                selection_start: start,
                selection_end: end,
                line,
                column,
            };
            if action.kind == ActionKind::Status {
                let status =
                    tokio::task::spawn_blocking(move || plugin.run_status(&id, &context, access))
                        .await
                        .map_err(|e| McpError::internal_error(e.to_string(), None))?
                        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
                return json_result(serde_json::json!({ "kind": action.kind, "result": status }));
            }
            let result =
                tokio::task::spawn_blocking(move || plugin.run_edit(&id, &context, access))
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?
                    .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            let mut chars: Vec<char> = text.chars().collect();
            for e in result.edits.iter().rev() {
                chars.splice(e.start..e.end, e.text.chars());
            }
            let new_text: String = chars.into_iter().collect();
            return json_result(serde_json::json!({
                "kind": action.kind, "result": result, "text": new_text,
            }));
        }
        let input = args.input;
        let output = tokio::task::spawn_blocking(move || plugin.run(&id, &input))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "kind": action.kind, "output": output }))
    }
}
