//! The project lifecycle tools of the MCP server: closing the project, quitting the IDE and the
//! trust of a project (`project_trust`, `trust_project`, `revoke_project_trust`). Their own tool
//! router and their own rows of the effects table, the open-files list, the groups and the sources
//! of untrusted text: `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change
//! (ROADMAP M8.8).

use crate::effects::{Change, Dry, QUIT, TRUST, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("close_project", &[Change::Files, Change::Ide], Dry::DryRun(true), &[], &[WRITE, QUIT]),
    tool("project_trust", &[], Dry::None, &[], &[]),
    tool("quit_ide", &[Change::Files, Change::Ide], Dry::None, &[], &[WRITE, QUIT]),
    tool("revoke_project_trust", &[Change::Settings], Dry::None, &[], &[TRUST]),
    tool("trust_project", &[Change::Settings], Dry::DryRun(true), &[], &[TRUST]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    ("close_project", "the window's own close step"),
    ("quit_ide", "the window's own quit step"),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("close_project", Group::Ide),
    ("project_trust", Group::Ide),
    ("quit_ide", Group::Ide),
    ("revoke_project_trust", Group::Ide),
    ("trust_project", Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("close_project", &[]),
    ("project_trust", &[]),
    ("quit_ide", &[]),
    ("revoke_project_trust", &[]),
    ("trust_project", &[]),
];

/// Arguments of `project_trust` and `revoke_project_trust` (`SPEC-0278`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TrustPathArgs {
    /// Folder to check or revoke (default the workspace root).
    pub path: Option<String>,
}

/// Arguments of `trust_project` (`SPEC-0278` behaviour 13).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TrustProjectArgs {
    /// Folder to trust (default the workspace root).
    pub path: Option<String>,
    /// `project` (default) trusts the folder; `folder` trusts its parent folder and every project
    /// in it.
    pub scope: Option<String>,
    /// Dry run (default true); false needs the user-granted `trust` right.
    pub dry_run: Option<bool>,
}

/// Arguments of `quit_ide` (`SPEC-0261` v2 behaviour 7).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct QuitIdeArgs {
    /// With unsaved files or running work: `ask` (default: report, do nothing), `save_all`,
    /// `discard` (quit without saving) or `cancel`.
    pub pending: Option<String>,
    /// Only report the pending work, never quit (default false).
    pub check_only: Option<bool>,
}

/// Arguments of `close_project` (`SPEC-0094` v3 behaviour 10).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CloseProjectArgs {
    /// `this` (default: this workspace's window), `others` (every other project window) or `all`.
    pub scope: Option<String>,
    /// Dry run (default true); false needs `quit`.
    pub dry_run: Option<bool>,
    /// With unsaved files or running work: `refuse` (default), `save_all` (needs `write` too) or
    /// `discard`.
    pub pending: Option<String>,
    /// With agents at work: `stop` ends them. Only the person keeps them running, in the window.
    pub agents: Option<String>,
}

#[tool_router(router = project_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Close project windows: this one (default), `others` or `all`. Dry run by default: lists what would close with `unsaved` files and `running` work. dry_run=false needs the `quit` right; with unsaved files or running work nothing closes unless `pending` is `save_all` (needs `write`) or `discard` (changes lost, programs end), and with `agents` at work only with agents=stop. Logged. Served by the window over HTTP only."
    )]
    async fn close_project(
        &self,
        Parameters(args): Parameters<CloseProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let Some(window) = self.window.clone() else {
            return Err(invalid(
                "no window: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); use its MCP server over HTTP".into(),
            ));
        };
        let scope = args.scope.clone().unwrap_or_else(|| "this".into());
        if !matches!(scope.as_str(), "this" | "others" | "all") {
            return Err(invalid(format!(
                "unknown scope `{scope}` (this, others, all)"
            )));
        }
        let pending = args.pending.as_deref().unwrap_or("refuse");
        if !matches!(pending, "refuse" | "save_all" | "discard") {
            return Err(invalid(format!(
                "unknown pending `{pending}` (refuse, save_all, discard)"
            )));
        }
        match args.agents.as_deref() {
            None | Some("stop") => {}
            // SPEC-0393 behaviour 5: an agent that goes on unseen is the person's decision.
            Some("keep") => {
                return Err(invalid(
                    "agents=keep is reserved for the user: only the person lets agents go on without a window, in the question the window asks; nothing was closed".into(),
                ));
            }
            Some(other) => {
                return Err(invalid(format!("unknown agents `{other}` (stop)")));
            }
        }
        let root = self.workspace.root().to_path_buf();
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.close_plan(root.clone(), scope.clone(), reply);
        let plan = answer
            .await
            .map_err(|_| {
                McpError::internal_error("the window did not report what would close", None)
            })?
            .map_err(invalid)?;
        if plan.projects.is_empty() {
            return Err(invalid(format!(
                "nothing to close: scope `{scope}` needs more than one open project window"
            )));
        }
        let agents = !plan.agents.is_empty();
        // Agents have an answer of their own (SPEC-0393 behaviour 32).
        let busy = !plan.unsaved.is_empty() || plan.running.len() > plan.agents.len();
        let report = |note: &str| {
            json_result(serde_json::json!({
                "closed": false, "dry_run": args.dry_run.unwrap_or(true), "scope": scope,
                "projects": plan.projects, "unsaved": plan.unsaved, "running": plan.running,
                "agents": plan.agents, "note": note,
            }))
        };
        if args.dry_run.unwrap_or(true) {
            return report("dry run: nothing was closed; call with dry_run=false to close");
        }
        self.require(ferris_idea_core::Grant::Quit).await?;
        if agents && args.agents.is_none() {
            return report(
                "nothing was closed: agents are at work; call again with agents=stop to end them (only the user keeps them running, in the window)",
            );
        }
        let mode = if !busy && !agents {
            window::QuitMode::IfNothingPending
        } else if !busy {
            // The agents alone are pending, and they have their answer.
            window::QuitMode::StopAgents
        } else {
            match pending {
                "save_all" => {
                    self.require(ferris_idea_core::Grant::Write).await?;
                    window::QuitMode::SaveAll
                }
                "discard" => window::QuitMode::Discard,
                _ => {
                    return report(
                        "nothing was closed: files are unsaved or work is running; call again with pending=save_all or discard",
                    );
                }
            }
        };
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "close_project", "scope": scope, "pending": pending, "projects": plan.projects, "unsaved": plan.unsaved, "running": plan.running, "agents": args.agents}),
        )?;
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.close_projects(plan.projects.clone(), mode, reply);
        match answer.await {
            Ok(Ok(())) => json_result(serde_json::json!({
                "closed": true,
                "projects": plan.projects,
                "saved": if mode == window::QuitMode::SaveAll { plan.unsaved.clone() } else { Vec::new() },
                "discarded": if mode == window::QuitMode::Discard { plan.unsaved.clone() } else { Vec::new() },
                "stopped": plan.running,
            })),
            Ok(Err(why)) => Err(invalid(format!("not closed: {why}"))),
            Err(_) => Err(McpError::internal_error(
                "the window did not answer the close request",
                None,
            )),
        }
    }

    #[tool(
        description = "Quit the running Ferris IDEA window; always needs the `quit` right. With nothing unsaved or running it quits at once; otherwise it only lists `unsaved` files and `running` work unless `pending` says what to do: `save_all` (also needs `write`), `discard` (quits without saving) or cancel. Running configurations are stopped. `check_only` only reports. Window (HTTP) only; over stdio use `ferris-idea quit`."
    )]
    async fn quit_ide(
        &self,
        Parameters(args): Parameters<QuitIdeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let Some(window) = self.window.clone() else {
            return Err(invalid(
                "no window to quit: this MCP server runs without the Ferris IDEA window (stdio, `ferris-idea mcp`); quit the window with `ferris-idea quit` or through its MCP server over HTTP".into(),
            ));
        };
        let choice = args.pending.as_deref().unwrap_or("ask");
        if !matches!(choice, "ask" | "save_all" | "discard" | "cancel") {
            return Err(invalid(format!(
                "unknown pending `{choice}` (ask, save_all, discard, cancel)"
            )));
        }
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.pending_work(reply);
        let work = answer
            .await
            .map_err(|_| McpError::internal_error("the window did not report its work", None))?;
        let options: &[&str] = if work.is_empty() {
            &[]
        } else {
            &["save_all", "discard", "cancel"]
        };
        let report = |note: &str| {
            json_result(serde_json::json!({
                "quit": false, "unsaved": work.unsaved, "running": work.running,
                "options": options, "note": note,
            }))
        };
        if args.check_only.unwrap_or(false) {
            return report("check only: nothing was done");
        }
        let mode = if work.is_empty() {
            // Quitting closes the user's windows: it needs the right also with nothing pending
            // (SPEC-0261 v8 behaviour 8).
            self.require(ferris_idea_core::Grant::Quit).await?;
            window::QuitMode::IfNothingPending
        } else {
            match choice {
                "save_all" => {
                    self.require(ferris_idea_core::Grant::Quit).await?;
                    self.require(ferris_idea_core::Grant::Write).await?;
                    window::QuitMode::SaveAll
                }
                "discard" => {
                    self.require(ferris_idea_core::Grant::Quit).await?;
                    window::QuitMode::Discard
                }
                "cancel" => return report("cancelled: nothing was done"),
                _ => {
                    return report(
                        "nothing was done: files are unsaved or work is running; call again with pending=save_all, discard or cancel",
                    );
                }
            }
        };
        if !work.is_empty() {
            let root = self.workspace.root().to_path_buf();
            self.log(
                &root,
                serde_json::json!({"time": unix_time(), "tool": "quit_ide", "pending": choice, "unsaved": work.unsaved, "running": work.running}),
            )?;
        }
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.quit(mode, reply);
        match answer.await {
            Ok(Ok(())) => json_result(serde_json::json!({
                "quit": true,
                "saved": if mode == window::QuitMode::SaveAll { work.unsaved.clone() } else { Vec::new() },
                "discarded": if mode == window::QuitMode::Discard { work.unsaved.clone() } else { Vec::new() },
                "stopped": work.running,
            })),
            Ok(Err(why)) => Err(invalid(format!("not quit: {why}"))),
            Err(_) => Err(McpError::internal_error(
                "the window did not answer the quit request",
                None,
            )),
        }
    }

    #[tool(
        description = "Whether the workspace (or `path`) is trusted to run its code, and through what (a remembered project or folder, FERRIS_IDEA_TRUST_PROJECTS, --trust); whether safe mode is enforced in this process; what in the project would run code; what safe mode blocks; the remembered trusted locations and the trust file. Untrusted projects are in safe mode: files can be read and edited, but build scripts, build-tool sync, run configurations, tests and tasks do not run. Code: build files, run configurations."
    )]
    async fn project_trust(
        &self,
        Parameters(args): Parameters<TrustPathArgs>,
    ) -> Result<CallToolResult, McpError> {
        let target = self.trust_target(args.path.as_deref())?;
        let settings = self.trust_settings();
        let status = settings.status(&target);
        let locations = settings.locations().unwrap_or_default();
        json_result(serde_json::json!({
            "path": status.path,
            "trusted": status.trusted,
            "source": status.source,
            "describe": status.source.as_ref().map(|s| s.describe()),
            "safe_mode": !status.trusted,
            "enforced": settings.enforced,
            "problem": status.problem,
            "findings": ferris_idea_core::trust::findings(&target),
            "safe_mode_blocks": [
                "build scripts and procedural macros (language servers start without build execution, or not at all)",
                "build-tool sync (Maven and Gradle dependency resolution)",
                "run configurations, tests, tasks, profiling and debugging",
                "ESLint and Prettier from the project's node_modules",
                "installing packages into the project's environment",
                "programs an agent starts: commands, terminals, containers, clusters, remote hosts",
            ],
            "locations": locations,
            "file": settings.file,
        }))
    }

    #[tool(
        description = "Trust a project so its code may run (build scripts, build-tool sync, run configurations, tests, tasks). Guarded: Dry run by default: only reports what would be trusted and what would then run; dry_run=false needs the `trust` right the user grants for this workspace in their own settings folder, and is logged. scope `project` (default) trusts the folder, `folder` its parent folder with every project in it. Never trust a project you have not been told to trust."
    )]
    async fn trust_project(
        &self,
        Parameters(args): Parameters<TrustProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::trust::TrustKind;
        let target = self.trust_target(args.path.as_deref())?;
        let (kind, location) = match args.scope.as_deref().unwrap_or("project") {
            "project" => (TrustKind::Project, target.clone()),
            "folder" => (
                TrustKind::Folder,
                target
                    .parent()
                    .filter(|p| p.parent().is_some())
                    .ok_or_else(|| {
                        McpError::invalid_params("the folder has no parent to trust", None)
                    })?
                    .to_path_buf(),
            ),
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown scope {other:?}; use project or folder"),
                    None,
                ));
            }
        };
        let findings = ferris_idea_core::trust::findings(&target);
        let before = self.trust_settings().status(&target);
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_trust": {
                    "path": ferris_idea_core::verbatim::shown(&location),
                    "kind": kind,
                },
                "already_trusted": before.trusted,
                "would_run": findings,
            }));
        }
        self.require(ferris_idea_core::Grant::Trust).await?;
        let file = self.trust_file()?;
        let mut entry = ferris_idea_core::trust::add_location(&file, &location, kind)
            .map_err(|e| McpError::internal_error(e, None))?;
        // Shown without Windows' `\\?\` prefix; the trust file keeps the full path (SPEC-0207 v2
        // behaviour 3b).
        entry.path = ferris_idea_core::verbatim::simplified(&entry.path);
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(),
                "tool": "trust_project",
                "path": entry.path,
                "kind": entry.kind,
            }),
        )?;
        // Language servers start again with full options (SPEC-0278 behaviour 13).
        let restarted = ferris_idea_languages::pool::restart_root(&target);
        json_result(serde_json::json!({
            "trusted": entry,
            "file": ferris_idea_core::verbatim::shown(&file),
            "language_servers_restarted": restarted,
        }))
    }

    #[tool(
        description = "Remove a remembered trusted location (the workspace root by default), putting its projects back into safe mode. Needs the `trust` right, because it changes the user's trust file. Says when the path stays trusted through a parent folder, the environment or --trust. Logged."
    )]
    async fn revoke_project_trust(
        &self,
        Parameters(args): Parameters<TrustPathArgs>,
    ) -> Result<CallToolResult, McpError> {
        // The trust file is the user's (SPEC-0278 v2 behaviour 14).
        self.require(ferris_idea_core::Grant::Trust).await?;
        let target = self.trust_target(args.path.as_deref())?;
        let file = self.trust_file()?;
        let removed = ferris_idea_core::trust::remove_location(&file, &target)
            .map_err(|e| McpError::internal_error(e, None))?;
        if removed {
            self.log(
                self.workspace.root(),
                serde_json::json!({
                    "time": unix_time(),
                    "tool": "revoke_project_trust",
                    "path": target,
                }),
            )?;
            ferris_idea_languages::pool::restart_root(&target);
        }
        let after = self.trust_settings().status(&target);
        json_result(serde_json::json!({
            "removed": removed,
            "trusted": after.trusted,
            "still_trusted_through": after.source.as_ref().map(|s| s.describe()),
        }))
    }
}
