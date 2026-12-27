//! The remote tools of the MCP server: hosts, files, backends, pairing, devices and remote access.
//! Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

/// Arguments of `remote_list`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteListArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute folder on the host (default: the home folder).
    pub path: Option<String>,
}

/// Arguments of `remote_read`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteReadArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute path of the file on the host.
    pub path: String,
}

/// Arguments of `remote_write`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteWriteArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute path of the file on the host.
    pub path: String,
    /// New content (UTF-8).
    pub content: String,
    /// `remote_read`'s `stamp`; refused when the file changed since. Omit for a new file, which
    /// must not exist.
    pub expected_stamp: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_create`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteCreateArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute path of the new file or folder on the host.
    pub path: String,
    /// `file` (default, empty) or `dir`.
    pub kind: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_rename`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteRenameArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute path of the entry.
    pub from: String,
    /// Absolute new path; must not exist yet, its folder must.
    pub to: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_delete`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteDeleteArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute path of the file, link or folder.
    pub path: String,
    /// Delete a non-empty folder with everything in it (default false).
    pub recursive: Option<bool>,
    /// Only describe the change (default true; reads how many entries a folder holds).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_backend_start` and `remote_backend_stop`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteBackendArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`.
    pub host: String,
    /// Absolute project folder on the host.
    pub folder: String,
    /// Dry run (default true; start only).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_host_probe`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteHostArgs {
    /// Any host string: SSH host, `docker://`, `podman://`, `k8s://`, `wsl://` or `paired://`.
    pub host: String,
}

/// Arguments of `remote_pair_start`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemotePairArgs {
    /// Address of the listener: `host:port`.
    pub address: String,
    /// The 10-character code `ferris-idea serve --pair` showed.
    pub code: String,
}

/// Arguments of `remote_host_add` (`SPEC-0121` v5 behaviour 7).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteHostAddArgs {
    /// The alias to connect with: 1–64 letters, digits, `.`, `_`, `-`, starting with a letter or
    /// digit; not a host of either list yet.
    pub alias: String,
    /// The host name or address (letters, digits, `.`, `-`, `:`).
    pub hostname: String,
    /// The port (default 22).
    pub port: Option<u16>,
    /// The login user (default: the local one).
    pub user: Option<String>,
    /// Private key file, absolute or `~/…`; never copied. Without it the user's keys and agent are
    /// used.
    pub identity_file: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_host_remove`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteHostRemoveArgs {
    /// The alias of one of Ferris IDEA's own hosts.
    pub alias: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_pair_forget`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteForgetArgs {
    /// Address of the paired host: `host:port`.
    pub address: String,
}

/// Arguments of the device tools naming one device (`SPEC-0324`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DeviceArgs {
    /// Fingerprint of the paired device.
    pub fingerprint: String,
}

/// Arguments of `device_restrict`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DeviceRestrictArgs {
    /// Fingerprint of the paired device.
    pub fingerprint: String,
    /// The rights to keep: a subset of the device's rights. `view` always stays.
    pub rights: Vec<String>,
}

/// Arguments of `device_log`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DeviceLogArgs {
    /// Fingerprint of one device; all when absent.
    pub fingerprint: Option<String>,
    /// Newest lines to return (default 100, at most 2000).
    pub limit: Option<usize>,
}

/// Arguments of `remote_pair_add_path`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteAddPathArgs {
    /// Address of the paired host: `host:port`.
    pub address: String,
    /// Another path to the same host: `host:port` or `<alias>[:port]@ssh`.
    pub path: String,
}

/// Arguments of `web_endpoint_check` (`SPEC-0325`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WebEndpointCheckArgs {
    /// Address of the endpoint: `wss://host[:port]`.
    pub url: String,
    /// PEM file of the certificate authority to trust for this check.
    pub ca_file: String,
}

/// Arguments of `remote_backend_call`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteBackendCallArgs {
    /// Host the backend was started on.
    pub host: String,
    /// Its project folder.
    pub folder: String,
    /// Tool of the backend, e.g. `search_in_files`.
    pub tool: String,
    /// The tool's arguments.
    #[serde(default)]
    pub arguments: serde_json::Value,
}

#[tool_router(router = remote_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "SSH hosts: Ferris IDEA's own host list first (`source` \"ferris-idea\", changed with remote_host_add and remote_host_remove), then the hosts of `~/.ssh/config` and its includes (`source` \"ssh_config\", never changed by Ferris IDEA), each with its `config` file and what `ssh -G` resolves; nothing is connected. Use an alias as `host` in the other remote_* tools, or `[user@]host[:port]`."
    )]
    pub(crate) async fn remote_hosts(&self) -> Result<CallToolResult, McpError> {
        let extra = self.ssh_extra.clone();
        let hosts = tokio::task::spawn_blocking(move || ferris_idea_remote::host_list(&extra))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        json_result(serde_json::json!({ "hosts": hosts }))
    }

    #[tool(
        description = "Add a host to Ferris IDEA's own SSH host list (an OpenSSH config in the user's settings folder; `~/.ssh/config` is never written). Values are checked strictly; the identity file is referenced by path, never copied. No password is kept; unknown host keys are refused when connecting. Dry run unless `dry_run` false, which needs the `settings` and `ssh` rights and is logged."
    )]
    pub(crate) async fn remote_host_add(
        &self,
        Parameters(args): Parameters<RemoteHostAddArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            // Ferris IDEA's host list is the user's own setting (SPEC-0053 v8 behaviour 12), and the
            // host is a destination Ferris IDEA connects to later.
            self.require(ferris_idea_core::Grant::Settings).await?;
            self.require(ferris_idea_core::Grant::Ssh).await?;
        }
        let files = ferris_idea_remote::host_files().ok_or_else(|| {
            McpError::invalid_params(ferris_idea_remote::HostFileError::NoFiles.to_string(), None)
        })?;
        let host = ferris_idea_remote::OwnHost {
            alias: args.alias,
            hostname: args.hostname,
            port: args.port,
            user: args.user,
            identity_file: args.identity_file,
        };
        let file = files.own.display().to_string();
        let added = tokio::task::spawn_blocking(move || {
            ferris_idea_remote::add_host(&files, &host, dry_run)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if !dry_run {
            self.log(
                self.workspace.root(),
                serde_json::json!({
                    "time": unix_time(), "tool": "remote_host_add",
                    "alias": added.alias, "applied": true,
                }),
            )?;
        }
        json_result(serde_json::json!({ "applied": !dry_run, "host": added, "config": file }))
    }

    #[tool(
        description = "Remove a host from Ferris IDEA's own SSH host list; a host of `~/.ssh/config` is refused, Ferris IDEA never changes that file. Dry run by default; applying it needs the `settings` right; logged."
    )]
    pub(crate) async fn remote_host_remove(
        &self,
        Parameters(args): Parameters<RemoteHostRemoveArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(ferris_idea_core::Grant::Settings).await?;
        }
        let files = ferris_idea_remote::host_files().ok_or_else(|| {
            McpError::invalid_params(ferris_idea_remote::HostFileError::NoFiles.to_string(), None)
        })?;
        let alias = args.alias.clone();
        let removed = tokio::task::spawn_blocking(move || {
            ferris_idea_remote::remove_host(&files, &alias, dry_run)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if !dry_run {
            self.log(
                self.workspace.root(),
                serde_json::json!({
                    "time": unix_time(), "tool": "remote_host_remove",
                    "alias": removed.alias, "applied": true,
                }),
            )?;
        }
        json_result(serde_json::json!({ "applied": !dry_run, "host": removed }))
    }

    #[tool(
        description = "List a folder on an SSH host (default: the home folder): resolved absolute path, then folders and files by name with a flag for symbolic links. Uses the system ssh with the user's keys and agent, batch mode and strict host key checking (unknown or changed host keys are refused with what to do). Needs the `ssh` right."
    )]
    pub(crate) async fn remote_list(
        &self,
        Parameters(args): Parameters<RemoteListArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let out = tokio::task::spawn_blocking(move || {
            let dir = match args.path {
                Some(p) => r.resolve_dir(&p)?,
                None => r.home()?,
            };
            let entries = r.list(&dir)?;
            Ok::<_, ferris_idea_remote::RemoteError>((dir, entries))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "path": out.0, "entries": out.1 }))
    }

    #[tool(
        description = "Read a file on an SSH host (at most 10 MiB) as UTF-8 text (invalid bytes replaced) with its `stamp` (POSIX cksum; SHA-256 and size on a Windows host), to pass to `remote_write` so a change made on the host meanwhile is not overwritten. Needs the `ssh` right."
    )]
    pub(crate) async fn remote_read(
        &self,
        Parameters(args): Parameters<RemoteReadArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let path = args.path.clone();
        let file = tokio::task::spawn_blocking(move || r.read(&path))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({
            "path": args.path,
            "stamp": file.stamp,
            "content": String::from_utf8_lossy(&file.bytes),
        }))
    }

    #[tool(
        description = "Write a file on an SSH host (temporary file renamed into place, mode kept). With `expected_stamp` (from `remote_read`) a file changed meanwhile is left alone: error `conflict` with `expected_stamp` and `host_stamp`; pass `host_stamp` to overwrite. Without it only a new file is written. dry_run (default true) only reports; dry_run=false needs the `ssh` right and is logged (path and size)."
    )]
    pub(crate) async fn remote_write(
        &self,
        Parameters(args): Parameters<RemoteWriteArgs>,
    ) -> Result<CallToolResult, McpError> {
        ferris_idea_remote::check_host_path(&args.path)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let size = args.content.len();
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_write": { "host": args.host, "path": args.path, "bytes": size, "new_file": args.expected_stamp.is_none() },
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let new_file = args.expected_stamp.is_none();
        let (path, content, expected) = (args.path.clone(), args.content, args.expected_stamp);
        let result = tokio::task::spawn_blocking(move || {
            r.write(&path, content.as_bytes(), expected.as_deref())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "remote_write", "host": args.host, "path": args.path, "bytes": size, "ok": result.is_ok()}),
        )?;
        // A stale stamp writes nothing and names both stamps; only the host's stamp passed as
        // `expected_stamp` overwrites (SPEC-0121 v7 behaviour 7).
        let stamp = result.map_err(|e| match &e {
            // Without a stamp the call only creates a new file: the file is there already, which
            // is no change on the host (OBS-0118 R5).
            ferris_idea_remote::RemoteError::Changed { path, host, .. } if new_file => {
                McpError::invalid_params(
                    format!("expected_stamp is missing: {path} already exists on the host, and without expected_stamp remote_write only creates a new file; nothing was written. Call remote_read for its content and stamp, then pass that stamp as expected_stamp"),
                    Some(serde_json::json!({
                        "missing_expected_stamp": true,
                        "path": path,
                        "host_stamp": host,
                    })),
                )
            }
            ferris_idea_remote::RemoteError::Changed {
                path,
                expected,
                host,
            } => McpError::invalid_params(
                format!("{e}. Read it again (remote_read) and merge, or pass host_stamp as expected_stamp to overwrite the host's version"),
                Some(serde_json::json!({
                    "conflict": true,
                    "path": path,
                    "expected_stamp": expected,
                    "host_stamp": host,
                })),
            ),
            _ => McpError::invalid_params(e.to_string(), None),
        })?;
        json_result(serde_json::json!({ "dry_run": false, "stamp": stamp }))
    }

    #[tool(
        description = "Create an empty file (`kind` file, default) or a folder (`kind` dir) on an SSH host; refused when something of that name exists. Dry run by default: only describes it; dry_run=false needs the `ssh` right and is logged."
    )]
    pub(crate) async fn remote_create(
        &self,
        Parameters(args): Parameters<RemoteCreateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kind = match args.kind.as_deref().unwrap_or("file") {
            "file" => ferris_idea_remote::NewEntry::File,
            "dir" => ferris_idea_remote::NewEntry::Dir,
            other => {
                return Err(McpError::invalid_params(
                    format!("kind must be file or dir, not {other}"),
                    None,
                ));
            }
        };
        ferris_idea_remote::check_host_path(&args.path)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_create": { "host": args.host, "path": args.path, "kind": kind },
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let path = args.path.clone();
        let result = tokio::task::spawn_blocking(move || r.create(&path, kind))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.remote_log(
            "remote_create",
            &args.host,
            serde_json::json!({"path": args.path, "kind": kind}),
            result.is_ok(),
        )?;
        result.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "dry_run": false, "created": args.path }))
    }

    #[tool(
        description = "Rename or move an entry on an SSH host: `to` must not exist yet and its folder must. Dry run by default; dry_run=false needs the `ssh` right and is logged."
    )]
    pub(crate) async fn remote_rename(
        &self,
        Parameters(args): Parameters<RemoteRenameArgs>,
    ) -> Result<CallToolResult, McpError> {
        for p in [&args.from, &args.to] {
            ferris_idea_remote::check_host_path(p)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        }
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_rename": { "host": args.host, "from": args.from, "to": args.to },
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        let (from, to) = (args.from.clone(), args.to.clone());
        let result = tokio::task::spawn_blocking(move || r.rename(&from, &to))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.remote_log(
            "remote_rename",
            &args.host,
            serde_json::json!({"from": args.from, "to": args.to}),
            result.is_ok(),
        )?;
        result.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "dry_run": false, "renamed": args.to }))
    }

    #[tool(
        description = "Delete a file, link (never followed) or empty folder on an SSH host; a non-empty folder only with `recursive: true`. `/`, the home folder and folders that hold it are always refused. Dry run by default: reports how many entries a folder holds (needs `ssh`); dry_run=false needs the `ssh` right and is logged."
    )]
    pub(crate) async fn remote_delete(
        &self,
        Parameters(args): Parameters<RemoteDeleteArgs>,
    ) -> Result<CallToolResult, McpError> {
        ferris_idea_remote::check_host_path(&args.path)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let recursive = args.recursive.unwrap_or(false);
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let r = self.remote(&args.host);
        if args.dry_run.unwrap_or(true) {
            let path = args.path.clone();
            let entries = tokio::task::spawn_blocking(move || r.count_entries(&path))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_delete": { "host": args.host, "path": args.path, "entries_inside": entries, "needs_recursive": entries > 0 },
            }));
        }
        let path = args.path.clone();
        let result = tokio::task::spawn_blocking(move || r.delete(&path, recursive))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.remote_log(
            "remote_delete",
            &args.host,
            serde_json::json!({"path": args.path, "recursive": recursive}),
            result.is_ok(),
        )?;
        result.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "dry_run": false, "deleted": args.path }))
    }

    #[tool(
        description = "Start Ferris IDEA's backend (`ferris-idea mcp <folder>`) on an SSH host for a project folder there, so search, inspections, language servers and builds run where the code is. It uses the same version found on the host (`~/.cache/ferris-idea/bin/` or PATH), else uploads this one when system and processor match, else says what to install. Dry run by default: reports the platforms and the plan; dry_run=false needs the `ssh` and `run` rights, is logged and returns how it was installed, the backend's version and its tools. Call them with `remote_backend_call`."
    )]
    pub(crate) async fn remote_backend_start(
        &self,
        Parameters(args): Parameters<RemoteBackendArgs>,
    ) -> Result<CallToolResult, McpError> {
        let r = self.remote(&args.host);
        let version = env!("CARGO_PKG_VERSION");
        let binary =
            std::env::current_exe().map_err(|e| McpError::internal_error(e.to_string(), None))?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "local_platform": ferris_idea_remote::local_platform(),
                "version": version,
                "would": format!(
                    "use Ferris IDEA {version} on {} (~/{} or PATH), else upload {} if the host is {}, then run `ferris-idea mcp {}` there",
                    args.host,
                    ferris_idea_remote::backend_path(ferris_idea_remote::BACKEND_DIR, version),
                    binary.display(),
                    ferris_idea_remote::local_platform(),
                    args.folder
                ),
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        self.require(ferris_idea_core::Grant::Run).await?;
        let folder = args.folder.clone();
        let started = tokio::task::spawn_blocking(move || {
            let installed = ferris_idea_remote::ensure_backend(
                &r,
                ferris_idea_remote::BACKEND_DIR,
                version,
                &binary,
            )?;
            let backend = ferris_idea_remote::Backend::start(&r, installed.path(), &folder)?;
            Ok::<_, ferris_idea_remote::RemoteError>((installed, backend))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_backend_start",
                "host": args.host, "folder": args.folder, "ok": started.is_ok(),
            }),
        )?;
        let (installed, backend) =
            started.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let tools: Vec<&str> = backend.tools.iter().map(|(n, _)| n.as_str()).collect();
        let answer = serde_json::json!({
            "installed": match &installed {
                ferris_idea_remote::Installed::Present(_) => "present",
                ferris_idea_remote::Installed::Uploaded(_) => "uploaded",
            },
            "path": installed.path(),
            "server": backend.server,
            "tools": tools,
        });
        if let Ok(mut map) = self.backends.lock() {
            map.insert(format!("{}|{}", args.host, args.folder), backend);
        }
        json_result(answer)
    }

    #[tool(
        description = "Call a tool of a Ferris IDEA backend started with `remote_backend_start`, e.g. `search_in_files`, `inspect_code`, `workspace_info` on the host's project; the backend applies the host project's own agent rights. Needs the `ssh` right; the call (not its arguments) is logged."
    )]
    pub(crate) async fn remote_backend_call(
        &self,
        Parameters(args): Parameters<RemoteBackendCallArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        // An open remote project runs the tool on its host through its session, with the host
        // project's rights (SPEC-0318 behaviour 29); no second backend is started.
        if self.remote_connection(&args.host, &args.folder).is_some() {
            let arguments = if args.arguments.is_null() {
                serde_json::json!({})
            } else {
                args.arguments.clone()
            };
            let limit = mcp_call_limit(&args.tool, &arguments);
            let answer = self
                .host_call_within(
                    &args.host,
                    &args.folder,
                    "mcp.call",
                    serde_json::json!({ "tool": args.tool, "arguments": arguments }),
                    limit,
                )
                .await;
            let root = self.workspace.root().to_path_buf();
            self.log(
                &root,
                serde_json::json!({
                    "time": unix_time(), "tool": "remote_backend_call", "session": true,
                    "host": args.host, "folder": args.folder, "call": args.tool, "ok": answer.is_ok(),
                }),
            )?;
            return json_result(answer?["result"].clone());
        }
        let key = format!("{}|{}", args.host, args.folder);
        // An open remote project without a connection is disconnected: reconnecting it is the
        // way on, not a second backend (SPEC-0318 v10 behaviour 29).
        let open = self
            .remote_projects
            .lock()
            .is_ok_and(|m| m.contains_key(&key))
            || Self::window_remote(&args.host, &args.folder).is_some();
        let backends = self.backends.clone();
        let (tool, arguments) = (args.tool.clone(), args.arguments.clone());
        let answer = tokio::task::spawn_blocking(move || {
            let mut map = backends
                .lock()
                .map_err(|_| "the backends are not available".to_owned())?;
            let backend = map.get_mut(&key).ok_or_else(|| no_backend(open))?;
            let arguments = if arguments.is_null() {
                serde_json::json!({})
            } else {
                arguments
            };
            backend.call(&tool, arguments).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_backend_call",
                "host": args.host, "folder": args.folder, "call": args.tool, "ok": answer.is_ok(),
            }),
        )?;
        json_result(answer.map_err(|e| McpError::invalid_params(e, None))?)
    }

    #[tool(
        description = "Stop a Ferris IDEA backend started with `remote_backend_start`. Returns whether one was running."
    )]
    pub(crate) async fn remote_backend_stop(
        &self,
        Parameters(args): Parameters<RemoteBackendArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Ending a backend on a host needs the right that reached it (SPEC-0053 v8).
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let key = format!("{}|{}", args.host, args.folder);
        let stopped = self
            .backends
            .lock()
            .map(|mut m| m.remove(&key).is_some())
            .unwrap_or(false);
        json_result(serde_json::json!({ "stopped": stopped }))
    }

    #[tool(
        description = "Open a folder on an SSH host as a remote project (experimental): this build's backend runs on the host (found or uploaded, checked by SHA-256) and owns the documents; the session survives network breaks. Dry run by default: returns the plan without connecting. dry_run=false needs the `ssh` and `run` rights and is logged. See `remote_projects`, `remote_documents`, `remote_project_reconnect`, `remote_project_close`."
    )]
    pub(crate) async fn remote_project_open(
        &self,
        Parameters(args): Parameters<RemoteProjectOpenArgs>,
    ) -> Result<CallToolResult, McpError> {
        let binary =
            std::env::current_exe().map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let version = env!("CARGO_PKG_VERSION");
        if !ferris_idea_remote::bootstrap::absolute_folder(args.folder.trim()) {
            return Err(McpError::invalid_params(
                "folder must be an absolute path on the host",
                None,
            ));
        }
        let spec = ferris_idea_remote::HostSpec::parse(&args.host)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if !spec.is_ssh() {
            return self.open_other_host(spec, args, binary).await;
        }
        if args.dry_run.unwrap_or(true) {
            let (host, extra) = (args.host.clone(), self.ssh_extra.clone());
            let info =
                tokio::task::spawn_blocking(move || ferris_idea_remote::describe(&host, &extra))
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            let sha = ferris_idea_remote::sha256_file(&binary)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            return json_result(serde_json::json!({
                "dry_run": true,
                "host": {"alias": info.alias, "user": info.user, "hostname": info.hostname, "port": info.port},
                "folder": args.folder,
                "local_platform": ferris_idea_remote::local_platform(),
                "version": version,
                "sha256": sha,
                "backend": format!(
                    "~/{}-{} on the host or `ferris-idea` {version} on its PATH; uploaded when missing and the host is {}; an uploaded copy is checked by SHA-256 before each start",
                    ferris_idea_remote::backend_path(ferris_idea_remote::BACKEND_DIR, version),
                    ferris_idea_remote::fingerprint(&binary),
                    ferris_idea_remote::local_platform()
                ),
                "would": format!("run `ferris-idea serve --stdio` on {} over ssh and open {} as the session's project", args.host, args.folder),
                "needs": ["ssh", "run"],
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        self.require(ferris_idea_core::Grant::Run).await?;
        let root = self.workspace.root().to_path_buf();
        // With a window, the project opens in a project window of its own (SPEC-0317 v3
        // behaviour 20); a window that cannot leaves the session to this server.
        if let Some(window) = &self.window {
            let (tx, rx) = tokio::sync::oneshot::channel();
            window.open_remote_project(args.host.clone(), args.folder.clone(), tx);
            if let Ok(opened) = rx.await {
                self.log(
                    &root,
                    serde_json::json!({
                        "time": unix_time(), "tool": "remote_project_open", "window": true,
                        "host": args.host, "folder": args.folder, "ok": opened.is_ok(),
                    }),
                )?;
                return json_result(opened.map_err(|e| McpError::invalid_params(e, None))?);
            }
        }
        let key = format!("{}|{}", args.host, args.folder);
        let r = self.remote(&args.host);
        let folder = args.folder.clone();
        let recovery = ferris_idea_core::user_config_dir().map(|d| d.join("remote/recovery"));
        let opened = tokio::task::spawn_blocking(move || {
            let mut p = ferris_idea_remote::RemoteProject::open(
                r,
                &folder,
                &binary,
                ferris_idea_remote::ServeOptions::default(),
                recovery,
            )?;
            let described = p.describe();
            Ok::<_, ferris_idea_remote::RemoteError>((p, described))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_project_open",
                "host": args.host, "folder": args.folder, "ok": opened.is_ok(),
            }),
        )?;
        let (project, described) =
            opened.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if let Ok(mut map) = self.remote_projects.lock() {
            map.insert(key.clone(), project);
        }
        crate::keep_remote_project_alive(&self.remote_projects, key);
        json_result(described)
    }

    #[tool(
        description = "What opening a host would use, without changing anything (SPEC-0321, Experimental): the transport, the host's system and processor, and the backend build picked for it. SSH, Docker, Podman, Kubernetes and WSL hosts are asked with `uname` or PowerShell; a paired host says only whether it is paired. Never starts or uploads a backend. Needs the `ssh` right."
    )]
    pub(crate) async fn remote_host_probe(
        &self,
        Parameters(args): Parameters<RemoteHostArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let spec = ferris_idea_remote::HostSpec::parse(&args.host)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let extra = self.ssh_extra.clone();
        let binary =
            std::env::current_exe().map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let label = spec.label();
        let answer = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
            if let ferris_idea_remote::HostSpec::Paired { address } = &spec {
                let paired =
                    ferris_idea_remote::paired::is_paired(address).map_err(|e| e.to_string())?;
                return Ok(serde_json::json!({ "transport": "paired", "paired": paired }));
            }
            let route = ferris_idea_remote::HostRoute::for_spec(&spec, &extra)
                .map_err(|e| e.to_string())?;
            let found = ferris_idea_remote::bootstrap::detect(&route).map_err(|e| e.to_string())?;
            let build = ferris_idea_remote::bootstrap::select_build(&found, &binary)
                .map(|p| p.display().to_string());
            Ok(serde_json::json!({
                "platform": found.platform,
                "windows": found.family == ferris_idea_remote::HostFamily::Windows,
                "target": ferris_idea_remote::bootstrap::target_triple(&found.platform),
                "build": build.as_ref().ok(),
                "refusal": build.as_ref().err().map(ToString::to_string),
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "host": label, "answer": answer }))
    }

    #[tool(
        description = "The hosts this window is paired with (SPEC-0321, Experimental): address, key fingerprint and when it was paired. Never a key."
    )]
    pub(crate) async fn remote_hosts_paired(&self) -> Result<CallToolResult, McpError> {
        let hosts = tokio::task::spawn_blocking(ferris_idea_remote::paired::paired_hosts)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(serde_json::json!({ "hosts": hosts }))
    }

    #[tool(
        description = "Start pairing this window with a host running `ferris-idea serve --pair` (SPEC-0321, Experimental): runs the handshake with the host's short code and shows six digits in the window. Only the user can confirm them there; no tool can, and without a window the call is refused. Answers once the user decided. Needs the `ssh` right; logged without the code."
    )]
    pub(crate) async fn remote_pair_start(
        &self,
        Parameters(args): Parameters<RemotePairArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let refused = || {
            McpError::invalid_params(
                "pairing needs a window: the user compares and confirms six digits there",
                None,
            )
        };
        let Some(window) = &self.window else {
            return Err(refused());
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        window.pair_remote_host(args.address.clone(), args.code, tx);
        let outcome = rx.await.map_err(|_| refused())?;
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(), "tool": "remote_pair_start",
                "address": args.address, "ok": outcome.is_ok(),
            }),
        )?;
        let fingerprint = outcome.map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "paired": args.address, "fingerprint": fingerprint }))
    }

    #[tool(
        description = "Forget a paired host (SPEC-0321, Experimental): removes its pinned key from this window; pairing again needs a new code from the host. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn remote_pair_forget(
        &self,
        Parameters(args): Parameters<RemoteForgetArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let address = args.address.clone();
        let removed = tokio::task::spawn_blocking(move || {
            ferris_idea_remote::paired::forget_paired(&address)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(), "tool": "remote_pair_forget",
                "address": args.address, "removed": removed,
            }),
        )?;
        json_result(serde_json::json!({ "removed": removed }))
    }

    #[tool(
        description = "List the devices paired with this machine (SPEC-0324, Experimental): name, fingerprint, rights, when paired. Never a key. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn device_list(&self) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let list = paired_task(ferris_idea_remote::paired::devices).await?;
        self.log_device("device_list", None)?;
        json_result(serde_json::json!({ "devices": list }))
    }

    #[tool(
        description = "Narrow the rights of a paired device (SPEC-0324, Experimental): only a subset of its rights; widening is the user's, with `ferris-idea serve --rights`. A live session of the device ends so that nothing keeps a right that was taken. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn device_restrict(
        &self,
        Parameters(args): Parameters<DeviceRestrictArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let (fingerprint, rights) = (args.fingerprint.clone(), args.rights);
        // Read here: the task runs on a thread that does not know the call.
        let by = format!("mcp:{}", self.client_name());
        let kept = paired_task(move || {
            ferris_idea_remote::paired::device_restrict(&fingerprint, &rights, &by)
        })
        .await?;
        self.log_device("device_restrict", Some(&args.fingerprint))?;
        json_result(serde_json::json!({ "fingerprint": args.fingerprint, "rights": kept }))
    }

    #[tool(
        description = "Revoke a paired device (SPEC-0324, Experimental): removes its key, keeps its fingerprint on the revocation list, and a running listener closes its sessions within a second. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn device_revoke(
        &self,
        Parameters(args): Parameters<DeviceArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let fingerprint = args.fingerprint.clone();
        // Read here: the task runs on a thread that does not know the call.
        let by = format!("mcp:{}", self.client_name());
        let removed =
            paired_task(move || ferris_idea_remote::paired::device_revoke(&fingerprint, &by))
                .await?;
        self.log_device("device_revoke", Some(&args.fingerprint))?;
        json_result(serde_json::json!({ "revoked": args.fingerprint, "was_paired": removed }))
    }

    #[tool(
        description = "Read the log of remote actions (SPEC-0324, Experimental): time, peer, method, target and outcome of what paired devices did, newest last. Never content. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn device_log(
        &self,
        Parameters(args): Parameters<DeviceLogArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let (fingerprint, limit) = (args.fingerprint.clone(), args.limit.unwrap_or(100));
        let lines = paired_task(move || {
            ferris_idea_remote::paired::device_log(fingerprint.as_deref(), limit)
        })
        .await?;
        self.log_device("device_log", args.fingerprint.as_deref())?;
        json_result(serde_json::json!({ "lines": lines }))
    }

    #[tool(
        description = "Whether remote access is off, how many devices are paired, the relay attachment and the listeners of the desktop windows (SPEC-0324, SPEC-0376, Experimental). Needs the `ssh` right; logged."
    )]
    pub(crate) async fn remote_access_status(&self) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let status = paired_task(ferris_idea_remote::paired::access_status).await?;
        self.log_device("remote_access_status", None)?;
        json_result(status)
    }

    #[tool(
        description = "Switch remote access off (SPEC-0324, Experimental): a running paired listener closes every device session within a second and ends. Only the user can switch it on again, by starting `ferris-idea serve --pair`; no tool can. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn remote_access_off(&self) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        paired_task(ferris_idea_remote::paired::access_off).await?;
        self.log_device("remote_access_off", None)?;
        json_result(serde_json::json!({ "access_off": true }))
    }

    #[tool(
        description = "Add another path to a paired host (SPEC-0324, Experimental): copies the pin, for example from `host:47100` to `alias:47100@ssh`, so the next handshake proves the same key without new digits. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn remote_pair_add_path(
        &self,
        Parameters(args): Parameters<RemoteAddPathArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let (address, path) = (args.address.clone(), args.path.clone());
        let added =
            paired_task(move || ferris_idea_remote::paired::add_path(&address, &path)).await?;
        self.log_device("remote_pair_add_path", Some(&args.path))?;
        json_result(serde_json::json!({ "added": added }))
    }

    #[tool(
        description = "Check a running `ferris-idea serve --wss` endpoint (SPEC-0325, Experimental): TLS version and key exchange, whether a classical client and a plain request are refused, whether a foreign origin is refused, which security headers are present, and the web client it serves (assets matching their integrity, shortcut table with each chord's class; SPEC-0383). Sends no credential and trusts only the given certificate authority file; it does not start the endpoint. Needs the `ssh` right; logged."
    )]
    pub(crate) async fn web_endpoint_check(
        &self,
        Parameters(args): Parameters<WebEndpointCheckArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let report = ferris_idea_web::check_endpoint(&args.url, Path::new(&args.ca_file))
            .await
            .map_err(|m| McpError::invalid_params(m, None))?;
        self.log_device("web_endpoint_check", Some(&args.url))?;
        json_result(report.to_json())
    }
}

/// How long the window waits for `mcp.call` of `tool`: 120 s, and for `terminal_command` its own
/// timeout (default 120 s, at most 600 s) plus 60 s, so the tool ends the command and answers
/// before the window gives up (`SPEC-0207` v2 behaviour 3c).
fn mcp_call_limit(tool: &str, arguments: &serde_json::Value) -> std::time::Duration {
    let secs = match tool {
        "terminal_command" => arguments["timeout"].as_u64().unwrap_or(120).clamp(1, 600) + 60,
        _ => 120,
    };
    std::time::Duration::from_secs(secs.max(120))
}

/// Why `remote_backend_call` has nothing to call: an open remote project that is disconnected, or
/// no backend at all.
fn no_backend(open_project: bool) -> String {
    if open_project {
        "the remote project for this host and folder is disconnected; reconnect it with \
         remote_project_reconnect"
            .to_owned()
    } else {
        "no backend for this host and folder; start it with remote_backend_start".to_owned()
    }
}

/// Runs a blocking call into the paired-device store.
async fn paired_task<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, ferris_idea_remote::RemoteError> + Send + 'static,
) -> Result<T, McpError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e.to_string(), None))
}

#[cfg(test)]
mod tests {
    use super::{mcp_call_limit, no_backend};

    /// SPEC-0318 v10 behaviour 29: a disconnected remote project points to
    /// `remote_project_reconnect`, a missing backend to `remote_backend_start`.
    #[test]
    fn a_disconnected_project_is_reconnected_not_started() {
        assert!(no_backend(true).contains("remote_project_reconnect"));
        assert!(!no_backend(true).contains("remote_backend_start"));
        assert!(no_backend(false).contains("remote_backend_start"));
    }
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn the_window_waits_for_terminal_command_beyond_its_timeout() {
        let at = |tool, args| mcp_call_limit(tool, &args);
        assert_eq!(at("terminal_command", json!({})), Duration::from_secs(180));
        assert_eq!(
            at("terminal_command", json!({"timeout": 600})),
            Duration::from_secs(660)
        );
        assert_eq!(
            at("terminal_command", json!({"timeout": 9999})),
            Duration::from_secs(660)
        );
        assert_eq!(
            at("terminal_command", json!({"timeout": 5})),
            Duration::from_secs(120)
        );
        assert_eq!(
            at("search_in_files", json!({"timeout": 600})),
            Duration::from_secs(120)
        );
    }
}
