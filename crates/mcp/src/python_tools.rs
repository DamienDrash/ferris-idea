//! The Python tools of the MCP server: environments, interpreters, language server and packages.
//! Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

#[tool_router(router = python_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Python interpreters for the workspace without starting any of them. Fields: virtual environments in the project, the active VIRTUAL_ENV/CONDA_PREFIX environment, pyenv versions and interpreters on PATH, with version and kind; which one is selected and why; whether it satisfies `requires-python`; installed packages of the selected environment; declared dependencies that are missing or have a non-matching version; test framework and a suggested test run configuration."
    )]
    pub(crate) async fn python_environments(
        &self,
        Parameters(args): Parameters<PythonEnvironmentsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let mut search = ferris_idea_core::PythonSearch::for_workspace(root);
        if let Some(i) = args.interpreter {
            search.configured = Some(std::path::PathBuf::from(i));
        }
        json_result(self.python_env(search)?)
    }

    /// The Python environment for `search` with the root module's declarations (SPEC-0050).
    pub(crate) fn python_env(
        &self,
        search: ferris_idea_core::PythonSearch,
    ) -> Result<ferris_idea_core::PythonEnvironments, McpError> {
        let root = self.workspace.root();
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let model = ferris_idea_core::read_project(root, &files);
        let python = model
            .modules
            .iter()
            .find(|m| m.kind == ferris_idea_core::ModuleKind::Python && m.dir == ".");
        let requires = python
            .and_then(|m| m.toolchain.as_deref())
            .map(|t| t.strip_prefix("python ").unwrap_or(t));
        let declared = python.map(|m| m.dependencies.as_slice()).unwrap_or(&[]);
        Ok(ferris_idea_core::python_environments(
            &search, requires, declared,
        ))
    }

    #[tool(
        description = "Choose the workspace's Python interpreter as the status bar chooser does: saved in `.ferris-idea/python.toml` and used by python_environments, the Python Packages window and new installs. Omit `interpreter` to return to the automatic choice. Dry run by default: only reports what would be saved and which interpreter would then be selected. Saved path: workspace-relative inside the workspace."
    )]
    pub(crate) async fn python_select_interpreter(
        &self,
        Parameters(args): Parameters<PythonSelectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let path = match &args.interpreter {
            Some(i) => {
                // Any interpreter the chooser lists may be chosen (SPEC-0117 behaviour 2); other
                // paths only inside the workspace.
                let found = self
                    .python_env(ferris_idea_core::PythonSearch::from_env(&root))?
                    .interpreters
                    .into_iter()
                    .find(|f| f.path == *i);
                let p = match found {
                    Some(f) => PathBuf::from(f.path),
                    None => self.resolve(i)?,
                };
                if !p.exists() {
                    return Err(McpError::invalid_params(
                        format!("{i} does not exist"),
                        None,
                    ));
                }
                Some(p)
            }
            None => None,
        };
        let mut search = ferris_idea_core::PythonSearch::from_env(&root);
        search.configured = path.clone();
        let env = self.python_env(search)?;
        let selected = env.selected.and_then(|i| env.interpreters.get(i)).cloned();
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_save": path.as_ref().map(|p| p.strip_prefix(&root).unwrap_or(p).display().to_string()),
                "selected": selected,
            }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        let saved = ferris_idea_core::save_interpreter(&root, path.as_deref())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        // Running Python language servers follow the new choice (SPEC-0170 behaviour 4).
        let pushed = tokio::task::spawn_blocking(move || {
            ferris_idea_languages::python_server::interpreter_changed(&root)
        })
        .await
        .unwrap_or(0);
        json_result(serde_json::json!({
            "dry_run": false, "saved": saved, "selected": selected, "language_servers_updated": pushed,
        }))
    }

    #[tool(
        description = "The Python language server (pyright or basedpyright) of the workspace and the interpreter it resolves imports with. `apply: true` sends the settings to running servers with `workspace/didChangeConfiguration` and reports how many got them. Fields: server program and path (or why there is none), the selected interpreter and why, the settings answered to the server's `workspace/configuration` (`python.pythonPath`), and whether `pyrightconfig.json` or `[tool.pyright]` names an environment (then that file decides)."
    )]
    pub(crate) async fn python_language_server(
        &self,
        Parameters(args): Parameters<PythonLanguageServerArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let apply = args.apply.unwrap_or(false);
        if apply {
            // Pushing settings to the running servers changes them (SPEC-0053 v8).
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        let report = tokio::task::spawn_blocking(move || {
            ferris_idea_languages::python_server::report(&root, apply)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(report)
    }

    #[tool(
        description = "Search the Python package index (PyPI) by package name: exact name first, then names starting with the query, then names containing it (normalised, at most 50), each with the version installed in the selected environment. The name list is downloaded once into the user cache and refreshed weekly. Needs the `http` right."
    )]
    pub(crate) async fn python_search_packages(
        &self,
        Parameters(args): Parameters<PythonSearchPackagesArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Http).await?;
        let (index, cache) = self.package_index()?;
        let query = args.query.clone();
        let (matches, total) = tokio::task::spawn_blocking(move || {
            ferris_idea_core::names(&ferris_idea_core::http_fetch, &index, &cache).map(|names| {
                (
                    ferris_idea_core::search_names(&names, &query, ferris_idea_core::SEARCH_LIMIT),
                    names.len(),
                )
            })
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::internal_error(e, None))?;
        let env = self.python_env(ferris_idea_core::PythonSearch::for_workspace(
            self.workspace.root(),
        ))?;
        let matches: Vec<_> = matches
            .into_iter()
            .map(|name| {
                let installed = env
                    .packages
                    .iter()
                    .find(|p| p.name == ferris_idea_core::normalize_name(&name))
                    .map(|p| p.version.clone());
                serde_json::json!({"name": name, "installed": installed})
            })
            .collect();
        json_result(
            serde_json::json!({"query": args.query, "index_names": total, "matches": matches}),
        )
    }

    #[tool(
        description = "Details of one PyPI package, and the exact install command for `version` or the latest. `install: true` runs it (needs the `run` right; logged). Shared system/pyenv interpreters are refused. Needs the `http` right. Fields: summary, latest version, requires-python, home page, versions newest first (pre-releases marked), the version installed in the selected environment. Installer: uv, Poetry or pip as the project and environment dictate; `notes` explains substitutions."
    )]
    pub(crate) async fn python_package_info(
        &self,
        Parameters(args): Parameters<PythonPackageInfoArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Http).await?;
        let (index, _) = self.package_index()?;
        let name = args.name.clone();
        let info = tokio::task::spawn_blocking(move || {
            ferris_idea_core::package_info(&ferris_idea_core::http_fetch, &index, &name)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::internal_error(e, None))?
        .ok_or_else(|| {
            McpError::invalid_params(format!("{} is not on the package index", args.name), None)
        })?;
        let root = self.workspace.root().to_path_buf();
        let env = self.python_env(ferris_idea_core::PythonSearch::for_workspace(&root))?;
        let chosen = env.selected.and_then(|i| env.interpreters.get(i));
        let installed = env
            .packages
            .iter()
            .find(|p| p.name == ferris_idea_core::normalize_name(&info.name))
            .map(|p| p.version.clone());
        let version = args.version.clone().unwrap_or_else(|| info.latest.clone());
        if !info.releases.iter().any(|r| r.version == version) {
            return Err(McpError::invalid_params(
                format!("{} has no version {version}", info.name),
                None,
            ));
        }
        let tools = self.python_tool_path.clone();
        let plan = ferris_idea_core::install_plan(
            &root,
            chosen,
            &ferris_idea_core::requirement(&info.name, Some(&version)),
            &|program| ferris_idea_core::find_tool(tools.as_deref(), program),
        );
        if !args.install.unwrap_or(false) {
            return json_result(serde_json::json!({
                "package": info, "installed": installed, "install": plan,
            }));
        }
        if let Some(why) = &plan.refused {
            return Err(McpError::invalid_params(why.clone(), None));
        }
        self.require_trusted()?;
        self.require(ferris_idea_core::Grant::Run).await?;
        let command = plan.command.clone();
        let cwd = root.clone();
        let run = tokio::task::spawn_blocking(move || ferris_idea_core::run_tool(&command, &cwd))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "python_package_info", "command": plan.command, "exit_code": run.exit_code}),
        )?;
        json_result(
            serde_json::json!({"package": info.name, "version": version, "install": plan, "run": run}),
        )
    }

    #[tool(
        description = "Create a Python virtual environment in the workspace (`<base> -m venv <path>`, path default `.venv`) from the selected interpreter or its base, and choose it. Dry run by default: returns the command; dry_run=false runs it (needs the `run` right), saves the new interpreter as the workspace's choice and returns the outcome. An existing folder is refused. Logged."
    )]
    pub(crate) async fn python_create_venv(
        &self,
        Parameters(args): Parameters<PythonCreateVenvArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let rel = args.path.unwrap_or_else(|| ".venv".into());
        let relative = Path::new(&rel);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err(McpError::invalid_params(
                format!("{rel} must be a folder inside the workspace, written relative to it"),
                None,
            ));
        }
        let target = root.join(relative);
        if target.exists() {
            return Err(McpError::invalid_params(
                format!("{rel} exists already"),
                None,
            ));
        }
        let env = self.python_env(ferris_idea_core::PythonSearch::for_workspace(&root))?;
        let command =
            ferris_idea_core::venv_command(&ferris_idea_core::venv_base(&env), Path::new(&rel));
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({ "dry_run": true, "would_run": command }));
        }
        self.require_trusted()?;
        self.require(ferris_idea_core::Grant::Run).await?;
        // The environment and `.ferris-idea/python.toml` are files of the project (SPEC-0053 v8).
        self.require(ferris_idea_core::Grant::Write).await?;
        let cwd = root.clone();
        let run_command = command.clone();
        let run =
            tokio::task::spawn_blocking(move || ferris_idea_core::run_tool(&run_command, &cwd))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let python = ferris_idea_core::venv_python(&target);
        let saved = if run.ok {
            ferris_idea_core::save_interpreter(&root, Some(&python))
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
        } else {
            None
        };
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "python_create_venv", "command": command, "exit_code": run.exit_code}),
        )?;
        json_result(serde_json::json!({ "dry_run": false, "run": run, "saved": saved }))
    }

    #[tool(
        description = "Install Python packages into the selected virtual environment (no shell). Without `packages` and `imports`, installs every unsatisfied declared dependency. `imports` maps unresolved import names to distributions (e.g. `yaml` to PyYAML). System or pyenv interpreters are refused. Dry run unless `dry_run` false: returns `would_run`; a real run needs the `run` right. Logged. Installer: using uv when the project or environment uses it and uv is on PATH, else pip; `installer` and `notes` say which and why. It returns exit code and last output lines."
    )]
    pub(crate) async fn python_install_packages(
        &self,
        Parameters(args): Parameters<PythonInstallArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let env = self.python_env(ferris_idea_core::PythonSearch::for_workspace(&root))?;
        let Some(chosen) = env.selected.and_then(|i| env.interpreters.get(i)).cloned() else {
            return Err(McpError::invalid_params(
                "no Python interpreter found",
                None,
            ));
        };
        // Imports become distributions (SPEC-0117 v4 behaviour 8).
        let mut mapping = Vec::new();
        for module in args.imports.iter().flatten() {
            let found =
                ferris_idea_core::import_package(module, &env.unsatisfied).ok_or_else(|| {
                    McpError::invalid_params(format!("{module:?} is no absolute module name"), None)
                })?;
            mapping.push(found);
        }
        let mut specs: Vec<String> = match &args.packages {
            Some(p) => p.iter().filter(|s| !s.trim().is_empty()).cloned().collect(),
            None if args.imports.is_some() => Vec::new(),
            None => env
                .unsatisfied
                .iter()
                .map(ferris_idea_core::pip_spec)
                .collect::<Vec<_>>(),
        };
        for found in &mapping {
            if !specs.contains(&found.spec) {
                specs.push(found.spec.clone());
            }
        }
        if specs.is_empty() {
            return json_result(
                serde_json::json!({ "dry_run": args.dry_run.unwrap_or(true), "nothing_to_install": true }),
            );
        }
        // The installer the window uses too (SPEC-0171 v2 behaviour 4): uv or pip by the project
        // and the environment; a shared interpreter and an environment without pip and without
        // uv are refused before anything runs, in the preview as well.
        let tools = self.python_tool_path.clone();
        let plan =
            ferris_idea_core::environment_install_plan(&root, Some(&chosen), &specs, &|program| {
                ferris_idea_core::find_tool(tools.as_deref(), program)
            });
        if let Some(why) = &plan.refused {
            return Err(McpError::invalid_params(why.clone(), None));
        }
        let command = plan.command.clone();
        let mapping = (!mapping.is_empty()).then_some(mapping);
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true, "would_run": command, "installer": plan.installer,
                "notes": plan.notes, "mapping": mapping,
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let cwd = root.clone();
        let run_command = command.clone();
        let run =
            tokio::task::spawn_blocking(move || ferris_idea_core::run_tool(&run_command, &cwd))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "python_install_packages", "command": command, "exit_code": run.exit_code}),
        )?;
        // The Python language server reads the environment again (SPEC-0117 v3 behaviour 7).
        if run.ok {
            ferris_idea_languages::pool::restart_language(
                &root,
                ferris_idea_languages::LanguageId::Python,
            );
        }
        json_result(serde_json::json!({
            "dry_run": false, "run": run, "installer": plan.installer, "notes": plan.notes,
            "mapping": mapping,
        }))
    }
}
