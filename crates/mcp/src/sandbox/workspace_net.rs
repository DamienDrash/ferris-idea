//! The tools of the workspace network, previews and the plugin allowlist (`SPEC-0387` behaviour
//! 30, ADR-0008): `workspace_network_check`, `preview_host` and `plugin_allowlist`. All three only
//! read; publishing a port, releasing from quarantine and minting credentials are no agent tools.
//! Its own tool router and its rows of the effects table: `build.rs` finds both (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_netguard::egress::{METADATA_REFUSED, check_target, gateway_rules, parse_egress};
use ferris_idea_netguard::{Preview, PreviewDomain, WorkspaceId};
use ferris_idea_plugins::{Place, PluginPolicy};

use crate::effects::{Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table: they only read.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("workspace_network_check", &[], Dry::None, &[], &[]),
    tool("preview_host", &[], Dry::None, &[], &[]),
    tool("plugin_allowlist", &[], Dry::None, &[], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("workspace_network_check", crate::groups::Group::Remote),
    ("preview_host", crate::groups::Group::Remote),
    ("plugin_allowlist", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// `plugin_allowlist` shows manifest names and versions out of plugin files.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("workspace_network_check", &[]),
    ("preview_host", &[]),
    ("plugin_allowlist", &[crate::untrusted::Source::Process]),
];

/// Arguments of `workspace_network_check`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkCheckArgs {
    /// The `workspaces.egress_allow` entries: `host:port` or `[address]:port`.
    pub egress_allow: Vec<String>,
    /// A destination to decide: `host:port` or `[address]:port`.
    pub destination: Option<String>,
}

/// Arguments of `preview_host`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewHostArgs {
    /// The preview domain, such as `ferris-preview.net`.
    pub preview_domain: String,
    /// The host of the IDE's origin, such as `ide.example.org`.
    pub ide_host: String,
    /// A workspace id, with `port`, to build its preview host.
    pub workspace: Option<String>,
    /// A port of the workspace.
    pub port: Option<u16>,
    /// A `Host` value to read as a preview.
    pub host: Option<String>,
}

/// Arguments of `plugin_allowlist`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PluginAllowlistArgs {}

#[tool_router(router = workspace_net_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Check a workspace egress allowlist (`workspaces.egress_allow`, `host:port` entries) and, with `destination`, what an egress gateway with that list would decide: `allowed` and `reason`. It checks the list only: no workspace runs behind such a gateway yet. Wildcards, loopback, link-local and cloud metadata addresses are refused as entries; a metadata address is never reachable. Names are not resolved here; the gateway also refuses a name that resolves to a local, private or metadata address. Changes nothing."
    )]
    async fn workspace_network_check(
        &self,
        Parameters(args): Parameters<NetworkCheckArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut valid = Vec::new();
        let entries: Vec<Value> = args
            .egress_allow
            .iter()
            .map(|e| {
                // The gateway refuses a metadata address before it looks at any rule.
                let metadata = check_target(e, &[]) == Err(METADATA_REFUSED);
                let problem = match parse_egress(e) {
                    Err(why) => Some(why),
                    Ok(_) if metadata => Some(METADATA_REFUSED),
                    Ok(entry) => {
                        valid.push(entry);
                        None
                    }
                };
                json!({"entry": e, "valid": problem.is_none(), "metadata": metadata, "problem": problem})
            })
            .collect();
        let rules = gateway_rules(&valid);
        let mut answer = json!({
            "entries": entries,
            "rules": rules.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "default": "deny",
        });
        if let Some(dest) = args.destination {
            let (allowed, reason) = match check_target(&dest, &rules) {
                Ok(_) => (true, "in the allowlist"),
                Err(why) => (false, why),
            };
            answer["destination"] = json!({"target": dest, "allowed": allowed, "reason": reason});
        }
        json_result(answer)
    }

    #[tool(
        description = "Check a preview domain beside the IDE's host (it must be a separate registrable domain) and build the preview host `p<port>-<workspace>.<domain>` of a `workspace` and `port`, or read a `host` as a preview. Answers `valid`, `problem`, `host`, `preview`. Changes nothing."
    )]
    async fn preview_host(
        &self,
        Parameters(args): Parameters<PreviewHostArgs>,
    ) -> Result<CallToolResult, McpError> {
        let domain = match PreviewDomain::new(&args.preview_domain, &args.ide_host) {
            Ok(d) => d,
            Err(e) => return json_result(json!({"valid": false, "problem": e.0})),
        };
        let mut answer = json!({"valid": true, "preview_domain": domain.as_str()});
        match (args.workspace, args.port) {
            (Some(ws), Some(port)) if port != 0 => match WorkspaceId::new(&ws) {
                Ok(workspace) => answer["host"] = json!(domain.host(&Preview { workspace, port })),
                Err(e) => {
                    answer["valid"] = json!(false);
                    answer["problem"] = json!(e.0);
                }
            },
            (None, None) => {}
            _ => {
                answer["valid"] = json!(false);
                answer["problem"] = json!("give `workspace` and a `port` from 1 to 65535 together");
            }
        }
        if let Some(host) = args.host {
            answer["preview"] = match domain.parse(&host) {
                Some(p) => json!({"workspace": p.workspace, "port": p.port}),
                None => Value::Null,
            };
        }
        json_result(answer)
    }

    #[tool(
        description = "Show the plugin allowlist in force (`plugin-allowlist.json` beside the plugins folder: name, exact version, SHA-256), each installed plugin file with whether its bytes match a pin, and the quarantine with reasons. Releasing from quarantine is the person's action, not a tool. Changes nothing."
    )]
    async fn plugin_allowlist(
        &self,
        Parameters(_): Parameters<PluginAllowlistArgs>,
    ) -> Result<CallToolResult, McpError> {
        let Some(dir) = self.plugins_dir.as_deref() else {
            return json_result(json!({"folder": null, "policy": null}));
        };
        let policy = match PluginPolicy::for_plugins_dir(dir, Place::Desktop) {
            Ok(p) => p,
            Err(e) => {
                return json_result(
                    json!({"folder": dir, "policy": null, "problem": e.to_string()}),
                );
            }
        };
        let files: Vec<Value> = ferris_idea_plugins::installed(dir)
            .into_iter()
            .map(|i| {
                let (admitted, reason) = match ferris_idea_plugins::pin_state(dir, &i, &policy) {
                    Some(Ok(())) => (Some(true), None),
                    Some(Err(why)) => (Some(false), Some(why)),
                    None => (None, i.problem.clone()),
                };
                json!({
                    "file": i.file, "enabled": i.enabled,
                    "name": i.manifest.as_ref().map(|m| &m.name),
                    "version": i.manifest.as_ref().map(|m| &m.version),
                    "admitted": admitted, "reason": reason,
                })
            })
            .collect();
        json_result(json!({
            "folder": dir,
            "policy": policy,
            "plugins": files,
            "quarantine": ferris_idea_plugins::quarantined(dir),
        }))
    }
}
