//! The remote project tools of the MCP server: projects, documents, ports, debugging and commands on
//! a remote host. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

/// Host folders of the agents' remote Java sessions by server and session id: `debug_hot_swap`
/// names their changed files on the host (`SPEC-0322` v10 behaviour 19).
static REMOTE_JAVA: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<(usize, u64), String>>,
> = std::sync::LazyLock::new(Default::default);

/// Arguments of `remote_exec`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteExecArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Program and arguments (each passed as one argument, no shell).
    pub command: Vec<String>,
    /// Absolute working folder on the host (default: the home folder).
    pub cwd: Option<String>,
    /// Time limit in seconds (default 120, at most 600).
    pub timeout: Option<u64>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_project_reconnect` and `remote_documents`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteProjectArgs {
    /// Host the project was opened on.
    pub host: String,
    /// Its folder.
    pub folder: String,
}

/// Arguments of `remote_project_close`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteProjectCloseArgs {
    /// Host the project was opened on.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// `refuse` (default), `save` (needs `write`) or `discard` (needs `quit`).
    pub unsaved: Option<String>,
}

/// Arguments of `remote_port_forward` (SPEC-0318).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemotePortForwardArgs {
    /// Host the remote project was opened on.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The port a program listens on, on the host.
    pub port: u16,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_debug_start` (SPEC-0322).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteDebugStartArgs {
    /// Host the remote project was opened on.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// A run configuration of the host project.
    pub name: Option<String>,
    /// A project-relative document, with `line`, for what a run marker stands for.
    pub doc: Option<String>,
    /// 0-based line in `doc`.
    pub line: Option<u32>,
    /// Breakpoints at host paths or project-relative paths.
    pub breakpoints: Option<Vec<RemoteBreakpointArg>>,
    /// Seconds to wait for the first stop (default 30, at most 300).
    pub wait_seconds: Option<u64>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_debug_attach` (SPEC-0322).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteDebugAttachArgs {
    /// Host the remote project was opened on.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// `native`, `python`, `node` or `java`.
    pub runtime: String,
    /// Process id on the host.
    pub pid: Option<u32>,
    /// Debug port on the host's loopback.
    pub port: Option<u16>,
    /// A container on the host, with `port`.
    pub container: Option<String>,
    /// A pod the host reaches, with `port`.
    pub pod: Option<String>,
    /// The pod's namespace.
    pub namespace: Option<String>,
    /// Folder of the project in the target, for the source mapping.
    pub target_root: Option<String>,
    /// Breakpoints at host paths or project-relative paths.
    pub breakpoints: Option<Vec<RemoteBreakpointArg>>,
    /// Seconds to wait for the first stop (default 30, at most 300).
    pub wait_seconds: Option<u64>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_port_close` (SPEC-0318).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemotePortCloseArgs {
    /// Host the remote project was opened on.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The forward's id (`remote_ports`).
    pub forward: String,
}

#[tool_router(router = remote_project_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The remote projects open in this server and in Ferris IDEA's project windows (SPEC-0317, Experimental): host, folder, state; `window: true` for a project shown in a window. Never the resume token. Also: round trip of a heartbeat, backend version and platform, pending edits and unsaved documents. States: connected, reconnecting with the attempt and the time left of the host's reattach period, disconnected."
    )]
    pub(crate) async fn remote_projects(&self) -> Result<CallToolResult, McpError> {
        let projects = self.remote_projects.clone();
        let list = tokio::task::spawn_blocking(move || {
            let mut out: Vec<serde_json::Value> = projects
                .lock()
                .map(|mut m| m.values_mut().map(|p| p.describe()).collect())
                .unwrap_or_default();
            // The projects of the windows (SPEC-0317 v3 behaviour 20).
            out.extend(
                ferris_idea_remote::live::open_projects()
                    .iter()
                    .map(ferris_idea_remote::LiveProject::describe),
            );
            out.sort_by_key(|v| (v["host"].to_string(), v["folder"].to_string()));
            out
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(serde_json::json!({ "projects": list }))
    }

    #[tool(
        description = "Reconnect a remote project at once (SPEC-0317, Experimental): resumes the session through `ferris-idea serve --attach`, or when the backend is gone starts a new one and reconciles each document. Needs the `ssh` right; logged. Resume: missed changes replayed, pending edits applied once. Outcomes: followed: the host file was unchanged and the edits went to the new backend; kept: the host file changed, the window's text stays as a local version."
    )]
    pub(crate) async fn remote_project_reconnect(
        &self,
        Parameters(args): Parameters<RemoteProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let key = format!("{}|{}", args.host, args.folder);
        let projects = self.remote_projects.clone();
        let in_window = Self::window_remote(&args.host, &args.folder);
        let outcome = tokio::task::spawn_blocking(move || {
            let mut map = projects
                .lock()
                .map_err(|_| "the remote projects are not available".to_owned())?;
            if !map.contains_key(&key)
                && let Some(live) = in_window
            {
                drop(map);
                return live
                    .reconnect_wait()
                    .map(|r| serde_json::json!({ "outcome": r, "project": live.describe() }))
                    .map_err(|e| e.to_string());
            }
            let p = map.get_mut(&key).ok_or_else(|| {
                "no remote project for this host and folder; open it with remote_project_open"
                    .to_owned()
            })?;
            p.reconnect()
                .map(|r| serde_json::json!({ "outcome": r, "project": p.describe() }))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_project_reconnect",
                "host": args.host, "folder": args.folder, "ok": outcome.is_ok(),
            }),
        )?;
        json_result(outcome.map_err(|e| McpError::invalid_params(e, None))?)
    }

    #[tool(
        description = "Close a remote project (SPEC-0317, Experimental). Dry run by default: lists the unsaved remote files and pending edits. A real close takes `unsaved`: `refuse` (default: nothing happens while files are unsaved), `save` (saves them on the host first; needs the `write` right) or `discard` (needs `quit`, as losing unsaved work does); the backend ends when no client is left. Logged."
    )]
    pub(crate) async fn remote_project_close(
        &self,
        Parameters(args): Parameters<RemoteProjectCloseArgs>,
    ) -> Result<CallToolResult, McpError> {
        let key = format!("{}|{}", args.host, args.folder);
        let policy = match args.unsaved.as_deref().unwrap_or("refuse") {
            "refuse" => ferris_idea_remote::Unsaved::Refuse,
            "save" => ferris_idea_remote::Unsaved::Save,
            "discard" => ferris_idea_remote::Unsaved::Discard,
            other => {
                return Err(McpError::invalid_params(
                    format!("unsaved must be refuse, save or discard, not {other}"),
                    None,
                ));
            }
        };
        let missing = || {
            McpError::invalid_params(
                "no remote project for this host and folder; open it with remote_project_open",
                None,
            )
        };
        let in_window = Self::window_remote(&args.host, &args.folder);
        if args.dry_run.unwrap_or(true) {
            let projects = self.remote_projects.clone();
            let k = key.clone();
            let plan = tokio::task::spawn_blocking(move || {
                let own = projects.lock().ok().and_then(|mut m| {
                    m.get_mut(&k).map(|p| {
                        let d = p.describe();
                        serde_json::json!({
                            "dry_run": true, "unsaved": p.unsaved(),
                            "pending_edits": d["pending_edits"], "state": d["state"],
                        })
                    })
                });
                own.or_else(|| {
                    in_window.map(|live| {
                        let d = live.describe();
                        serde_json::json!({
                            "dry_run": true, "unsaved": live.unsaved(), "window": true,
                            "pending_edits": d["pending_edits"], "state": d["state"],
                        })
                    })
                })
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            return json_result(plan.ok_or_else(missing)?);
        }
        match policy {
            ferris_idea_remote::Unsaved::Save => {
                self.require(ferris_idea_core::Grant::Write).await?
            }
            ferris_idea_remote::Unsaved::Discard => {
                self.require(ferris_idea_core::Grant::Quit).await?
            }
            // Closing ends a session: a project this server opened needs the right that
            // reached its host, a project of a window the right to close windows
            // (SPEC-0053 v8 behaviour 13).
            ferris_idea_remote::Unsaved::Refuse => {
                let own = self
                    .remote_projects
                    .lock()
                    .is_ok_and(|map| map.contains_key(&key));
                let right = if own {
                    ferris_idea_core::Grant::Ssh
                } else {
                    ferris_idea_core::Grant::Quit
                };
                self.require(right).await?;
            }
        }
        let projects = self.remote_projects.clone();
        let k = key.clone();
        let window_project = Self::window_remote(&args.host, &args.folder);
        let closed = tokio::task::spawn_blocking(move || {
            let mut map = projects
                .lock()
                .map_err(|_| "the remote projects are not available".to_owned())?;
            // A project of a window: closing ends the session and the window closes itself.
            if !map.contains_key(&k)
                && let Some(live) = window_project
            {
                drop(map);
                return live.close(policy).map_err(|e| e.to_string());
            }
            let p = map.get_mut(&k).ok_or_else(|| {
                "no remote project for this host and folder; open it with remote_project_open"
                    .to_owned()
            })?;
            let unsaved = p.close(policy).map_err(|e| e.to_string())?;
            map.remove(&k);
            Ok::<_, String>(unsaved)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_project_close",
                "host": args.host, "folder": args.folder, "unsaved": args.unsaved, "ok": closed.is_ok(),
            }),
        )?;
        let unsaved = closed.map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "dry_run": false, "closed": true, "unsaved": unsaved }))
    }

    #[tool(
        description = "The open documents of a remote project (SPEC-0317, Experimental) with their revision on the backend. Document fields: pending (unacknowledged) edits, modified flag, whether a recovery copy exists, whether a local version was kept and whether the host file changed under unsaved edits."
    )]
    pub(crate) async fn remote_documents(
        &self,
        Parameters(args): Parameters<RemoteProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let key = format!("{}|{}", args.host, args.folder);
        let projects = self.remote_projects.clone();
        let in_window = Self::window_remote(&args.host, &args.folder);
        let docs = tokio::task::spawn_blocking(move || {
            projects
                .lock()
                .ok()
                .and_then(|mut m| m.get_mut(&key).map(|p| p.documents()))
                .or_else(|| in_window.map(|live| live.documents()))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(docs.ok_or_else(|| {
            McpError::invalid_params(
                "no remote project for this host and folder; open it with remote_project_open",
                None,
            )
        })?)
    }

    #[tool(
        description = "Ports of an open remote project (SPEC-0318, Experimental): the TCP ports that programs started on the host by its terminals and runs listen on and the forwards open now with their local loopback address. Port fields: port, address, program, kind: `service`, `debug` or `database`."
    )]
    pub(crate) async fn remote_ports(
        &self,
        Parameters(args): Parameters<RemoteProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut listed = self
            .host_call(&args.host, &args.folder, "port.list", serde_json::json!({}))
            .await?;
        listed["forwards"] =
            serde_json::json!(ferris_idea_remote::ports::list(&args.host, &args.folder));
        json_result(listed)
    }

    #[tool(
        description = "Forward a port of an open remote project's host to this computer (SPEC-0318, Experimental): the local end listens on 127.0.0.1 only (same port number when free), each connection goes through the encrypted session to 127.0.0.1 on the host. Debug ports are refused — the debugger reaches them through the session; database ports are refused for agents, because a forwarded port can be reached by every user of this computer and only the user may confirm that. Dry run by default: says what would happen; dry_run=false needs the `ports` right and is logged. Debug servers: JDWP, debugpy, lldb-server, gdbserver, Node inspector."
    )]
    pub(crate) async fn remote_port_forward(
        &self,
        Parameters(args): Parameters<RemotePortForwardArgs>,
    ) -> Result<CallToolResult, McpError> {
        let listed = self
            .host_call(&args.host, &args.folder, "port.list", serde_json::json!({}))
            .await?;
        let detected = listed["detected"]
            .as_array()
            .and_then(|a| a.iter().find(|d| d["port"] == args.port).cloned());
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true, "port": args.port, "detected": detected,
                "local": format!("127.0.0.1:{} (or a free port)", args.port),
                "target": format!("127.0.0.1:{} on the host", args.port),
                "needs": "the user-granted `ports` right",
            }));
        }
        self.require(ferris_idea_core::Grant::Ports).await?;
        let conn = self
            .remote_connection(&args.host, &args.folder)
            .ok_or_else(|| McpError::invalid_params("the remote project is not connected", None))?;
        let (host, folder, port) = (args.host.clone(), args.folder.clone(), args.port);
        let answer = tokio::task::spawn_blocking(move || {
            ferris_idea_remote::ports::forward(
                &conn,
                &host,
                &folder,
                port,
                None,
                ferris_idea_remote::ports::Asker::Agent,
            )
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_port_forward", "host": args.host,
                "folder": args.folder, "port": args.port, "ok": answer.is_ok(),
            }),
        )?;
        json_result(answer.map_err(|e| {
            McpError::invalid_params(
                format!(
                    "{}: {}{}",
                    e.code.as_str(),
                    e.message,
                    e.hint.map(|h| format!(" ({h})")).unwrap_or_default()
                ),
                None,
            )
        })?)
    }

    #[tool(
        description = "Debug a run configuration (or the run marker at doc+line) of an open remote project on its host (SPEC-0322, Experimental): the adapter runs on the host, nothing opens a port here. Dry run by default: returns the host's plan; dry_run=false needs the `debug` right and returns a session id for debug_resume, debug_evaluate and the other debug_* tools."
    )]
    pub(crate) async fn remote_debug_start(
        &self,
        Parameters(args): Parameters<RemoteDebugStartArgs>,
    ) -> Result<CallToolResult, McpError> {
        let params = match (&args.name, &args.doc) {
            (Some(n), _) => serde_json::json!({ "name": n }),
            (None, Some(d)) => {
                serde_json::json!({ "context": { "doc": d, "line": args.line.unwrap_or(0) } })
            }
            _ => {
                return Err(McpError::invalid_params(
                    "give a run configuration `name` or `doc` and `line`",
                    None,
                ));
            }
        };
        let plan = self
            .host_call(&args.host, &args.folder, "dap.plan", params)
            .await?;
        if args.dry_run.unwrap_or(true) {
            return json_result(
                serde_json::json!({ "dry_run": true, "plan": plan, "needs": "the user-granted `debug` right" }),
            );
        }
        self.require(ferris_idea_core::Grant::Debug).await?;
        self.require_trusted()?;
        let kind = ferris_idea_debugger::Kind::from_wire(plan["kind"].as_str().unwrap_or_default())
            .ok_or_else(|| McpError::invalid_params("unknown program kind", None))?;
        if kind == ferris_idea_debugger::Kind::Go {
            let words: Vec<String> =
                serde_json::from_value(plan["args"].clone()).unwrap_or_default();
            ferris_idea_debugger::go_command(&words)
                .map_err(|e| McpError::invalid_params(e, None))?;
        }
        let launch = remote_launch_arguments(kind, &plan);
        let mut params = serde_json::json!({});
        if kind == ferris_idea_debugger::Kind::Java {
            params["main_class"] = plan["program"].clone();
        }
        if !plan["prepare"].as_str().unwrap_or_default().is_empty() {
            params["prepare"] = plan["prepare"].clone();
        }
        let root = plan["root"].as_str().unwrap_or_default().to_owned();
        let breakpoints = remote_breakpoints(&args.breakpoints, &root);
        let link = self.debug_link(&args.host, &args.folder)?;
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(30).clamp(1, 300));
        let log_root = self.workspace.root().to_path_buf();
        self.log(
            &log_root,
            serde_json::json!({ "time": unix_time(), "tool": "remote_debug_start", "host": args.host, "folder": args.folder, "plan": plan["name"] }),
        )?;
        let java = kind == ferris_idea_debugger::Kind::Java;
        let host_root = root.clone();
        let task = tokio::task::spawn_blocking(move || {
            let mut debug = ferris_idea_remote::host_debug::start_host_debug(
                &link,
                kind.adapter_name(),
                params,
                None,
            )
            .map_err(|e| ferris_idea_debugger::DapError::Start(e.message))?;
            if java {
                // Settings, hot swap and exception types go to the jdtls on the host; the agent's
                // paths are host paths, so the host folder stands in (SPEC-0322 v10 behaviour 19).
                use ferris_idea_remote::host_debug::{java_exception_types, java_host};
                let session = debug.adapter.session.clone();
                debug.client = debug
                    .client
                    .with_exception_types(java_exception_types(&link, &session))
                    .with_host(Box::new(java_host(
                        &link,
                        &session,
                        std::path::Path::new(&root),
                    )));
            }
            let (mut launch, id) = (launch, kind.adapter_name());
            if let Some(c) = &debug.adapter.classpath {
                launch["modulePaths"] = c["modules"].clone();
                launch["classPaths"] = c["classes"].clone();
                if !c["project"].is_null() {
                    launch["projectName"] = c["project"].clone();
                }
            }
            let special = ferris_idea_debugger::SpecialBreakpoints::default();
            let started = if matches!(
                kind,
                ferris_idea_debugger::Kind::Node | ferris_idea_debugger::Kind::PackageScript
            ) {
                ferris_idea_debugger::DebugSession::launch_js_on(
                    debug.connect,
                    "launch",
                    launch,
                    &breakpoints,
                    &special,
                    Box::new(debug.client),
                )
            } else {
                let id = if kind == ferris_idea_debugger::Kind::Java {
                    "java"
                } else {
                    id
                };
                ferris_idea_debugger::DebugSession::launch_on(
                    debug.client,
                    id,
                    launch,
                    &breakpoints,
                    &special,
                )
            };
            let (mut session, placed) = started?;
            let state = session.wait_state(wait, DEBUG_FRAMES)?;
            Ok((session, placed, state))
        });
        let started = self.finish_remote_debug(task).await?;
        if java {
            self.remember_remote_java(&started, host_root);
        }
        Ok(started)
    }

    /// Notes the host folder of a started remote Java session for `debug_hot_swap`.
    fn remember_remote_java(&self, started: &CallToolResult, root: String) {
        let id = serde_json::to_value(started)
            .ok()
            .and_then(|v| v["content"][0]["text"].as_str().map(str::to_owned))
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["session"].as_u64());
        if let (Some(id), Ok(mut roots)) = (id, REMOTE_JAVA.lock()) {
            roots.insert((self.debug_key(), id), root);
        }
    }

    /// The debug link to a remote project this server holds, while it is connected: it follows
    /// the project's connection, so a session waits through a break and goes on after
    /// `remote_project_reconnect`, and ends with a reason once the project is closed
    /// (`SPEC-0322` v13 behaviour 19).
    pub(crate) fn held_link(
        &self,
        host: &str,
        folder: &str,
    ) -> Option<ferris_idea_remote::host_debug::HostLink> {
        use ferris_idea_remote::host_debug::{HostLink, Reach};
        let key = format!("{host}|{folder}");
        let projects = self.remote_projects.clone();
        projects
            .lock()
            .ok()?
            .get(&key)
            .and_then(|p| p.session.connection())?;
        Some(HostLink::Held(Arc::new(move || {
            // A reconnection holds the map; meanwhile the project counts as away.
            match projects.try_lock() {
                Ok(map) => match map.get(&key) {
                    Some(p) => p.session.connection().map_or(Reach::Away, Reach::Connected),
                    None => Reach::Closed,
                },
                Err(std::sync::TryLockError::WouldBlock) => Reach::Away,
                Err(std::sync::TryLockError::Poisoned(_)) => Reach::Closed,
            }
        })))
    }

    fn debug_key(&self) -> usize {
        Arc::as_ptr(&self.debug_sessions) as *const () as usize
    }

    /// The host folder of remote Java session `id`; `forget` drops it (the session ended).
    pub(crate) fn remote_java_root(&self, id: u64, forget: bool) -> Option<String> {
        let mut roots = REMOTE_JAVA.lock().ok()?;
        let key = (self.debug_key(), id);
        if forget {
            roots.remove(&key)
        } else {
            roots.get(&key).cloned()
        }
    }

    #[tool(
        description = "Attach a debugger to a process, a debug port, a container or a pod of an open remote project's host (SPEC-0322, Experimental). The adapter runs on the host; an agent may only name a port on the host's own loopback, a container or a pod. Dry run by default; dry_run=false needs the `debug` right and returns a session id for the debug_* tools."
    )]
    pub(crate) async fn remote_debug_attach(
        &self,
        Parameters(args): Parameters<RemoteDebugAttachArgs>,
    ) -> Result<CallToolResult, McpError> {
        let runtime = ferris_idea_debugger::Runtime::parse(&args.runtime).ok_or_else(|| {
            McpError::invalid_params(
                format!(
                    "runtime `{}`: native, python, node, java or go",
                    args.runtime
                ),
                None,
            )
        })?;
        // Go only as a headless Delve server on a port of the host's loopback, which speaks DAP
        // itself (SPEC-0322 v7 behaviour 10, AK-18); other Go programs are started instead.
        if runtime == ferris_idea_debugger::Runtime::Go
            && (args.port.is_none()
                || args.pid.is_some()
                || args.container.is_some()
                || args.pod.is_some())
        {
            return Err(McpError::invalid_params(
                "Go on a host: attach to a headless Delve server by its `port` on the host's loopback, or start the program (remote_debug_start, SPEC-0147 v3)",
                None,
            ));
        }
        let attach = match (&args.pid, &args.container, &args.pod, args.port) {
            (Some(pid), None, None, None) => serde_json::json!({ "kind": "pid", "pid": pid }),
            (None, Some(c), None, Some(port)) => {
                serde_json::json!({ "kind": "docker", "container": c, "port": port })
            }
            (None, None, Some(pod), Some(port)) => {
                serde_json::json!({ "kind": "pod", "pod": pod, "namespace": args.namespace, "port": port })
            }
            (None, None, None, Some(port)) => {
                serde_json::json!({ "kind": "address", "host": "127.0.0.1", "port": port })
            }
            _ => {
                return Err(McpError::invalid_params(
                    "give a pid, a port, or a container or pod with its port",
                    None,
                ));
            }
        };
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true, "adapter": runtime.adapter_name(), "attach": attach,
                "needs": "the user-granted `debug` right",
            }));
        }
        self.require(ferris_idea_core::Grant::Debug).await?;
        self.require_trusted()?;
        let link = self.debug_link(&args.host, &args.folder)?;
        let adapters = self
            .host_call(
                &args.host,
                &args.folder,
                "dap.adapters",
                serde_json::json!({}),
            )
            .await?;
        let root = adapters["root"].as_str().unwrap_or_default().to_owned();
        let breakpoints = remote_breakpoints(&args.breakpoints, &root);
        let target_root = args.target_root.clone();
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(30).clamp(1, 300));
        let log_root = self.workspace.root().to_path_buf();
        self.log(
            &log_root,
            serde_json::json!({ "time": unix_time(), "tool": "remote_debug_attach", "host": args.host, "folder": args.folder, "attach": attach }),
        )?;
        self.finish_remote_debug(tokio::task::spawn_blocking(move || {
            use ferris_idea_debugger::{Runtime, Target};
            let params = serde_json::json!({ "mode": "attach", "attach": attach });
            let debug = ferris_idea_remote::host_debug::start_host_debug(
                &link,
                runtime.adapter_name(),
                params,
                None,
            )
            .map_err(|e| ferris_idea_debugger::DapError::Start(e.message))?;
            let target = match (&debug.adapter.address, debug.adapter.pid) {
                (Some((host, port)), _) => Target::Address {
                    host: host.clone(),
                    port: *port,
                },
                (None, Some(pid)) => Target::Pid(pid),
                _ => {
                    return Err(ferris_idea_debugger::DapError::Start(
                        "no attach target".into(),
                    ));
                }
            };
            let mut arguments = ferris_idea_debugger::attach_arguments(
                runtime,
                &target,
                std::path::Path::new(&root),
            )
            .map_err(ferris_idea_debugger::DapError::Start)?;
            let mappings = match target_root {
                Some(f) => vec![(root.clone(), f)],
                None => debug.adapter.mappings.clone(),
            };
            ferris_idea_debugger::with_source_map(runtime, &mut arguments, &mappings);
            let special = ferris_idea_debugger::SpecialBreakpoints::default();
            let (mut session, placed) = if runtime == Runtime::Node {
                ferris_idea_debugger::DebugSession::launch_js_on(
                    debug.connect,
                    "attach",
                    arguments,
                    &breakpoints,
                    &special,
                    Box::new(debug.client),
                )?
            } else {
                let id = if runtime == Runtime::Java {
                    "java"
                } else {
                    runtime.adapter_name()
                };
                ferris_idea_debugger::DebugSession::attach_on(
                    debug.client,
                    id,
                    arguments,
                    &breakpoints,
                    &special,
                )?
            };
            let state = session.wait_state(wait, DEBUG_FRAMES)?;
            Ok((session, placed, state))
        }))
        .await
    }

    #[tool(
        description = "Close a port forward of a remote project (SPEC-0318, Experimental): the local listener stops and the host side closes its connections. Returns whether one was open."
    )]
    pub(crate) async fn remote_port_close(
        &self,
        Parameters(args): Parameters<RemotePortCloseArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Closing a forward needs the right that opens one (SPEC-0053 v8 behaviour 13).
        self.require(ferris_idea_core::Grant::Ports).await?;
        let conn = self.remote_connection(&args.host, &args.folder);
        let closed = ferris_idea_remote::ports::close(
            conn.as_ref(),
            &args.host,
            &args.folder,
            &args.forward,
        );
        json_result(serde_json::json!({ "closed": closed }))
    }

    #[tool(
        description = "Run a program on an SSH host without a shell: every element of `command` is passed as one argument, in `cwd` (default: the home folder), within `timeout` seconds (default 120, at most 600). Dry run by default: returns the ssh command line; dry_run=false needs both the `ssh` and `run` rights, is logged and returns exit code, stdout and stderr (each capped at 256 KiB)."
    )]
    pub(crate) async fn remote_exec(
        &self,
        Parameters(args): Parameters<RemoteExecArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.command.is_empty() || args.command[0].trim().is_empty() {
            return Err(McpError::invalid_params("the command is empty", None));
        }
        let timeout = args.timeout.unwrap_or(120).clamp(1, 600);
        let r = self.remote(&args.host);
        if args.dry_run.unwrap_or(true) {
            let line = r
                .line(ferris_idea_remote::SshPurpose::Host)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?
                .argv();
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_run": { "ssh": line, "command": args.command, "cwd": args.cwd, "timeout": timeout },
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let (command, cwd) = (args.command.clone(), args.cwd.clone());
        let started = std::time::Instant::now();
        let result = tokio::task::spawn_blocking(move || {
            let limit = std::time::Duration::from_secs(timeout);
            match cwd {
                Some(dir) => {
                    let mut argv: Vec<&str> = vec![dir.as_str()];
                    argv.extend(command.iter().map(String::as_str));
                    r.sh(
                        r#"cd -- "$1" || exit 126; shift; exec "$@""#,
                        &argv,
                        None,
                        limit,
                    )
                }
                None => r.exec(&command, None, limit),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "remote_exec",
                "host": args.host,
                "command": args.command,
                "exit_code": result.as_ref().ok().and_then(|o| o.exit_code),
            }),
        )?;
        let out = result.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let cap = |b: &[u8]| {
            // UTF-16 output of Windows programs (`wsl.exe`) decoded, not NUL after every letter.
            let text = ferris_idea_remote::console_text(b);
            text.chars().take(256 * 1024).collect::<String>()
        };
        json_result(serde_json::json!({
            "dry_run": false,
            "exit_code": out.exit_code,
            "stdout": cap(&out.stdout),
            "stderr": cap(out.stderr.as_bytes()),
            "millis": started.elapsed().as_millis() as u64,
        }))
    }
}

/// One breakpoint of `remote_debug_start` or `remote_debug_attach`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteBreakpointArg {
    /// Host path or path relative to the project.
    pub path: String,
    /// 1-based line.
    pub line: u64,
}

/// The breakpoints of a remote debug tool: relative paths are the project's.
fn remote_breakpoints(
    list: &Option<Vec<RemoteBreakpointArg>>,
    root: &str,
) -> std::collections::BTreeMap<std::path::PathBuf, Vec<ferris_idea_debugger::SourceBreakpoint>> {
    let mut map: std::collections::BTreeMap<_, Vec<_>> = Default::default();
    for b in list.iter().flatten() {
        let path = if b.path.starts_with('/') {
            std::path::PathBuf::from(&b.path)
        } else {
            std::path::Path::new(root).join(&b.path)
        };
        map.entry(path)
            .or_default()
            .push(ferris_idea_debugger::SourceBreakpoint {
                line: b.line,
                ..Default::default()
            });
    }
    map
}

/// The launch request for a host plan (SPEC-0322; the same shapes as the window's).
fn remote_launch_arguments(
    kind: ferris_idea_debugger::Kind,
    plan: &serde_json::Value,
) -> serde_json::Value {
    use ferris_idea_debugger::Kind;
    let (program, args, cwd, env) = (&plan["program"], &plan["args"], &plan["cwd"], &plan["env"]);
    match kind {
        Kind::Python => {
            let mut a = serde_json::json!({
                "type": "python", "request": "launch", "program": program, "args": args,
                "cwd": cwd, "env": env, "console": "internalConsole", "justMyCode": true,
                "stopOnEntry": false,
            });
            if !plan["interpreter"].is_null() {
                a["python"] = plan["interpreter"].clone();
            }
            a
        }
        Kind::Java => serde_json::json!({
            "type": "java", "request": "launch", "mainClass": program, "args": "",
            "cwd": cwd, "env": env, "console": "internalConsole", "stopOnEntry": false,
        }),
        Kind::Kotlin => serde_json::json!({ "projectRoot": cwd, "mainClass": program, "cwd": cwd }),
        // The words after `go`, checked before the start (SPEC-0039 v7 behaviour 11).
        Kind::Go => {
            let words: Vec<String> = serde_json::from_value(args.clone()).unwrap_or_default();
            let env: std::collections::BTreeMap<String, String> =
                serde_json::from_value(env.clone()).unwrap_or_default();
            let cwd = std::path::PathBuf::from(cwd.as_str().unwrap_or_default());
            ferris_idea_debugger::go_launch(&words, &cwd, &env).unwrap_or_default()
        }
        Kind::Node | Kind::PackageScript => {
            let args: Vec<String> = serde_json::from_value(args.clone()).unwrap_or_default();
            let env: std::collections::BTreeMap<String, String> =
                serde_json::from_value(env.clone()).unwrap_or_default();
            let path = std::path::PathBuf::from(program.as_str().unwrap_or_default());
            let cwd = std::path::PathBuf::from(cwd.as_str().unwrap_or_default());
            ferris_idea_debugger::node_launch(
                &path,
                (kind == Kind::PackageScript).then_some(path.as_path()),
                &args,
                &cwd,
                &env,
            )
        }
        Kind::Native | Kind::Browser => {
            let env: Vec<String> = env
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()))
                        .collect()
                })
                .unwrap_or_default();
            serde_json::json!({
                "program": program, "args": args, "cwd": cwd, "env": env, "stopOnEntry": false,
            })
        }
    }
}
