//! The run tools of the MCP server: run configurations, builds, commands, plugin run configurations
//! and HTTP requests. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.2
/// behaviours 25, 31): every operation of `run_configuration_edit` writes `.ferris-idea/run.toml`
/// and keeps the tool's row.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    use crate::effects::{Change as C, Dry, RUN, Reach as R, TRUSTED, WRITE};
    const fn edit(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[C::Files, C::Processes], Dry::DryRun(true), &[R::Process], &[RUN, WRITE, TRUSTED])
    }
    &[split("run_configuration_edit", "operation", &[
        edit("add"),
        edit("update"),
        edit("copy"),
        edit("remove"),
        edit("move"),
        edit("save_temporary"),
        edit("set_folder"),
        edit("rename_folder"),
        edit("remove_folder"),
        edit("set_template"),
    ])]
};

/// `profile_recording`, its own module (`SPEC-0120` v7 behaviour 17).
pub(crate) mod profile_recording;

#[tool_router(router = run_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Run a configuration from `.ferris-idea/run.toml`, or a reference IDE configuration that idea_project lists (untranslated ones are refused with the reason), after its before-launch chain. Dry run unless `dry_run` false: returns the chain with expanded commands and what a start would do now. A real run needs the `run` right (plus `http` for `.http` steps) and returns per step exit code, output (max 256 KiB), duration and test report. A running single-instance configuration is refused unless `if_running` says otherwise. `failed_only` reruns the tests that failed last time, without the chain. Nothing runs in an untrusted project; every run is logged."
    )]
    pub(crate) async fn run_configuration(
        &self,
        Parameters(args): Parameters<RunConfigurationArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        // `run.toml` and then the reference IDE's translated configurations, as the window lists
        // them (SPEC-0047 v7 behaviour 18).
        let (configs, idea) = ferris_idea_core::startable_run_configs(&root, &args.name);
        if !configs.problems.is_empty() {
            return Err(McpError::invalid_params(
                format!(
                    "{} has problems: {}",
                    ferris_idea_core::RUN_FILE,
                    configs.problems.join("; ")
                ),
                None,
            ));
        }
        if let Some(r) = idea.as_ref().filter(|r| r.config.is_none()) {
            return Err(McpError::invalid_params(
                format!(
                    "{} from {} cannot be started: it was not translated ({})",
                    r.name,
                    r.source,
                    r.reason.as_deref().unwrap_or("no reason given")
                ),
                None,
            ));
        }
        // Its origin, added to every answer about a configuration of the reference.
        let origin = |mut v: serde_json::Value| {
            if let Some(r) = &idea {
                v["origin"] = serde_json::json!("idea");
                v["source"] = serde_json::json!(r.source);
            }
            v
        };
        // Rerun Failed Tests: the configuration narrowed to the failed tests of its last run.
        let narrowed = if args.failed_only {
            let config = configs
                .configs
                .iter()
                .find(|c| c.name == args.name)
                .ok_or_else(|| {
                    McpError::invalid_params(format!("no run configuration {}", args.name), None)
                })?;
            let last = self
                .test_history
                .as_deref()
                .map(|dir| ferris_idea_core::load_history(dir, &root, &args.name))
                .unwrap_or_default();
            let last = last.first().ok_or_else(|| {
                McpError::invalid_params(
                    format!("{} has no remembered test run; run it first", args.name),
                    None,
                )
            })?;
            Some(
                ferris_idea_core::rerun_failed(config, &last.report)
                    .map_err(|why| McpError::invalid_params(why, None))?,
            )
        } else {
            None
        };
        let stop_first = match args.if_running.as_deref() {
            None | Some("refuse") => false,
            Some("stop_and_rerun") => true,
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("unknown if_running {other}: refuse or stop_and_rerun"),
                    None,
                ));
            }
        };
        // What a start does while instances of it run (SPEC-0047 v3 behaviour 10).
        let running = ferris_idea_core::running_instances(&root, &args.name);
        let config = configs.configs.iter().find(|c| c.name == args.name);
        let second = config.map(|c| ferris_idea_core::second_start(c, running));
        if args.dry_run.unwrap_or(true) {
            if let Some(c) = narrowed {
                let mut shown = serde_json::to_value(&c)
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                // The reference's environment values may hold secrets: names only.
                if idea.is_some() {
                    shown["env"] = serde_json::json!(c.env.keys().collect::<Vec<_>>());
                }
                return json_result(origin(
                    serde_json::json!({ "dry_run": true, "would_run": [shown] }),
                ));
            }
            let plan = ferris_idea_core::run_plan(&root, &configs, &args.name)
                .map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(origin(serde_json::json!({
                "dry_run": true,
                "would_run": plan,
                "running": running,
                "allow_multiple": config.is_some_and(|c| c.allow_multiple),
                "second_start": second,
            })));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        // A step that sends HTTP requests needs the right to send them too (SPEC-0047 v6
        // behaviour 17, SPEC-0053 behaviour 1).
        if narrowed.is_none() && ferris_idea_core::sends_http(&root, &configs, &args.name) {
            self.require(ferris_idea_core::Grant::Http).await?;
        }
        self.require_trusted()?;
        if second == Some(ferris_idea_core::SecondStart::Ask) {
            if !stop_first {
                return Err(McpError::invalid_params(
                    format!(
                        "{} is already running and allows one instance: pass if_running=\"stop_and_rerun\" to stop it and run it again, or set allow_multiple in its configuration",
                        args.name
                    ),
                    None,
                ));
            }
            let (stop_root, stop_name) = (root.clone(), args.name.clone());
            tokio::task::spawn_blocking(move || {
                ferris_idea_core::stop_instances(
                    &stop_root,
                    &stop_name,
                    ferris_idea_core::STOP_GRACE + std::time::Duration::from_secs(2),
                )
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        }
        let name = args.name.clone();
        let log_root = root.clone();
        let run_root = root.clone();
        let stop = CallStop::of_call();
        let flag = stop.flag.clone();
        let outcomes = tokio::task::spawn_blocking(move || match narrowed {
            Some(c) => Ok(vec![ferris_idea_core::run_one_until(&run_root, &c, &flag)]),
            None => ferris_idea_core::run_config_until(&run_root, &configs, &name, flag),
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        // Every test run is remembered under its configuration (SPEC-0088 v3 behaviour 9); a
        // rerun of the failed tests under the configuration it narrowed.
        if let Some(dir) = &self.test_history {
            for o in &outcomes {
                if let Some(report) = &o.report {
                    let under = if args.failed_only {
                        args.name.as_str()
                    } else {
                        o.name.as_str()
                    };
                    let _ =
                        ferris_idea_core::record_history(dir, &root, under, report, unix_time());
                }
            }
        }
        self.log(
            &log_root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "run_configuration",
                "name": args.name,
                "runs": outcomes.iter().map(|o| serde_json::json!({"name": o.name, "exit_code": o.exit_code, "timed_out": o.timed_out})).collect::<Vec<_>>(),
            }),
        )?;
        json_result(origin(serde_json::json!({
            "dry_run": false,
            "runs": outcomes.into_iter().map(outcome_json).collect::<Vec<_>>(),
        })))
    }

    #[tool(
        description = "Build Project in one call: the window's Build Project chain, stopping at the first failure. Dry run by default: returns the steps. dry_run=false needs the `run` right and a trusted project. Logged. Chain: Before Build tasks, cargo, Maven, Gradle and Go builds, After Build tasks. Result: returns `success`, each step's outcome and up to 200 compiler `problems` (file, 1-based line and column, severity, message)."
    )]
    pub(crate) async fn build_project(
        &self,
        Parameters(args): Parameters<BuildProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let model = ferris_idea_core::read_project(&root, &files);
        let options = ferris_idea_core::buildtools::BuildOptions::load(&root);
        let chain = ferris_idea_core::buildtasks::build_project_chain(&root, &model, &options);
        let Some(last) = chain.last().map(|c| c.name.clone()) else {
            return Err(McpError::invalid_params(
                "the project has nothing to build: no Cargo, Maven, Gradle or Go module and no build task",
                None,
            ));
        };
        // Each step's folder, to name the files of its output relative to the workspace.
        let folders: std::collections::HashMap<String, String> = chain
            .iter()
            .map(|c| (c.name.clone(), c.cwd.clone().unwrap_or_default()))
            .collect();
        let configs = ferris_idea_core::RunConfigs {
            configs: chain,
            problems: Vec::new(),
        };
        if args.dry_run.unwrap_or(true) {
            let plan = ferris_idea_core::run_plan(&root, &configs, &last)
                .map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(serde_json::json!({ "dry_run": true, "would_run": plan }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let run_root = root.clone();
        let stop = CallStop::of_call();
        let flag = stop.flag.clone();
        let outcomes = tokio::task::spawn_blocking(move || {
            ferris_idea_core::run_config_until(&run_root, &configs, &last, flag)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        let success = !outcomes.is_empty() && outcomes.iter().all(|o| o.success());
        let mut problems = Vec::new();
        let mut more = 0;
        for o in &outcomes {
            let (found, extra) = build_errors::parse(&format!("{}\n{}", o.stdout, o.stderr));
            more += extra;
            for mut p in found {
                if problems.len() >= build_errors::MAX_PROBLEMS {
                    more += 1;
                    continue;
                }
                // A file of the workspace is named relative to it, as everywhere.
                if let Some(f) = &p.file {
                    let path = std::path::Path::new(f);
                    let absolute = if path.is_absolute() {
                        path.to_path_buf()
                    } else {
                        root.join(
                            folders
                                .get(&o.name)
                                .map(String::as_str)
                                .unwrap_or_default()
                                .replace("${workspace}", "."),
                        )
                        .join(path)
                    };
                    if let Ok(rel) = absolute
                        .canonicalize()
                        .unwrap_or(absolute.clone())
                        .strip_prefix(root.canonicalize().unwrap_or(root.clone()))
                    {
                        p.file = Some(rel.to_string_lossy().into_owned());
                    }
                }
                problems.push(p);
            }
        }
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "build_project",
                "runs": outcomes.iter().map(|o| serde_json::json!({"name": o.name, "exit_code": o.exit_code, "timed_out": o.timed_out})).collect::<Vec<_>>(),
            }),
        )?;
        json_result(serde_json::json!({
            "dry_run": false,
            "success": success,
            "problems": problems,
            "more": more,
            "runs": outcomes.into_iter().map(outcome_json).collect::<Vec<_>>(),
        }))
    }

    #[tool(
        description = "The selection of the editor that has the focus in the running Ferris IDEA window: `path` (workspace-relative), `start` and `end` as 0-based `line` and `character` (Unicode scalar values; the caret when nothing is selected), the selected `text` and how many `carets` the editor has (the selection is the primary caret's). Read only. Secrets in the text are masked as in the other reading tools (`masked` counts them). `selection` is null when no editor of a workspace file has the focus. Served by the window over HTTP; a server without a window (stdio) cannot see it."
    )]
    pub(crate) async fn editor_selection(
        &self,
        Parameters(_args): Parameters<EditorSelectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let Some(window) = self.window.clone() else {
            return Err(McpError::invalid_params(
                "no window: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); the editor's selection is served by the window's MCP server over HTTP",
                None,
            ));
        };
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.editor_selection(self.workspace.root().to_path_buf(), reply);
        let selection = answer
            .await
            .map_err(|_| McpError::internal_error("the window did not answer", None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        let root = self.canonical_root()?;
        // Only an editor of a file of this workspace is reported.
        let selection = selection.filter(|s| {
            s.path
                .canonicalize()
                .unwrap_or_else(|_| s.path.clone())
                .starts_with(&root)
        });
        let Some(s) = selection else {
            return json_result(serde_json::json!({ "selection": null }));
        };
        let (text, masked) = ferris_idea_ai::context::mask_secrets(&s.text);
        let path = s.path.canonicalize().unwrap_or_else(|_| s.path.clone());
        json_result(serde_json::json!({
            "selection": {
                "path": relative_to(&root, &path),
                "start": {"line": s.start_line, "character": s.start_character},
                "end": {"line": s.end_line, "character": s.end_character},
                "text": text,
                "carets": s.carets,
            },
            "masked": masked,
        }))
    }

    #[tool(
        description = "Change the run configurations of `.ferris-idea/run.toml` with the Edit Configurations dialog's validation. Operations: `add`, `update`, `copy`, `remove`, `move`, `save_temporary`; folders with `set_folder`, `rename_folder`, `remove_folder`; per-type defaults with `set_template` (never changes existing configurations). Reference IDE configurations (`idea_configs`) are read only. `before_launch` browser URLs must be http, https or a workspace `.html` file. A configuration with problems is refused and the file left unchanged; writes go to Local History. Dry run by default: returns the file as it would be written; dry_run=false needs the `run` and `write` rights and a trusted project."
    )]
    pub(crate) async fn run_configuration_edit(
        &self,
        Parameters(args): Parameters<RunConfigurationEditArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let bad = |m: String| McpError::invalid_params(m, None);
        let name = || {
            args.name
                .clone()
                .ok_or_else(|| bad(format!("{} needs `name`", args.operation)))
        };
        let file = root.join(ferris_idea_core::RUN_FILE);
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        let mut entries = ferris_idea_core::entries_of(&old).map_err(bad)?;
        // A configuration only the reference IDE's project files hold is read only (SPEC-0047 v7
        // behaviour 18); `add` of its name is the way to put one of run.toml in its place.
        if matches!(
            args.operation.as_str(),
            "update" | "copy" | "remove" | "move" | "set_folder"
        ) && let Some(n) = &args.name
            && let Some(why) = ferris_idea_core::idea_read_only_refusal(
                &root,
                n,
                entries.iter().any(|e| &e.config.name == n),
            )
        {
            return Err(bad(why));
        }
        let kind = || -> Result<ferris_idea_core::RunTemplate, McpError> {
            let key = args
                .kind
                .as_deref()
                .ok_or_else(|| bad(format!("{} needs `type`", args.operation)))?;
            ferris_idea_core::RunTemplate::from_key(key).ok_or_else(|| {
                bad(format!(
                    "unknown type {key}: {}",
                    ferris_idea_core::RunTemplate::ALL
                        .map(ferris_idea_core::RunTemplate::key)
                        .join(", ")
                ))
            })
        };
        let folder = || {
            args.folder
                .clone()
                .ok_or_else(|| bad(format!("{} needs `folder`", args.operation)))
        };
        let config = || -> Result<ferris_idea_core::RunConfig, McpError> {
            let mut value = match (&args.kind, &args.config) {
                // From a type (v3 behaviour 17): its command and a copy of its template, then
                // what `config` names.
                (Some(_), given) => {
                    let kind = kind()?;
                    let templates = ferris_idea_core::parse_run_templates(&old).templates;
                    let taken: Vec<String> =
                        entries.iter().map(|e| e.config.name.clone()).collect();
                    let base = kind.config_from(&taken, templates.get(&kind));
                    let mut value = serde_json::to_value(&base)
                        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                    match given {
                        None => {}
                        Some(serde_json::Value::Object(over)) => {
                            for (k, v) in over {
                                value[k.as_str()] = v.clone();
                            }
                        }
                        Some(_) => return Err(bad("config: an object is expected".into())),
                    }
                    value
                }
                (None, Some(value)) => value.clone(),
                (None, None) => return Err(bad(format!("{} needs `config`", args.operation))),
            };
            if let Some(line) = &args.command_line {
                let command = ferris_idea_core::split_command_line(line).map_err(bad)?;
                value["command"] = serde_json::json!(command);
            }
            serde_json::from_value(value).map_err(|e| bad(format!("config: {e}")))
        };
        let mut templates = None;
        let op = match args.operation.as_str() {
            "add" => Some(ferris_idea_core::RunEditOp::Add(config()?)),
            "update" => Some(ferris_idea_core::RunEditOp::Update(name()?, config()?)),
            "copy" => Some(ferris_idea_core::RunEditOp::Copy(
                name()?,
                args.new_name.clone(),
            )),
            "remove" => Some(ferris_idea_core::RunEditOp::Remove(name()?)),
            "move" => Some(ferris_idea_core::RunEditOp::Move(
                name()?,
                args.by.ok_or_else(|| bad("move needs `by`".into()))?,
            )),
            "save_temporary" => {
                let wanted = name()?;
                let temporary = ferris_idea_ai::live::Live::global().temporary_runs(&root);
                let c = temporary
                    .into_iter()
                    .find(|c| c.name == wanted)
                    .ok_or_else(|| bad(format!("no temporary configuration {wanted}")))?;
                Some(ferris_idea_core::RunEditOp::SaveTemporary(c))
            }
            "set_folder" => Some(ferris_idea_core::RunEditOp::SetFolder(
                name()?,
                args.folder.clone().filter(|f| !f.is_empty()),
            )),
            "rename_folder" => Some(ferris_idea_core::RunEditOp::RenameFolder(
                folder()?,
                args.new_name
                    .clone()
                    .ok_or_else(|| bad("rename_folder needs `new_name`".into()))?,
            )),
            "remove_folder" => Some(ferris_idea_core::RunEditOp::RemoveFolder(folder()?)),
            "set_template" => {
                let template: ferris_idea_core::TypeTemplate = match &args.template {
                    None | Some(serde_json::Value::Null) => Default::default(),
                    Some(value) => serde_json::from_value(value.clone())
                        .map_err(|e| bad(format!("template: {e}")))?,
                };
                templates = Some(std::collections::BTreeMap::from([(kind()?, template)]));
                None
            }
            other => {
                return Err(bad(format!(
                    "unknown operation {other}: add, update, copy, remove, move, save_temporary, set_folder, rename_folder, remove_folder or set_template"
                )));
            }
        };
        let made = match op {
            Some(op) => ferris_idea_core::apply_op(&mut entries, op).map_err(bad)?,
            None => args.kind.clone().unwrap_or_default(),
        };
        let new = ferris_idea_core::rewrite_run_file(&old, &entries, templates.as_ref())
            .map_err(|p| bad(format!("not written: {}", p.join("; "))))?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "name": made,
                "would_write": new,
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        // `.ferris-idea/run.toml` is a file of the project (SPEC-0053 v8 behaviour 13).
        self.require(ferris_idea_core::Grant::Write).await?;
        self.require_trusted()?;
        let changed = ferris_idea_core::save_run_file(&root, &entries, templates.as_ref())
            .map_err(|p| bad(format!("not written: {}", p.join("; "))))?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "run_configuration_edit",
                "operation": args.operation,
                "name": made,
            }),
        )?;
        json_result(serde_json::json!({
            "dry_run": false,
            "name": made,
            "changed": changed,
        }))
    }

    #[tool(
        description = "Run one program with arguments in the workspace (no shell). Dry run unless `dry_run` false, which needs the `run` right and returns exit code, timeout flag, stdout/stderr (each capped at 256 KiB) and duration. The timeout ends the whole process group. Logged. `env_from_vault` is refused: run_command runs outside the sandbox and vault values go only to processes in it; a hosted agent's `env_from_vault` takes them."
    )]
    pub(crate) async fn run_command(
        &self,
        Parameters(args): Parameters<RunCommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.command.is_empty() || args.command[0].trim().is_empty() {
            return Err(McpError::invalid_params("the command is empty", None));
        }
        let root = self.workspace.root().to_path_buf();
        if let Some(cwd) = &args.cwd {
            let dir = self.resolve(cwd)?;
            if !dir.is_dir() {
                return Err(McpError::invalid_params(
                    format!("{cwd} is not a directory"),
                    None,
                ));
            }
        }
        let timeout = args.timeout.unwrap_or(120).clamp(1, 600);
        vault_tools::check_env_from_vault(&args.env_from_vault)?;
        // Vault values go only to processes in the sandbox (`SPEC-0353` v8 behaviour 12, the
        // Project Owner's decision D-3 of 2026-12-10); this program would run outside it.
        if !args.env_from_vault.is_empty() {
            return Err(McpError::invalid_params(
                "refused: run_command runs outside the sandbox, and vault values go only to processes in it; give the handles to a hosted agent's env_from_vault (agent_create), which runs in the sandbox. Nothing ran and nobody was asked.",
                None,
            ));
        }
        let config = ferris_idea_core::RunConfig {
            name: "run_command".into(),
            command: args.command.clone(),
            cwd: args.cwd.clone(),
            env: Default::default(),
            kind: ferris_idea_core::RunKind::Run,
            report: None,
            report_file: None,
            before: Vec::new(),
            timeout: Some(timeout),
            url: None,
            folder: None,
            allow_multiple: false,
            before_launch: Vec::new(),
            verbatim: false,
            http: None,
        };
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_run": { "command": args.command, "cwd": args.cwd.unwrap_or_else(|| ".".into()), "timeout": timeout },
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let configs = ferris_idea_core::RunConfigs {
            configs: vec![config],
            problems: Vec::new(),
        };
        let run_root = root.clone();
        let stop = CallStop::of_call();
        let flag = stop.flag.clone();
        let mut outcomes = tokio::task::spawn_blocking(move || {
            ferris_idea_core::run_config_until(&run_root, &configs, "run_command", flag)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        let outcome = outcomes.remove(0);
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "run_command",
                "command": args.command,
                "cwd": args.cwd,
                "exit_code": outcome.exit_code,
                "timed_out": outcome.timed_out,
            }),
        )?;
        json_result(outcome_json(outcome))
    }

    #[tool(
        description = "Run configuration types contributed by plugins: per type its plugin, whether the user granted the plugin `suggest-commands` (without it the plugin is not asked), and — when granted — the checked suggestions with exact `program`, `args` (passed as a list, no shell, no variable expansion), `cwd` (relative to the workspace), `env`, the run configuration name and `always_allowed` (the user allowed exactly this command in this workspace), plus why suggestions were dropped. Run one with `run_plugin_configuration`. Fields: per type the plugin file, plugin name, type id and title."
    )]
    pub(crate) async fn plugin_run_configurations(&self) -> Result<CallToolResult, McpError> {
        let allowances = self.plugin_run_allowances();
        let types = tokio::task::spawn_blocking({
            let server = self.clone();
            move || server.plugin_run_types()
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let list: Vec<serde_json::Value> = types
            .iter()
            .map(|t| {
                let commands: Vec<serde_json::Value> = t
                    .commands
                    .iter()
                    .map(|c| {
                        let mut v = serde_json::json!(c);
                        v["config_name"] = t.config_name(c).into();
                        v["always_allowed"] = allowances.allows(&t.allowance(c)).into();
                        v
                    })
                    .collect();
                serde_json::json!({
                    "plugin": t.plugin, "plugin_name": t.plugin_name, "type": t.kind,
                    "title": t.title, "granted": t.granted, "commands": commands,
                    "problems": t.problems,
                })
            })
            .collect();
        json_result(serde_json::json!({
            "types": list,
            "permissions_file": allowances.file.map(|f| f.display().to_string()),
            "permissions_problem": allowances.problem,
        }))
    }

    #[tool(
        description = "Run a command suggested by a plugin's run configuration type. Dry run by default: returns the exact program, arguments (a list: no shell, no variable expansion), folder and environment. dry_run=false runs it only when the user granted the plugin `suggest-commands`, granted agents the `run` right and chose \"Always Allow in This Workspace\" for exactly this command in Ferris IDEA's Run dialog — an agent cannot confirm in the user's place. Every run is logged. Result: Answers like `run_command`."
    )]
    pub(crate) async fn run_plugin_configuration(
        &self,
        Parameters(args): Parameters<RunPluginConfigurationArgs>,
    ) -> Result<CallToolResult, McpError> {
        let types = tokio::task::spawn_blocking({
            let server = self.clone();
            move || server.plugin_run_types()
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let Some(t) = types
            .iter()
            .find(|t| t.plugin == args.plugin && t.kind == args.kind)
        else {
            return Err(McpError::invalid_params(
                format!(
                    "no run configuration type `{}` of plugin `{}` (see plugin_run_configurations)",
                    args.kind, args.plugin
                ),
                None,
            ));
        };
        if !t.granted {
            return Err(McpError::invalid_params(
                format!(
                    "not allowed: the user has not granted {} the permission `suggest-commands` (Settings › Plugins)",
                    t.plugin_name
                ),
                None,
            ));
        }
        let Some(command) = t.commands.iter().find(|c| c.name == args.name) else {
            return Err(McpError::invalid_params(
                format!(
                    "{} suggests no command `{}`{}",
                    t.plugin_name,
                    args.name,
                    if t.problems.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", t.problems.join("; "))
                    }
                ),
                None,
            ));
        };
        let timeout = args.timeout.unwrap_or(120).clamp(1, 600);
        let allowances = self.plugin_run_allowances();
        let allowed = allowances.allows(&t.allowance(command));
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_run": {
                    "name": t.config_name(command), "program": command.program,
                    "args": command.args, "cwd": command.cwd, "env": command.env,
                    "timeout": timeout,
                },
                "always_allowed": allowed,
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        if !allowed {
            return Err(McpError::invalid_params(
                format!(
                    "not allowed: the user has not confirmed this command for this workspace. Only the user can: run \"{}\" from the Run dialog in Ferris IDEA and choose \"Always Allow in This Workspace\". Use dry_run to see the command.{}",
                    t.config_name(command),
                    allowances
                        .problem
                        .map(|p| format!(" (The permissions file could not be used: {p})"))
                        .unwrap_or_default()
                ),
                None,
            ));
        }
        let root = self.workspace.root().to_path_buf();
        let mut config = t.run_config(command);
        config.timeout = Some(timeout);
        let name = config.name.clone();
        let configs = ferris_idea_core::RunConfigs {
            configs: vec![config],
            problems: Vec::new(),
        };
        let run_root = root.clone();
        let stop = CallStop::of_call();
        let flag = stop.flag.clone();
        let mut outcomes = tokio::task::spawn_blocking(move || {
            ferris_idea_core::run_config_until(&run_root, &configs, &name, flag)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        let outcome = outcomes.remove(0);
        let mut argv = vec![command.program.clone()];
        argv.extend(command.args.iter().cloned());
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "run_plugin_configuration",
                "plugin": t.plugin,
                "type": t.kind,
                "name": command.name,
                "command": argv,
                "cwd": command.cwd,
                "exit_code": outcome.exit_code,
                "timed_out": outcome.timed_out,
            }),
        )?;
        json_result(outcome_json(outcome))
    }

    #[tool(
        description = "Forget the user's \"Always Allow in This Workspace\" for commands suggested by a plugin: all of the plugin's commands in this workspace, or only those of `type` and `name`. Answers how many were forgotten. Allowing is left to the user."
    )]
    pub(crate) async fn revoke_plugin_run_permission(
        &self,
        Parameters(args): Parameters<RevokePluginRunPermissionArgs>,
    ) -> Result<CallToolResult, McpError> {
        // The permissions are the user's own settings (SPEC-0053 v8 behaviour 12).
        self.require(ferris_idea_core::Grant::Settings).await?;
        let Some(file) = self.plugin_run_file.as_deref() else {
            return json_result(serde_json::json!({ "revoked": 0 }));
        };
        let revoked = ferris_idea_plugins::revoke(
            file,
            self.workspace.root(),
            &args.plugin,
            args.kind.as_deref(),
            args.name.as_deref(),
        )
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "revoked": revoked }))
    }

    #[tool(
        description = "Send one request of a `.http` file. Dry run by default: returns the resolved request with `< path` body files read in (workspace only). dry_run=false sends it (needs the `http` right; refused while `{{names}}` are unresolved, a body file is refused, a header or URL contains a line break, or the environment is ambiguous). gzip/deflate bodies are decoded (`decoded`). Cookies of earlier responses of this server are sent (in memory only, RFC 6265; `http_cookies`, `clear_http_cookies`); cross-origin redirects drop hand-written credentials and cookies; https-to-http redirects are not followed. A header value may hold `{{vault:<handle>}}` (entry with use `http` and the URL's host): put in only when sent, after the person approves it in the window, over https or to localhost, without following redirects; you never see it, echoes are redacted. A response handler (`> {% … %}`, `> file.js`) runs only when a person approved its script for this project in the window: `script` reports `needs approval` (agents cannot approve), or the approved script's tests, log and changed globals, which later requests resolve `{{name}}` from. Logged without headers, body or private values. It returns status, headers, body text (capped at 256 KiB), size, final URL, redirects, time and `notes`."
    )]
    pub(crate) async fn send_http_request(
        &self,
        Parameters(args): Parameters<SendHttpRequestArgs>,
    ) -> Result<CallToolResult, McpError> {
        let file = self.resolve(&args.path)?;
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let parsed = ferris_idea_http::parse(&text);
        let index = match args.request.trim().parse::<usize>() {
            Ok(n) if n >= 1 && n <= parsed.requests.len() => Some(n - 1),
            _ => parsed
                .requests
                .iter()
                .position(|r| r.name.as_deref() == Some(args.request.trim())),
        };
        let Some(index) = index else {
            return Err(McpError::invalid_params(
                format!("no request {} in {}", args.request, args.path),
                None,
            ));
        };
        // The dry run too: what it shows is what would be sent (SPEC-0102 v5 behaviour 4).
        let env = self.http_variables(
            &file,
            &parsed,
            Some(index),
            args.environment.as_deref(),
            args.env,
        )?;
        let requests = ferris_idea_http::resolve(&parsed, &env.vars);
        let mut request = requests[index].clone();
        // `{{vault:<handle>}}` in a header value is put in place only when it is sent (SPEC-0353
        // v3 behaviour 12b).
        let vaulted = vault_tools::take_vault_marks(&mut request)?;
        let raw = &parsed.requests[index];
        let (settings, mut notes) = (raw.settings.clone(), raw.notes.clone());
        // Bodies from files, form bodies and multipart line ends (SPEC-0046 behaviours 2, 11).
        let dir = file.parent().unwrap_or(self.workspace.root());
        let body = if request.unresolved.is_empty() {
            ferris_idea_http::finish_body(&mut request, dir, self.workspace.root())
        } else {
            Ok(())
        };
        if args.dry_run.unwrap_or(true) {
            // The dry run shows private values masked (SPEC-0102 v3 behaviour 5).
            let (mut readable, mut masked) = self.readable_resolve(&parsed, &env);
            let used = masked.swap_remove(index);
            let (mut shown, not_sent) = if used.is_empty() {
                (request, body.err())
            } else {
                let mut shown = readable.swap_remove(index);
                vault_tools::take_vault_marks(&mut shown)?;
                let read = if shown.unresolved.is_empty() {
                    ferris_idea_http::finish_body(&mut shown, dir, self.workspace.root())
                } else {
                    Ok(())
                };
                (shown, read.err())
            };
            let truncated = cap(&mut shown.body);
            let mut shown = serde_json::json!(shown);
            if !used.is_empty() {
                shown["masked"] = serde_json::json!(used);
                let names: Vec<String> = used.into_iter().collect();
                self.log_masked("send_http_request", &names);
            }
            return json_result(serde_json::json!({
                "dry_run": true,
                "request": shown,
                "body_truncated": truncated,
                "settings": settings,
                "notes": notes,
                "not_sent": not_sent,
                "script": self
                    .handler_state(&file, raw)
                    .map_or(serde_json::Value::Null, |h| h.json()),
            }));
        }
        if !request.unresolved.is_empty() {
            return Err(McpError::invalid_params(
                format!(
                    "not sent: unresolved names {}",
                    request.unresolved.join(", ")
                ),
                None,
            ));
        }
        body.map_err(|e| McpError::invalid_params(format!("not sent: {e}"), None))?;
        self.require(ferris_idea_core::Grant::Http).await?;
        // What the log in the project may show: no user information, no private environment value
        // (SPEC-0053 behaviour 5, SPEC-0102 behaviour 5).
        // The environment used, also when it was not named (SPEC-0102 v5 behaviour 4).
        let private = env
            .environment
            .as_deref()
            .map(|name| {
                ferris_idea_http::load_environments(dir, self.workspace.root()).private(name)
            })
            .unwrap_or_default();
        // Values that scripts set (tokens from a login, SPEC-0046 v7 behaviour 13) are kept out
        // of the log like private ones.
        let mut private = private;
        for (k, v) in self.http_session.globals() {
            private.entry(format!("global:{k}")).or_insert(v);
        }
        let (method, url) = (request.method.clone(), request.url.clone());
        // Each vault value after the scope check and the person's approval; such a request
        // follows no redirect (SPEC-0353 v3 behaviour 12b).
        if vaulted {
            self.vault_fill_headers(&mut request).await?;
            notes.push(
                "a header holds a value from the vault, so redirects are not followed".into(),
            );
        }
        let options = ferris_idea_http::SendOptions {
            timeout: settings.timeout_secs.map_or(
                ferris_idea_http::DEFAULT_TIMEOUT,
                std::time::Duration::from_secs,
            ),
            follow_redirects: !settings.no_redirect && !vaulted,
            accept_codings: true,
        };
        // Cookies of this server's earlier responses (SPEC-0046 v7 behaviour 14).
        let jar = self.http_session.cookies.clone();
        let result = tokio::task::spawn_blocking(move || {
            ferris_idea_http::send_with_cookies(&request, &options, &jar)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        let status = result.as_ref().ok().map(|r| r.status);
        // The response handler: run when a person approved it, else reported (behaviour 13).
        let script = match (&result, self.handler_state(&file, raw)) {
            (Ok(response), Some(state)) => Some(self.run_handler(state, response).await?),
            (Err(_), Some(state)) => Some(state.json()),
            _ => None,
        };
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "send_http_request",
                "method": method,
                "url": ferris_idea_http::mask_for_log(&url, &private),
                "status": status,
                "error": result
                    .as_ref()
                    .err()
                    .map(|e| ferris_idea_http::mask_for_log(&e.to_string(), &private)),
                "script": script.as_ref().map(|s| s["status"].clone()),
            }),
        )?;
        let response = result.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let mut body = response.text.clone().unwrap_or_default();
        let truncated = cap(&mut body);
        notes.extend(response.notes.iter().cloned());
        json_result(serde_json::json!({
            "script": script,
            "dry_run": false,
            "status": response.status,
            "reason": response.reason,
            "headers": response.headers,
            "body": response.text.as_ref().map(|_| body),
            "body_truncated": truncated,
            "size": response.size,
            "decoded": response.decoded,
            "url": response.url,
            "redirects": response.redirects,
            "millis": response.millis,
            "notes": notes,
        }))
    }
}
