//! `mcp.*` (`SPEC-0318` behaviour 29): Ferris IDEA's MCP tools for the host project, run on the host
//! with the host project's agent rights, permissions file and safe mode (`SPEC-0053`), never the
//! window's. `ferris-idea serve` passes the MCP server as a [`McpBridge`].

use std::path::Path;

use ferris_idea_session::{Backend, ErrorCode, Right, RpcError};
use serde_json::{Value, json};

use crate::{HostOptions, add, text};

/// Runs the host's MCP tools.
pub trait McpBridge: Send + Sync {
    /// The tools of the MCP server for `root`: name, description and input schema each.
    fn tools(&self, root: &Path) -> Result<Value, String>;
    /// Calls `tool` (a tool name, or a capability id from [`McpBridge::capability`]) with
    /// `arguments` for `root`; `Err` is the tool's refusal or failure.
    fn call(&self, root: &Path, tool: &str, arguments: Value) -> Result<Value, String>;
    /// The capability a capability id or alias names (`SPEC-0361` v2 behaviour 17), as
    /// `{id, tool, version, deprecated?}`; `None` for anything else, a tool name included. A bridge
    /// without a capability registry knows no capability.
    fn capability(&self, _name: &str) -> Option<Value> {
        None
    }
}

/// Binds `mcp.*` when a bridge is given.
pub fn bind(backend: &Backend, options: &HostOptions) {
    let Some(bridge) = options.mcp.clone() else {
        return;
    };
    capabilities(backend, &bridge);
    let b = bridge.clone();
    add(
        backend,
        "mcp",
        "mcp.tools",
        Right::Agents,
        false,
        move |call| {
            let tools = b
                .tools(&call.root)
                .map_err(|e| RpcError::new(ErrorCode::Internal, e))?;
            Ok(json!({ "tools": tools }))
        },
    );
    add(
        backend,
        "mcp",
        "mcp.call",
        Right::Agents,
        true,
        move |call| {
            let tool = text(&call.params, "tool")?;
            let arguments = match &call.params["arguments"] {
                Value::Null => json!({}),
                v @ Value::Object(_) => v.clone(),
                _ => return Err(crate::invalid("`arguments` must be an object")),
            };
            match bridge.call(&call.root, tool, arguments) {
                Ok(v) => Ok(json!({ "tool": tool, "result": v })),
                Err(e) => Err(RpcError::new(ErrorCode::Denied, e).hint(
                    "the tool refused or failed on the host, with the host project's rights",
                )),
            }
        },
    );
}

/// Binds `capabilities.*` (`SPEC-0361` v2 behaviour 17): the capability registry of the host's MCP
/// server, listed and called by capability id with the host project's rights.
fn capabilities(backend: &Backend, bridge: &std::sync::Arc<dyn McpBridge>) {
    let b = bridge.clone();
    add(
        backend,
        "capabilities",
        "capabilities.list",
        Right::Agents,
        false,
        move |call| {
            let arguments = match &call.params {
                Value::Null => json!({}),
                v @ Value::Object(_) => v.clone(),
                _ => return Err(crate::invalid("the parameters must be an object")),
            };
            b.call(&call.root, "capabilities", arguments).map_err(|e| {
                crate::invalid(e).hint("`capabilities.list {}` lists every capability")
            })
        },
    );
    let b = bridge.clone();
    add(
        backend,
        "capabilities",
        "capabilities.call",
        Right::Agents,
        true,
        move |call| {
            let name = text(&call.params, "id")?;
            let arguments = match &call.params["arguments"] {
                Value::Null => json!({}),
                v @ Value::Object(_) => v.clone(),
                _ => return Err(crate::invalid("`arguments` must be an object")),
            };
            let Some(mut found) = b.capability(name) else {
                return Err(
                    RpcError::new(ErrorCode::NotFound, format!("no capability `{name}`")).hint(
                        "`capabilities.list` lists the capability ids; `mcp.call` takes tool names",
                    ),
                );
            };
            // By its current id: one value of a split tool is called with its bound argument
            // (`SPEC-0361` v3 behaviour 26).
            let id = found["id"].as_str().unwrap_or_default().to_owned();
            match b.call(&call.root, &id, arguments) {
                Ok(v) => {
                    found["result"] = v;
                    Ok(found)
                }
                Err(e) => Err(RpcError::new(ErrorCode::Denied, e).hint(
                    "the capability refused or failed on the host, with the host project's rights",
                )),
            }
        },
    );
}
