//! `mcp.*` (`SPEC-0318` behaviour 29): Ferris IDEA's MCP tools for the host project, run on the host
//! with the host project's agent rights, permissions file and safe mode (`SPEC-0053`), never the
//! window's. `ferris-idea serve` passes the MCP server as a [`McpBridge`].
//!
//! A paired device reaches a tool only within its own grants (`SPEC-0324` v8 behaviour 9a): the
//! rights and changes the tool's capability declares map to device grants, and a tool whose
//! contract names anything without a device grant, or whose contract is unknown, is refused.
//!
//! In the window's own process the `ui` family lets a device with the grant `ui` operate the window
//! (`SPEC-0324` v10 behaviour 8b): the same gate, and every action's effects checked in the window
//! against the device's own grants.

use std::path::Path;

use ferris_idea_session::{Backend, Call, ErrorCode, Right, RpcError};
use serde_json::{Value, json};

use crate::mirror::Editors;
use crate::{HostOptions, add, text};

/// Runs the host's MCP tools.
pub trait McpBridge: Send + Sync {
    /// The tools of the MCP server for `root`: name, description and input schema each.
    fn tools(&self, root: &Path) -> Result<Value, String>;
    /// Calls `tool` (a tool name, or a capability id from [`McpBridge::capability`]) with
    /// `arguments` for `root`; `Err` is the tool's refusal or failure.
    fn call(&self, root: &Path, tool: &str, arguments: Value) -> Result<Value, String>;
    /// [`McpBridge::call_as`] in a workspace whose open documents are its server's: the tool changes
    /// them through `editors` and nowhere else (`SPEC-0386` behaviour 65).
    fn call_editing(
        &self,
        root: &Path,
        caller: &str,
        tool: &str,
        arguments: Value,
        _editors: Editors,
    ) -> Result<Value, String> {
        self.call_as(root, caller, tool, arguments)
    }
    /// The capability a capability id or alias names (`SPEC-0361` v2 behaviour 17), as
    /// `{id, tool, version, deprecated?}`; `None` for anything else, a tool name included. A bridge
    /// without a capability registry knows no capability.
    fn capability(&self, _name: &str) -> Option<Value> {
        None
    }
    /// The contract of a tool name or capability id as a device call is checked against it
    /// (`SPEC-0324` v8 behaviour 9a): `{id, rights, changes}` from the capability registry; `None`
    /// when the bridge knows none, and a device is then refused.
    fn contract(&self, _name: &str) -> Option<Value> {
        None
    }
    /// Whether [`McpBridge::call_as`] itself refuses whatever would rewrite Git history (the
    /// right `vcs-history`). Only then a device reaches the tools that name this right beside
    /// `vcs-write`, for what they do without it (`SPEC-0324` v13 behaviour 9a).
    fn refuses_history(&self) -> bool {
        false
    }
    /// [`McpBridge::call`] as the MCP client `caller`: a device's calls go as the device, so the
    /// agents it starts are its own and no other caller conducts them (`SPEC-0324` v9 behaviour
    /// 9b). A bridge without clients calls as itself.
    fn call_as(
        &self,
        root: &Path,
        _caller: &str,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, String> {
        self.call(root, tool, arguments)
    }
    /// Answers the waiting permission request `request` of the hosted agent `id` for the device
    /// `caller`, when it still is the one marked `seen` (`SPEC-0324` v11 behaviour 9c). A bridge
    /// without agents refuses.
    fn answer_agent(
        &self,
        _root: &Path,
        _caller: &str,
        _id: &str,
        _request: u64,
        _seen: &str,
        _approve: bool,
    ) -> Result<Value, String> {
        Err("denied: this host answers no agent".into())
    }
    /// Calls a UI driver tool of the window for the device `caller` with its `grants`
    /// (`SPEC-0324` v10 behaviour 8b): the grants are the call's only rights, an action whose
    /// effect needs a grant the device lacks is refused, and nothing is asked in the window. A
    /// bridge without a window refuses.
    fn call_for_device(
        &self,
        _root: &Path,
        _caller: &str,
        _grants: &[Right],
        _tool: &str,
        _arguments: Value,
    ) -> Result<Value, String> {
        Err("denied: this host operates no window".into())
    }
}

/// The capability that starts a hosted agent (`agent_host_start`).
const AGENT_START: &str = "ui.agent_host_start";
/// How long one wait for a device's agent lasts before the next (the tool allows 1 to 120 s).
const AGENT_WAIT_SECONDS: u64 = 120;

/// Runs `name` for the caller of `call`: a device as itself, a person in a workspace of a server as
/// themselves and with the server's editors, the backend's own user as before.
fn run(call: &Call, bridge: &dyn McpBridge, name: &str, arguments: Value) -> Result<Value, String> {
    // First: every session in a workspace has a peer, as a device's has.
    if let Some(editors) = Editors::of(call) {
        bridge.call_editing(&call.root, &call.peer, name, arguments, editors)
    } else if call.device {
        bridge.call_as(&call.root, &call.peer, name, arguments)
    } else {
        bridge.call(&call.root, name, arguments)
    }
}

/// After a device started an agent: waits for it as that device, until it is done or failed or
/// the backend is gone, and posts a notice (`SPEC-0324` v9 behaviour 13). An agent that can no
/// longer be waited for (stopped, its host gone) ends the watch with a notice too.
fn watch_agent(call: &Call, bridge: &std::sync::Arc<dyn McpBridge>, started: &Value) {
    if !call.device || call.capability.get().map(String::as_str) != Some(AGENT_START) {
        return;
    }
    let hosted = &started["hosted"];
    let Some(id) = hosted["id"].as_str().map(str::to_owned) else {
        return;
    };
    let agent = hosted["agent"].as_str().unwrap_or(&id).to_owned();
    let (bridge, root, peer, session) = (
        std::sync::Arc::clone(bridge),
        call.root.clone(),
        call.peer.clone(),
        call.session.clone(),
    );
    std::thread::spawn(move || {
        while session.backend_now().is_some() {
            let waited = bridge.call_as(
                &root,
                &peer,
                "agent_wait",
                json!({"id": id, "states": ["done", "failed"], "timeout_seconds": AGENT_WAIT_SECONDS}),
            );
            let title = match &waited {
                Ok(v) if v["reached"] != true => continue,
                Ok(v) if v["state"] == "failed" => format!("Agent {agent} failed"),
                Ok(_) => format!("Agent {agent} finished"),
                Err(_) => format!("Agent {agent} ended"),
            };
            session.post_notice("agent", &title, None);
            return;
        }
    });
}

/// The device grant a declared right of a capability needs (`SPEC-0324` v8 behaviour 9a); `None`
/// for a right no device is ever granted. `trusted-project` is the project's own state, which
/// the tool checks itself, so it needs no grant.
fn grant_for_right(right: &str) -> Option<Option<Right>> {
    Some(match right {
        "write" => Some(Right::Edit),
        "run" | "terminal-read" => Some(Right::Run),
        "debug" => Some(Right::Debug),
        "vcs-write" => Some(Right::VcsWrite),
        "remote" => Some(Right::Push),
        "ports" => Some(Right::Ports),
        "agents" => Some(Right::Agents),
        "ui" => Some(Right::Ui),
        "trusted-project" => None,
        _ => return None,
    })
}

/// The agent rights (`SPEC-0053`) a device's grants give a call into the window's UI driver
/// (`SPEC-0324` v10 behaviour 8b), the reverse of [`device_grants`]: `edit` → `write`, `run` →
/// `run` and `terminal-read`, `push` → `remote`, the others by their name; `view` needs none.
/// Nothing else (`ssh`, `http`, `settings`, `trust`, `quit`, …) is ever given.
pub fn agent_rights_of(grants: &[Right]) -> Vec<&'static str> {
    let mut out = Vec::new();
    for g in grants {
        out.extend_from_slice(match g {
            Right::View => &[][..],
            Right::Edit => &["write"],
            Right::Run => &["run", "terminal-read"],
            Right::Debug => &["debug"],
            Right::VcsWrite => &["vcs-write"],
            Right::Push => &["remote"],
            Right::Ports => &["ports"],
            Right::Agents => &["agents"],
            Right::Ui => &["ui"],
        });
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The device grant a declared change needs; `None` for a change no device may cause.
fn grant_for_change(change: &str) -> Option<Right> {
    Some(match change {
        "files" | "ide" => Right::Edit,
        "processes" => Right::Run,
        "repository" => Right::VcsWrite,
        "remote" => Right::Push,
        _ => return None,
    })
}

/// The grants a device needs for a capability with `rights` and `changes`; `Err` names the first
/// right or change no device is granted (`SPEC-0324` v8 behaviour 9a).
pub fn device_grants(rights: &[String], changes: &[String]) -> Result<Vec<Right>, String> {
    let mut need = Vec::new();
    for r in rights {
        match grant_for_right(r) {
            Some(Some(g)) => need.push(g),
            Some(None) => {}
            None => return Err(format!("the right `{r}`")),
        }
    }
    for c in changes {
        need.push(grant_for_change(c).ok_or_else(|| format!("a change of `{c}`"))?);
    }
    need.sort_by_key(|r| r.name());
    need.dedup();
    Ok(need)
}

/// Checks a call of `name` by the caller of `call` and records the capability for the audit line:
/// the backend's own user is not checked; a device needs every grant the contract names.
fn admit(call: &Call, bridge: &dyn McpBridge, name: &str) -> Result<(), RpcError> {
    admit_with(call, bridge, name, true)
}

/// [`admit`]; `changes: false` for a UI driver tool, whose declared change is the effects of the
/// action, checked per action in the window against the device's grants (`SPEC-0324` v10
/// behaviour 8b).
fn admit_with(
    call: &Call,
    bridge: &dyn McpBridge,
    name: &str,
    changes: bool,
) -> Result<(), RpcError> {
    let contract = bridge.contract(name);
    if let Some(id) = contract.as_ref().and_then(|c| c["id"].as_str()) {
        let _ = call.capability.set(id.to_owned());
    }
    if !call.device {
        return Ok(());
    }
    let refuse = |why: String| {
        RpcError::new(
            ErrorCode::NotGranted,
            format!("not granted: `{name}` needs {why}"),
        )
        .hint("a device reaches a tool only within its own grants (SPEC-0324 behaviour 9a)")
    };
    let Some(contract) = contract else {
        return Err(refuse("a contract the host does not know".into()));
    };
    let list = |k: &str| -> Vec<String> {
        contract[k]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let declared = if changes { list("changes") } else { Vec::new() };
    let mut rights = list("rights");
    if bridge.refuses_history() {
        rights.retain(|r| r != "vcs-history");
    }
    let need = device_grants(&rights, &declared)
        .map_err(|what| refuse(format!("{what}, which no device is granted")))?;
    match need.iter().find(|r| !call.rights.contains(r)) {
        Some(r) => Err(refuse(format!("the device right `{}`", r.name()))),
        None => Ok(()),
    }
}

/// Binds `mcp.*` when a bridge is given.
pub fn bind(backend: &Backend, options: &HostOptions) {
    let Some(bridge) = options.mcp.clone() else {
        return;
    };
    capabilities(backend, &bridge);
    let orders = std::sync::Arc::new(crate::agents::Orders::default());
    crate::agents::bind(backend, &bridge, &orders);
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
            admit(call, bridge.as_ref(), tool)?;
            orders.once(call, || match run(call, bridge.as_ref(), tool, arguments) {
                Ok(v) => {
                    watch_agent(call, &bridge, &v);
                    Ok(json!({ "tool": tool, "result": v }))
                }
                Err(e) => Err(RpcError::new(ErrorCode::Denied, e).hint(
                    "the tool refused or failed on the host, with the host project's rights",
                )),
            })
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
            admit(call, b.as_ref(), &id)?;
            match run(call, b.as_ref(), &id, arguments) {
                Ok(v) => {
                    watch_agent(call, &b, &v);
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

/// The `ui` family and the UI driver tool each method calls (`SPEC-0324` v10 behaviour 8b).
const UI_METHODS: [(&str, &str); 4] = [
    ("ui.snapshot", "ui_snapshot"),
    ("ui.find", "ui_find"),
    ("ui.act", "ui_act"),
    ("ui.expect", "ui_expect"),
];

/// Binds the `ui` family for the paired devices of the window this backend runs in
/// (`SPEC-0324` v10 behaviour 8b). Only a backend in the window's process binds it; it needs
/// `ui`, goes through the gate of `mcp.call`, and the window checks each action's effects against
/// the device's own grants. Nobody but a device uses it: the window drives itself directly.
pub fn bind_window_ui(backend: &Backend, options: &HostOptions) {
    let Some(bridge) = options.window_ui.clone() else {
        return;
    };
    if !backend.serves_window_ui() {
        return;
    }
    for (method, tool) in UI_METHODS {
        let b = bridge.clone();
        add(backend, "ui", method, Right::Ui, true, move |call| {
            let arguments = match &call.params {
                Value::Null => json!({}),
                v @ Value::Object(_) => v.clone(),
                _ => return Err(crate::invalid("the parameters must be an object")),
            };
            if !call.device {
                return Err(RpcError::new(
                    ErrorCode::Denied,
                    format!("denied: {method} is for paired devices"),
                )
                .hint("the window operates itself directly"));
            }
            admit_with(call, b.as_ref(), tool, false)?;
            b.call_for_device(&call.root, &call.peer, &call.rights, tool, arguments)
                .map_err(|e| {
                    let code = if e.starts_with("not_granted") {
                        ErrorCode::NotGranted
                    } else {
                        ErrorCode::Denied
                    };
                    RpcError::new(code, e).hint(
                        "`ui` lets a device operate the window; each action's effects need the device's own rights (SPEC-0324 behaviour 8b)",
                    )
                })
        });
    }
}
