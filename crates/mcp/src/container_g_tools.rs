//! MCP tools of `SPEC-0119` v7 behaviour 27 for Docker: `docker_network`, `docker_volume` and
//! `docker_prune` (lists, details, removals refused while in use, prune of exactly the listed
//! items), and the `docker_container` actions `top`, `files` and `read_file`. Removals default to
//! a dry run; for real they need the user-granted `run` right and are logged. Its own tool router
//! and rows of the effects table ([`TOOL_EFFECTS`]): `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_containers::networks::PruneKind;
use ferris_idea_containers::{DockerError, DockerHost};

use crate::effects::{Change, Dry, RUN, Reach, ToolEffect, tool};
use crate::{DockerContainerArgs, IdeServer, json_result, unix_time};

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.1
/// behaviours 25, 29); `list` is the call without `action`.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{bound, split};
    const ENGINE: &[Reach] = &[Reach::Network];
    &[
        split("docker_network", "action", &[
            bound("list", None, &[], Dry::None, ENGINE, &[]),
            bound("inspect", Some("inspect"), &[], Dry::None, ENGINE, &[]),
            bound("remove", Some("remove"), &[Change::Processes], Dry::DryRun(true), ENGINE, &[RUN]),
        ]),
        split("docker_volume", "action", &[
            bound("list", None, &[], Dry::None, ENGINE, &[]),
            bound("inspect", Some("inspect"), &[], Dry::None, ENGINE, &[]),
            bound("remove", Some("remove"), &[Change::Processes], Dry::DryRun(true), ENGINE, &[RUN]),
        ]),
    ]
};

/// Rows of the effects table (`SPEC-0053` v8 behaviour 13): removals change the engine's state.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("docker_network", &[Change::Processes], Dry::DryRun(true), &[Reach::Network], &[RUN]),
    tool("docker_prune", &[Change::Processes], Dry::DryRun(true), &[Reach::Network], &[RUN]),
    tool("docker_volume", &[Change::Processes], Dry::DryRun(true), &[Reach::Network], &[RUN]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("docker_network", crate::groups::Group::Containers),
    ("docker_prune", crate::groups::Group::Containers),
    ("docker_volume", crate::groups::Group::Containers),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
#[rustfmt::skip]
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("docker_network", &[crate::untrusted::Source::Process]),
    ("docker_prune", &[crate::untrusted::Source::Process]),
    ("docker_volume", &[crate::untrusted::Source::Process]),
];

/// Arguments of `docker_network` and `docker_volume`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DockerObjectArgs {
    /// `list` (default), `inspect` or `remove`.
    pub action: Option<String>,
    /// Network or volume name (or id) for `inspect` and `remove`.
    pub name: Option<String>,
    /// For `remove`: only report what would happen (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

/// Arguments of `docker_prune`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DockerPruneArgs {
    /// `containers` (stopped, outside Compose projects), `images` (untagged, unused),
    /// `networks` (not built in, no containers) or `volumes` (anonymous, unused; named volumes are
    /// never pruned).
    pub kind: String,
    /// Only name what would be removed (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

fn invalid(e: impl ToString) -> McpError {
    McpError::invalid_params(e.to_string(), None)
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, DockerError> + Send + 'static,
) -> Result<T, McpError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(invalid)
}

impl IdeServer {
    /// `top`, `files` and `read_file` of `docker_container` (`SPEC-0119` v7 behaviour 27), or
    /// `None` for its other actions. `files` and `read_file` run in the container, so they need
    /// the `run` right; they change nothing.
    pub(crate) async fn docker_container_more(
        &self,
        args: &DockerContainerArgs,
        host: DockerHost,
    ) -> Option<Result<CallToolResult, McpError>> {
        let name = args.container.clone();
        let path = args.path.clone().unwrap_or_else(|| "/".into());
        Some(match args.action.as_str() {
            "top" => blocking(move || host.top(&name))
                .await
                .and_then(|t| json_result(json!({"container": args.container, "titles": t.titles, "processes": t.processes}))),
            "files" => match self.require(ferris_idea_core::Grant::Run).await {
                Err(e) => Err(e),
                Ok(()) => {
                    let p = path.clone();
                    blocking(move || host.list_files(&name, &p)).await.and_then(|entries| {
                        json_result(json!({"container": args.container, "path": path, "entries": entries}))
                    })
                }
            },
            "read_file" => match self.require(ferris_idea_core::Grant::Run).await {
                Err(e) => Err(e),
                Ok(()) => blocking(move || host.read_file(&name, &path))
                    .await
                    .and_then(|f| json_result(json!(f))),
            },
            _ => return None,
        })
    }
}

#[tool_router(router = container_g_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Docker networks: `list` (name, driver, scope, built_in, attached containers), `inspect` (subnets, gateways, containers with addresses, labels; secrets masked, plus the inspect JSON), `remove` (refused for bridge/host/none and while containers are attached, without asking the engine). remove defaults to dry_run=true; dry_run=false needs the `run` right and is logged."
    )]
    async fn docker_network(
        &self,
        Parameters(args): Parameters<DockerObjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.docker_object(args, true).await
    }

    #[tool(
        description = "Docker volumes: `list` (name, driver, anonymous, containers that mount it), `inspect` (driver, mount point, scope, created, users, labels; plus the inspect JSON), `remove` (refused while a container mounts it, without asking the engine). remove defaults to dry_run=true; dry_run=false needs the `run` right and is logged."
    )]
    async fn docker_volume(
        &self,
        Parameters(args): Parameters<DockerObjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.docker_object(args, false).await
    }

    #[tool(
        description = "Prune one kind of Docker object: `kind` containers (stopped, outside Compose projects), images (untagged, unused), networks (not built in, no containers) or volumes (anonymous and unused; named volumes never). Returns the items that would go; dry_run=false (needs the `run` right, logged) removes exactly those items one by one and reports each failure."
    )]
    async fn docker_prune(
        &self,
        Parameters(args): Parameters<DockerPruneArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kind = PruneKind::parse(&args.kind).ok_or_else(|| {
            invalid(format!(
                "unknown kind `{}` (containers, images, networks, volumes)",
                args.kind
            ))
        })?;
        let host = self.docker(args.engine.as_deref())?;
        let h = host.clone();
        let plan = blocking(move || h.prune_plan(kind)).await?;
        let names: Vec<&str> = plan.items.iter().map(|i| i.1.as_str()).collect();
        if args.dry_run.unwrap_or(true) {
            return json_result(json!({
                "dry_run": true, "kind": args.kind, "would_remove": names,
                "summary": plan.summary(), "host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        let p = plan.clone();
        let done = tokio::task::spawn_blocking(move || host.prune(&p))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            json!({"time": unix_time(), "tool": "docker_prune", "kind": args.kind, "items": names}),
        )?;
        let results: Vec<serde_json::Value> = done
            .iter()
            .map(|(n, e)| json!({"name": n, "removed": e.is_none(), "error": e}))
            .collect();
        json_result(json!({"dry_run": false, "kind": args.kind, "results": results}))
    }
}

impl IdeServer {
    /// `docker_network` (`network`) or `docker_volume`.
    async fn docker_object(
        &self,
        args: DockerObjectArgs,
        network: bool,
    ) -> Result<CallToolResult, McpError> {
        let host = self.docker(args.engine.as_deref())?;
        let action = args.action.as_deref().unwrap_or("list").to_owned();
        let tool_name = if network {
            "docker_network"
        } else {
            "docker_volume"
        };
        if action == "list" {
            return if network {
                json_result(json!(blocking(move || host.networks()).await?))
            } else {
                json_result(json!(blocking(move || host.volumes()).await?))
            };
        }
        let name = args
            .name
            .clone()
            .ok_or_else(|| invalid(format!("{action} needs `name`")))?;
        match action.as_str() {
            "inspect" => {
                let d = if network {
                    blocking(move || host.network_details(&name)).await?
                } else {
                    blocking(move || host.volume_details(&name)).await?
                };
                json_result(json!(d))
            }
            "remove" => {
                if args.dry_run.unwrap_or(true) {
                    // Say whether it would be refused, from the same lists the removal reads.
                    let n = name.clone();
                    let h = host.clone();
                    let blocker = if network {
                        blocking(move || h.networks())
                            .await?
                            .into_iter()
                            .find(|x| x.name == n || x.id == n)
                            .map(|x| {
                                if x.built_in {
                                    format!("{} is built in", x.name)
                                } else if x.containers.is_empty() {
                                    String::new()
                                } else {
                                    format!("attached: {}", x.containers.join(", "))
                                }
                            })
                    } else {
                        blocking(move || h.volumes())
                            .await?
                            .into_iter()
                            .find(|x| x.name == n)
                            .map(|x| {
                                if x.containers.is_empty() {
                                    String::new()
                                } else {
                                    format!("used by {}", x.containers.join(", "))
                                }
                            })
                    };
                    let Some(blocker) = blocker else {
                        return Err(invalid(format!(
                            "no {} `{name}`",
                            if network { "network" } else { "volume" }
                        )));
                    };
                    return json_result(json!({
                        "dry_run": true, "would": format!("remove {name}"),
                        "refused": (!blocker.is_empty()).then_some(blocker),
                        "host": host.to_string(),
                    }));
                }
                self.require(ferris_idea_core::Grant::Run).await?;
                let n = name.clone();
                if network {
                    blocking(move || host.remove_network(&n)).await?;
                } else {
                    blocking(move || host.remove_volume(&n)).await?;
                }
                let root = self.workspace.root().to_path_buf();
                self.log(
                    &root,
                    json!({"time": unix_time(), "tool": tool_name, "action": "remove", "name": name}),
                )?;
                json_result(json!({"dry_run": false, "removed": name}))
            }
            other => Err(invalid(format!(
                "unknown action `{other}` (list, inspect, remove)"
            ))),
        }
    }
}
