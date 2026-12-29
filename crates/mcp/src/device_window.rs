//! A paired device's agent tools in the window's process (`SPEC-0376` v1.3 behaviour 9a): the host
//! has checked the call against the device's grants (`SPEC-0324` behaviour 9a); here it runs in an
//! MCP server of the window as the device's MCP client, with the person's agent rights of the grant
//! file and with the window, so writes reach the window's editors and hybrid mode
//! (`SPEC-0340` v6) holds them for review as for any MCP client.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

use serde_json::Value;

use crate::IdeServer;
use crate::window::Window;

/// Where the window keeps the person's settings: the grant file and `settings.toml`.
#[derive(Clone)]
pub struct DeviceWindow {
    /// The window, which writes through its editors and shows held changes.
    pub window: Arc<dyn Window>,
    /// The person's settings folder (the grant file and `settings.toml` lie there).
    pub settings: Option<PathBuf>,
}

/// One runtime for every device call of this process, so that an agent a device starts outlives
/// the call (`SPEC-0324` v9 behaviour 9b).
fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RT: OnceLock<Option<tokio::runtime::Runtime>> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("device-mcp")
            .enable_all()
            .build()
            .ok()
    })
    .as_ref()
    .ok_or_else(|| "no runtime for the device's tools".to_owned())
}

type Kept = Mutex<Vec<Arc<ferris_idea_core::agent_host::AgentHost>>>;
static KEPT: LazyLock<Kept> = LazyLock::new(Kept::default);

/// Keeps the agent host of `root` over the calls of a device (`SPEC-0324` v9 behaviour 9b), until
/// [`release_agent_host`].
fn keep_agent_host(root: &Path) {
    let host = ferris_idea_core::agent_host::shared(root);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if !kept.iter().any(|h| Arc::ptr_eq(h, &host)) {
        kept.push(host);
    }
}

/// Lets go of the agent host of `root`, whose window closes: the agents of its devices end with the
/// window like all others there (`SPEC-0393` AK-2).
pub fn release_agent_host(root: &Path) {
    let host = ferris_idea_core::agent_host::shared(root);
    // Taken out under the lock and dropped after it: the last holder of a host ends its agents.
    let _held = {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept.iter().position(|h| Arc::ptr_eq(h, &host));
        at.map(|i| kept.swap_remove(i))
    };
}

impl DeviceWindow {
    /// The MCP server of the window for `root`, with the person's agent rights.
    fn server(&self, root: &Path) -> Result<IdeServer, String> {
        let ws = ferris_idea_core::Workspace::open(root).map_err(|e| e.to_string())?;
        let permissions = match &self.settings {
            Some(dir) => ferris_idea_core::load_agent_permissions(
                &dir.join(ferris_idea_core::GRANT_FILE),
                root,
            ),
            None => ferris_idea_core::agent_permissions(root),
        };
        let mut server =
            IdeServer::with_permissions(ws, permissions).with_window(Arc::clone(&self.window));
        if let Some(dir) = &self.settings {
            server = server.with_ide_settings_file(dir.join("settings.toml"));
        }
        Ok(server)
    }

    /// The tools of the window's MCP server for `root` (`mcp.tools`).
    pub fn tools(&self, root: &Path) -> Result<Value, String> {
        let server = self.server(root)?;
        runtime()?.block_on(crate::call::list_tools(server))
    }

    /// Runs `tool` (a tool name or a capability id) as the device `caller`; `Err` is the tool's
    /// refusal. Blocks until it answers.
    pub fn call_as(
        &self,
        root: &Path,
        caller: &str,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, String> {
        let server = self.server(root)?.for_peer(caller).without_history();
        keep_agent_host(root);
        let response = runtime()?.block_on(crate::call::call_response_as(
            server,
            caller,
            env!("CARGO_PKG_VERSION"),
            tool,
            arguments,
        ))?;
        match crate::call::interpret(&response) {
            // A held write says so in `_meta` (SPEC-0340 v6 behaviour 50); the device must learn
            // that its change waits for the person's review, not that it is on disk.
            crate::call::Answer::Ok(Value::Object(mut v)) => {
                if let Some(meta) = response["result"].get("_meta") {
                    v.entry("_meta").or_insert_with(|| meta.clone());
                }
                Ok(Value::Object(v))
            }
            crate::call::Answer::Ok(v) => Ok(v),
            crate::call::Answer::ToolError(why) => Err(why),
        }
    }

    /// Answers a hosted agent's waiting request for the device `caller` (`SPEC-0324` v11 behaviour
    /// 9c).
    pub fn answer_agent(
        &self,
        root: &Path,
        caller: &str,
        id: &str,
        request: u64,
        seen: &str,
        approve: bool,
    ) -> Result<Value, String> {
        let server = self.server(root)?;
        keep_agent_host(root);
        runtime()?.block_on(server.answer_for_device(caller, id, request, seen, approve))
    }
}

/// `{id, rights, changes}` of the capability a tool name or capability id names: the contract a
/// device's call is checked against (`SPEC-0324` v8 behaviour 9a).
pub fn contract_of(name: &str) -> Option<Value> {
    let c = crate::capabilities::resolve(name)?.capability;
    Some(serde_json::json!({"id": c.id, "rights": c.rights, "changes": c.changes}))
}
