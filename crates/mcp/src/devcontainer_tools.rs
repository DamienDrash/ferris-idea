//! MCP tools of `SPEC-0371` behaviours 24–28: `devcontainer_plan` reads the project's
//! `devcontainer.json` into its plan (refusals, ignored properties, loosened hardening),
//! `devcontainer_up` starts the workspace fresh and `devcontainer_down` removes it. Starting and
//! stopping default to a dry run; for real they need the `run` right and a trusted project, since
//! the lifecycle commands are project code, and they are logged. The person's switches are read
//! from their settings folder and never set here (behaviour 27). Its own tool router and rows of
//! the effects table ([`TOOL_EFFECTS`]): `build.rs` finds both (ADR-0035).

use std::path::{Path, PathBuf};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_containers::devcontainer::private::Network;
use ferris_idea_containers::devcontainer::up::{Isolation, UpError, container_name, down, up};
use ferris_idea_containers::devcontainer::{
    FEATURES_FILE, HARDENING_FILE, Plan, Switches, find_configs, plan, read_registries,
    read_switches,
};

use crate::effects::{Change, Dry, RUN, Reach, TRUSTED, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// Rows of the effects table (`SPEC-0053` v8 behaviour 13): starting and stopping change the
/// engine's containers; the plan only reads.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("devcontainer_down", &[Change::Processes], Dry::DryRun(true), &[Reach::Network], &[RUN]),
    tool("devcontainer_plan", &[], Dry::None, &[], &[]),
    tool("devcontainer_up", &[Change::Processes], Dry::DryRun(true), &[Reach::Network], &[RUN, TRUSTED]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("devcontainer_down", crate::groups::Group::Containers),
    ("devcontainer_plan", crate::groups::Group::Containers),
    ("devcontainer_up", crate::groups::Group::Containers),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// the project's `devcontainer.json`, and the output of the lifecycle commands.
#[rustfmt::skip]
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("devcontainer_down", &[crate::untrusted::Source::Files]),
    ("devcontainer_plan", &[crate::untrusted::Source::Files]),
    ("devcontainer_up", &[crate::untrusted::Source::Files, crate::untrusted::Source::Process]),
];

/// Arguments of `devcontainer_plan`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevcontainerPlanArgs {
    /// The `devcontainer.json`, relative to the project; default the first found.
    pub config: Option<String>,
}

/// Arguments of `devcontainer_up` and `devcontainer_down`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevcontainerRunArgs {
    /// The `devcontainer.json`, relative to the project; default the first found.
    pub config: Option<String>,
    /// `devcontainer_up` only: `prefer` (default: gVisor when the engine offers it) or `gvisor`
    /// (no start without it).
    pub isolation: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

fn invalid(e: impl ToString) -> McpError {
    McpError::invalid_params(e.to_string(), None)
}

/// The project's files relative to `root`, for answers.
fn relative(root: &Path, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .map(|f| f.strip_prefix(root).unwrap_or(f).display().to_string())
        .collect()
}

impl IdeServer {
    /// The person's switch file or feature allow list: in their settings folder, beside their
    /// trust file (`SPEC-0278`); never a file inside the workspace (behaviours 26 and 35).
    fn devcontainer_settings_file(&self, name: &str) -> Option<PathBuf> {
        let dir = self.trust_settings().file?.parent()?.to_path_buf();
        let file = dir.join(name);
        let root = self.workspace.root().canonicalize().ok()?;
        let resolved = dir.canonicalize().unwrap_or(dir);
        (!resolved.starts_with(&root)).then_some(file)
    }

    /// The plan of the chosen file with the person's switches, and the files found.
    fn devcontainer_plan_of(&self, config: Option<&str>) -> Result<(Plan, Vec<PathBuf>), McpError> {
        let root = self.workspace.root();
        let found = find_configs(root);
        let chosen = match config {
            None => found.first().cloned().ok_or_else(|| {
                invalid("no devcontainer.json in .devcontainer/, .devcontainer.json or .devcontainer/<folder>/")
            })?,
            Some(c) => {
                let wanted = root.join(c).canonicalize().ok();
                found
                    .iter()
                    .find(|f| f.canonicalize().ok() == wanted && wanted.is_some())
                    .cloned()
                    .ok_or_else(|| {
                        invalid(format!(
                            "`{c}` is not one of the project's devcontainer.json files: {}",
                            relative(root, &found).join(", ")
                        ))
                    })?
            }
        };
        let switches = self
            .devcontainer_settings_file(HARDENING_FILE)
            .map_or_else(Switches::default, |f| read_switches(&f, root));
        let registries = self
            .devcontainer_settings_file(FEATURES_FILE)
            .map(|f| read_registries(&f))
            .unwrap_or_default();
        let plan = plan(root, &chosen)
            .map_err(invalid)?
            .with_switches(switches)
            .with_registries(&registries);
        Ok((plan, found))
    }
}

#[tool_router(router = devcontainer_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The project's dev container from devcontainer.json without starting anything: the files found, image or build, workspace folder and mounts, environment, users, ports (always 127.0.0.1), lifecycle commands in order, ignored and unknown properties, every refused property with its reason, `can_start`, and `loosened`: each hardening the person's own switches (debugger, sudo) loosen for this project, and `features`: each with registry, path, pinned digest and options, refused unless its registry path is on the person's allow list. Switches and the allow list are set only by the person in their settings folder."
    )]
    async fn devcontainer_plan(
        &self,
        Parameters(args): Parameters<DevcontainerPlanArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (plan, found) = self.devcontainer_plan_of(args.config.as_deref())?;
        let root = self.workspace.root().to_path_buf();
        json_result(json!({
            "configs": relative(&root, &found),
            "can_start": plan.can_start(),
            "container_name": container_name(&plan),
            "loosened": plan.loosened,
            "plan": plan,
        }))
    }

    #[tool(
        description = "Start the project's dev container fresh: removes the workspace's old container, pulls the image again, creates a hardened container (all capabilities dropped but a few, no-new-privileges, ports on 127.0.0.1 only) with gVisor when the engine offers it (`isolation`: prefer or gvisor), then runs the lifecycle commands in order. Defaults to dry_run=true (the plan and what would happen); dry_run=false needs the `run` right and a trusted project and is logged. A start that builds (Dockerfile or features) runs the build in the engine's default runtime, returned as build_runtime, and isolation=gvisor refuses it unless that runtime is runsc. Returns container, runtime, build_runtime, ports, loosened hardening and each command's output; a failing command is reported with its exit code and output."
    )]
    async fn devcontainer_up(
        &self,
        Parameters(args): Parameters<DevcontainerRunArgs>,
    ) -> Result<CallToolResult, McpError> {
        let isolation = match args.isolation.as_deref().unwrap_or("prefer") {
            "prefer" => Isolation::Prefer,
            "gvisor" => Isolation::Gvisor,
            other => {
                return Err(invalid(format!(
                    "unknown isolation `{other}` (prefer, gvisor)"
                )));
            }
        };
        let (plan, _) = self.devcontainer_plan_of(args.config.as_deref())?;
        let host = self.docker(args.engine.as_deref())?;
        if args.dry_run.unwrap_or(true) {
            return json_result(json!({
                "dry_run": true, "can_start": plan.can_start(),
                "would": format!("start {} fresh from {}", container_name(&plan), plan.config.display()),
                "refused": plan.refused, "loosened": plan.loosened, "host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let p = plan.clone();
        let result = tokio::task::spawn_blocking(move || up(&host, &p, isolation, &Network::Open))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            json!({"time": unix_time(), "tool": "devcontainer_up", "config": plan.config,
                   "container": container_name(&plan), "ok": result.is_ok(), "loosened": plan.loosened}),
        )?;
        match result {
            Ok(started) => json_result(json!({"dry_run": false, "started": started})),
            Err(UpError::Step { step, container }) => json_result(json!({
                "dry_run": false, "failed": step, "container": container,
                "note": "the container stays for inspection until the next start or devcontainer_down",
            })),
            Err(e) => Err(invalid(e)),
        }
    }

    #[tool(
        description = "Remove the project's dev container (named volumes stay). Dry run by default; dry_run=false needs the `run` right and is logged. A container of the workspace's name that is not this workspace's is never removed."
    )]
    async fn devcontainer_down(
        &self,
        Parameters(args): Parameters<DevcontainerRunArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.isolation.is_some() {
            return Err(invalid("`isolation` is for devcontainer_up"));
        }
        let (plan, _) = self.devcontainer_plan_of(args.config.as_deref())?;
        let host = self.docker(args.engine.as_deref())?;
        let name = container_name(&plan);
        if args.dry_run.unwrap_or(true) {
            return json_result(json!({
                "dry_run": true, "would": format!("remove {name}"), "host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        let p = plan.clone();
        let removed = tokio::task::spawn_blocking(move || down(&host, &p))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(invalid)?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            json!({"time": unix_time(), "tool": "devcontainer_down", "container": name, "removed": removed}),
        )?;
        json_result(json!({"dry_run": false, "container": name, "removed": removed}))
    }
}
