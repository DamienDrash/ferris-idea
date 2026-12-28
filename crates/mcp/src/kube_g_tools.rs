//! MCP tools of `SPEC-0119` v7 behaviour 27 for Kubernetes: `kubernetes_resources` (one section
//! of the tree), `kubernetes_object` (YAML or describe, masked) and `kubernetes_debug` (one
//! command in a new ephemeral container, dry run by default, `run` right, logged). Its own tool
//! router and rows of the effects table ([`TOOL_EFFECTS`]): `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_containers::kube_more::{DEBUG_IMAGE, KubeSection};

use crate::effects::{Change, Dry, RUN, Reach, TRUSTED, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.1
/// behaviours 25, 29).
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{bound, split};
    const KUBECTL: &[Reach] = &[Reach::Process, Reach::Network];
    &[split("kubernetes_object", "action", &[
        bound("yaml", Some("yaml"), &[], Dry::None, KUBECTL, &[]),
        bound("describe", Some("describe"), &[], Dry::None, KUBECTL, &[]),
    ])]
};

/// Rows of the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("kubernetes_debug", &[Change::Processes, Change::Remote], Dry::DryRun(true), &[Reach::Process, Reach::Network], &[RUN, TRUSTED]),
    tool("kubernetes_object", &[], Dry::None, &[Reach::Process, Reach::Network], &[]),
    tool("kubernetes_resources", &[], Dry::None, &[Reach::Process, Reach::Network], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("kubernetes_debug", crate::groups::Group::Containers),
    ("kubernetes_object", crate::groups::Group::Containers),
    ("kubernetes_resources", crate::groups::Group::Containers),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
#[rustfmt::skip]
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("kubernetes_debug", &[crate::untrusted::Source::Process]),
    ("kubernetes_object", &[crate::untrusted::Source::Process]),
    ("kubernetes_resources", &[crate::untrusted::Source::Process]),
];

/// Arguments of `kubernetes_resources`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KubeSectionArgs {
    /// `workloads`, `network`, `configuration`, `storage`, `crds` or `events`.
    pub section: String,
    /// Context (default: the current one).
    pub context: Option<String>,
    /// Namespace (default: the context's).
    pub namespace: Option<String>,
}

/// Arguments of `kubernetes_object`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KubeObjectArgs {
    /// `yaml` or `describe`.
    pub action: String,
    /// Kind as `kubernetes_resources` names it, e.g. `Pod`, `Deployment`, `Secret`.
    pub kind: String,
    /// Object name.
    pub name: String,
    /// Context (default: the current one).
    pub context: Option<String>,
    /// Namespace (default: the context's).
    pub namespace: Option<String>,
}

/// Arguments of `kubernetes_debug`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KubeDebugArgs {
    /// The pod.
    pub pod: String,
    /// The command (an argument list) to run in the debug container.
    pub command: Vec<String>,
    /// Image of the debug container (default `busybox:1.36.1`).
    pub image: Option<String>,
    /// Container whose processes it sees (default: the pod's first).
    pub target: Option<String>,
    /// Context (default: the current one).
    pub context: Option<String>,
    /// Namespace (default: the context's).
    pub namespace: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Seconds to wait (default 120, at most 600).
    pub timeout_s: Option<u64>,
}

fn invalid(e: impl ToString) -> McpError {
    McpError::invalid_params(e.to_string(), None)
}

#[tool_router(router = kube_g_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "One section of the Kubernetes tree through kubectl: `workloads`, `network` (services, ingresses, network policies), `configuration` (config maps with key counts; secrets with type and key names only, values never read), `storage`, `crds`, `events` (last 100, newest first). Read only. workloads: deployments, stateful/daemon/replica sets, replication controllers, jobs, cron jobs, pods. storage: claims, persistent volumes, storage classes."
    )]
    async fn kubernetes_resources(
        &self,
        Parameters(args): Parameters<KubeSectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let section = KubeSection::parse(&args.section).ok_or_else(|| {
            invalid(format!(
                "unknown section `{}` (workloads, network, configuration, storage, crds, events)",
                args.section
            ))
        })?;
        let kubectl = self.kubectl()?;
        let server = self.clone();
        tokio::task::spawn_blocking(move || {
            let (context, namespace) = server.kube_target(&kubectl, args.context, args.namespace)?;
            let items = kubectl
                .section(&context, &namespace, section)
                .map_err(invalid)?;
            json_result(json!({"context": context, "namespace": namespace, "section": args.section, "resources": items}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "One Kubernetes object through kubectl: `yaml` (read as JSON, written as YAML; secret data, a secret's last-applied annotation and secret-looking env values masked) or `describe` (kubectl describe with secret-looking NAME: value lines masked). Read only."
    )]
    async fn kubernetes_object(
        &self,
        Parameters(args): Parameters<KubeObjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kubectl = self.kubectl()?;
        let server = self.clone();
        tokio::task::spawn_blocking(move || {
            let (context, namespace) = server.kube_target(&kubectl, args.context, args.namespace)?;
            let text = match args.action.as_str() {
                "yaml" => kubectl.object_yaml(&context, &namespace, &args.kind, &args.name),
                "describe" => kubectl.describe_object(&context, &namespace, &args.kind, &args.name),
                other => return Err(invalid(format!("unknown action `{other}` (yaml, describe)"))),
            }
            .map_err(invalid)?;
            json_result(json!({"context": context, "namespace": namespace, "kind": args.kind, "name": args.name, "action": args.action, "text": text}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "Runs one command in a new ephemeral debug container of a pod, sharing the process namespace of `target` (default: the pod's first container); `image` defaults to the pinned busybox:1.36.1. The ephemeral container stays in the pod until the pod is deleted. Dry run by default: returns the command; dry_run=false needs the `run` right and is logged. Runs as: `kubectl debug --profile=general`, output read from its logs once it ended."
    )]
    async fn kubernetes_debug(
        &self,
        Parameters(args): Parameters<KubeDebugArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.command.is_empty() {
            return Err(invalid("command is empty"));
        }
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
        }
        let kubectl = self.kubectl()?;
        let server = self.clone();
        let root = self.workspace.root().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let (context, namespace) = server.kube_target(&kubectl, args.context, args.namespace)?;
            let target = match args.target {
                Some(t) => t,
                None => kubectl
                    .first_container(&context, &namespace, &args.pod)
                    .map_err(invalid)?,
            };
            let image = args.image.unwrap_or_else(|| DEBUG_IMAGE.to_owned());
            let name = format!("ferris-debug-{}", unix_time());
            let line = kubectl
                .debug_args(&context, &namespace, &args.pod, &target, &image, Some((&name, &args.command)))
                .map_err(invalid)?;
            if dry_run {
                let mut shown = vec![kubectl.program.display().to_string()];
                shown.extend(line);
                return json_result(json!({
                    "dry_run": true, "would_run": shown,
                    "note": "the ephemeral container stays in the pod until the pod is deleted",
                }));
            }
            let timeout = std::time::Duration::from_secs(args.timeout_s.unwrap_or(120).clamp(1, 600));
            let out = kubectl
                .debug_run(&context, &namespace, &args.pod, &target, &image, &name, &args.command, timeout)
                .map_err(invalid)?;
            server.log(
                &root,
                json!({"time": unix_time(), "tool": "kubernetes_debug", "context": context, "namespace": namespace, "pod": args.pod, "image": image, "command": args.command, "exit_code": out.exit_code}),
            )?;
            json_result(json!({"dry_run": false, "output": out.output, "exit_code": out.exit_code, "truncated": out.truncated}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }
}
