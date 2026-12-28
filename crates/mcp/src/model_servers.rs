//! The tools `model_servers`, `model_server_start` and `model_server_stop` (`SPEC-0350` v2
//! behaviours 19–29, ROADMAP M19.7): start a locally installed Ollama or llama.cpp server on a free
//! loopback port, see the servers Ferris IDEA started, stop one of them, and register a started
//! server as a provider. Starting and stopping need the `run` right; only servers Ferris IDEA
//! started can be stopped. Their own tool router, joined by `build.rs`.

use std::path::PathBuf;
use std::time::Duration;

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_ai::context::mask_secrets;
use ferris_idea_ai::providers::{self as prov, KeySource, Kind, Provider};
use ferris_idea_core::Grant;
use ferris_idea_core::local_model_server::{self as lms, ServerInfo, ServerKind, StartRequest};

use crate::effects::{Change, Dry, RUN, Reach, SETTINGS, TRUSTED, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("model_server_start", &[Change::Processes, Change::Settings], Dry::DryRun(true), &[Reach::Network], &[RUN, SETTINGS, TRUSTED]),
    tool("model_server_stop", &[Change::Processes], Dry::None, &[], &[RUN]),
    tool("model_servers", &[], Dry::None, &[], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("model_server_start", crate::groups::Group::Ide),
    ("model_server_stop", crate::groups::Group::Ide),
    ("model_servers", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    (
        "model_server_start",
        &[
            crate::untrusted::Source::Process,
            crate::untrusted::Source::Web,
        ],
    ),
    ("model_server_stop", &[crate::untrusted::Source::Process]),
    ("model_servers", &[crate::untrusted::Source::Process]),
];

/// Arguments of `model_server_start`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelServerStartArgs {
    /// `ollama` (runs `ollama serve`) or `llamacpp` (runs `llama-server -m <model>`).
    pub kind: String,
    /// Absolute path, named exactly `ollama` or `llama-server`; default: found on PATH.
    pub program: Option<String>,
    /// llamacpp only: absolute path of a .gguf model file.
    pub model: Option<String>,
    /// Port on 127.0.0.1 (1024 to 65535, must be free); default: a free one.
    pub port: Option<u16>,
    /// Seconds to wait until the port listens (1 to 120, default 30).
    pub wait_seconds: Option<u64>,
    /// Register the started server as this provider id (needs `settings` too).
    pub provider: Option<String>,
    /// Dry run (default true); false needs `run`.
    pub dry_run: Option<bool>,
}

/// Arguments of `model_server_stop`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelServerStopArgs {
    /// The id from model_servers or model_server_start.
    pub id: u64,
}

fn invalid(m: impl Into<String>) -> McpError {
    McpError::invalid_params(mask_secrets(&m.into()).0, None)
}

fn internal(m: impl ToString) -> McpError {
    McpError::internal_error(mask_secrets(&m.to_string()).0, None)
}

/// A started server as answered: the error output masked (behaviour 23).
fn server_json(s: &ServerInfo) -> Value {
    let mut v = json!(s);
    v["error_tail"] = json!(mask_secrets(&s.error_tail).0);
    v
}

impl IdeServer {
    /// The provider entry of a started server, with the models it answers (behaviour 28).
    fn started_provider(&self, id: &str, server: &ServerInfo) -> (Provider, Value) {
        let register = self
            .model_files()
            .map(|(file, _)| prov::load(&file, self.workspace.root()).register)
            .unwrap_or_default();
        let found = prov::detect_local(&[server.port], &register)
            .ok()
            .and_then(|mut f| (!f.is_empty()).then(|| f.remove(0)));
        let kind = match server.kind {
            ServerKind::Ollama => Kind::Ollama,
            ServerKind::Llamacpp => Kind::Llamacpp,
        };
        let provider = Provider {
            id: id.to_owned(),
            kind,
            endpoint: server.endpoint.clone(),
            // A llama.cpp server has the key made for this start (behaviour 30).
            key: if server.api_key.is_some() {
                KeySource::Started
            } else {
                KeySource::None
            },
            models: found.as_ref().map(|f| f.models.clone()).unwrap_or_default(),
            enabled: true,
        };
        (provider, json!(found))
    }
}

#[tool_router(router = model_servers_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The local model servers Ferris IDEA started itself (SPEC-0350 v2): per server `id`, `kind` (ollama/llamacpp), `program`, `args`, `model`, `port`, `endpoint` (http://127.0.0.1:<port>/v1), `pid`, `started_at`, `state`, `api_key` (only a note for llama.cpp: a random key per start, in memory only, never shown), `exit_status` and `error_tail` (masked). Servers it did not start are not listed (model_detect_local finds those). Needs no right. States: loading — listens but not ready yet, running or exited."
    )]
    async fn model_servers(&self) -> Result<CallToolResult, McpError> {
        let servers: Vec<Value> = lms::list().iter().map(server_json).collect();
        json_result(json!({
            "servers": servers,
            "bounds": {
                "running": lms::MAX_RUNNING,
                "wait_seconds": lms::MAX_READY.as_secs(),
                "lowest_port": lms::LOWEST_PORT,
            },
        }))
    }

    #[tool(
        description = "Start a locally installed model server on 127.0.0.1: `ollama serve` (OLLAMA_HOST=127.0.0.1:<port>) or `llama-server -m <model.gguf> --alias <file stem> --host 127.0.0.1 --port <port>` with a new random API key in its environment (LLAMA_API_KEY, never in the arguments or answers; Ferris IDEA's own requests send it), nothing else; inherited LLAMA_* settings and OLLAMA_ORIGINS are removed; never downloads or pulls a model, never installs a program. Waits until the server answers its health request (/health, /api/version) — `loading` when it listens but is not ready within the wait — then answers the server, its detected models and the `provider` entry; with `provider` it is registered (needs `settings`). The server is a child of Ferris IDEA, stopped with model_server_stop or when Ferris IDEA quits. Dry run unless `dry_run` false, which needs the `run` right."
    )]
    async fn model_server_start(
        &self,
        Parameters(args): Parameters<ModelServerStartArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kind = ServerKind::named(&args.kind)
            .ok_or_else(|| invalid(format!("`{}` is no kind: ollama or llamacpp", args.kind)))?;
        let request = StartRequest {
            kind,
            program: args.program.as_deref().map(PathBuf::from),
            model: args.model.as_deref().map(PathBuf::from),
            port: args.port,
            ready_within: args.wait_seconds.map(Duration::from_secs),
        };
        let path = std::env::var_os("PATH");
        let plan = lms::plan(&request, path.as_deref()).map_err(invalid)?;
        let dry_run = args.dry_run.unwrap_or(true);
        if dry_run {
            return json_result(json!({
                "dry_run": true,
                "plan": plan,
                "provider": args.provider,
            }));
        }
        self.require(Grant::Run).await?;
        self.require_trusted()?;
        let register = match &args.provider {
            Some(id) => {
                self.require(Grant::Settings).await?;
                let (file, reg) = self.register_for_change()?;
                // The id and the entry are checked before anything starts.
                let mut probe = reg.clone();
                probe
                    .set_provider(Provider {
                        id: id.clone(),
                        kind: match kind {
                            ServerKind::Ollama => Kind::Ollama,
                            ServerKind::Llamacpp => Kind::Llamacpp,
                        },
                        endpoint: format!("http://127.0.0.1:{}/v1", plan.port),
                        key: if plan.api_key.is_some() {
                            KeySource::Started
                        } else {
                            KeySource::None
                        },
                        models: Vec::new(),
                        enabled: true,
                    })
                    .map_err(invalid)?;
                Some((id.clone(), (file, reg)))
            }
            None => None,
        };
        let wait = request.ready_within;
        let server = tokio::task::spawn_blocking(move || lms::start(&plan, wait))
            .await
            .map_err(internal)?
            .map_err(internal)?;
        let id = args.provider.as_deref().unwrap_or(server.kind.name());
        let found = {
            let server = server.clone();
            let this = self.clone();
            let id = id.to_owned();
            tokio::task::spawn_blocking(move || this.started_provider(&id, &server))
                .await
                .map_err(internal)?
        };
        let (provider, detected) = found;
        let mut registered = false;
        if let Some((_, (file, mut reg))) = register {
            let written = reg
                .set_provider(provider.clone())
                .and_then(|_| prov::save(&file, self.workspace.root(), &reg));
            if let Err(e) = written {
                return Err(invalid(format!(
                    "the server runs (id {}), but the provider was not registered: {e}",
                    server.id
                )));
            }
            registered = true;
        }
        json_result(json!({
            "dry_run": false,
            "server": server_json(&server),
            "detected": detected,
            "provider": {
                "id": provider.id,
                "kind": provider.kind.name(),
                "endpoint": provider.endpoint,
                "key": provider.key.name(),
                "models": provider.models,
            },
            "registered": registered,
        }))
    }

    #[tool(
        description = "Stop a local model server Ferris IDEA started (model_servers lists the ids): SIGTERM to its process group, SIGKILL after 5 s (Windows: kill). Only own servers: an unknown id is refused, and no process is named by port or pid. A server that already ended is only removed from the list. Needs the `run` right."
    )]
    async fn model_server_stop(
        &self,
        Parameters(args): Parameters<ModelServerStopArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Run).await?;
        let stopped = tokio::task::spawn_blocking(move || lms::stop(args.id))
            .await
            .map_err(internal)?
            .map_err(invalid)?;
        json_result(json!({"stopped": server_json(&stopped)}))
    }
}
