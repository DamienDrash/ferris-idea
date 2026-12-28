//! The Docker and Kubernetes tools of the MCP server. Moved out of `lib.rs` without a change
//! (ROADMAP M8.8).

use crate::*;

use crate::capabilities::{Split, bound, split};
use crate::effects::{Change as C, Dry, RUN, Reach as R};

/// What the changing container operations change: containers and other processes.
const PROCESSES: &[C] = &[C::Processes];
/// What the Docker tools reach: the engine.
const ENGINE: &[R] = &[R::Network];
/// What the Compose and kubectl tools reach: their program and the engine or cluster.
const CLI: &[R] = &[R::Process, R::Network];

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.1
/// behaviours 25, 29). The reading values check no right, as the tools' code decides; reading
/// inside a container needs `run`.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[Split] = &[
    split("docker_compose", "action", &[
        bound("services", Some("services"), &[], Dry::None, CLI, &[]),
        bound("logs", Some("logs"), &[], Dry::None, CLI, &[]),
        bound("up", Some("up"), PROCESSES, Dry::DryRun(true), CLI, &[RUN]),
        bound("down", Some("down"), PROCESSES, Dry::DryRun(true), CLI, &[RUN]),
        bound("scale", Some("scale"), PROCESSES, Dry::DryRun(true), CLI, &[RUN]),
    ]),
    split("docker_container", "action", &[
        bound("logs", Some("logs"), &[], Dry::None, ENGINE, &[]),
        bound("inspect", Some("inspect"), &[], Dry::None, ENGINE, &[]),
        bound("top", Some("top"), &[], Dry::None, ENGINE, &[]),
        bound("files", Some("files"), &[], Dry::None, ENGINE, &[RUN]),
        bound("read_file", Some("read_file"), &[], Dry::None, ENGINE, &[RUN]),
        bound("start", Some("start"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("stop", Some("stop"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("restart", Some("restart"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("remove", Some("remove"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("pause", Some("pause"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("unpause", Some("unpause"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
    ]),
    split("docker_image", "action", &[
        bound("pull", Some("pull"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("remove", Some("remove"), PROCESSES, Dry::DryRun(true), ENGINE, &[RUN]),
        bound("inspect", Some("inspect"), &[], Dry::None, ENGINE, &[]),
    ]),
    split("kubernetes_port_forward", "action", &[
        bound("list", Some("list"), &[], Dry::None, &[], &[]),
        bound("start", Some("start"), &[C::Ide, C::Processes], Dry::DryRun(true), CLI, &[RUN]),
        bound("stop", Some("stop"), &[C::Ide, C::Processes], Dry::None, &[], &[RUN]),
    ]),
    split("kubernetes_workload", "action", &[
        bound("logs", Some("logs"), &[], Dry::None, CLI, &[]),
        bound("restart", Some("restart"), PROCESSES, Dry::DryRun(true), CLI, &[RUN]),
    ]),
];

#[tool_router(router = container_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Docker as the Containers window shows it, through the Engine API (no Docker CLI needed). `engine` picks an engine by name or address. Fields: the engines Ferris IDEA knows (DOCKER_HOST, Docker CLI contexts, Docker Desktop/Colima/OrbStack/Rancher Desktop/Podman/Lima sockets; ssh:// engines through the system ssh) with the one used, its version and host, containers (name, image, state, status, published ports, compose project and service; running first) and images (tags, short id, size)."
    )]
    pub(crate) async fn docker_status(
        &self,
        Parameters(args): Parameters<DockerEngineArgs>,
    ) -> Result<CallToolResult, McpError> {
        let host = self.docker(args.engine.as_deref())?;
        let engines: Vec<serde_json::Value> = self
            .engine_list()
            .into_iter()
            .map(|e| {
                serde_json::json!({
                    "name": e.name,
                    "address": e.address,
                    "note": e.note,
                    "used": e.host.as_ref() == Some(&host),
                })
            })
            .collect();
        let out = tokio::task::spawn_blocking(move || {
            Ok::<_, ferris_idea_containers::DockerError>(serde_json::json!({
                "host": host.to_string(),
                "warning": host.warning(),
                "engines": engines,
                "info": host.info()?,
                "containers": host.containers()?,
                "images": host.images()?,
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(out)
    }

    #[tool(
        description = "Runs one command (an argument list, no host shell) inside a running Docker container without a TTY and returns stdout and stderr in order, the exit code and whether output was cut at 1 MiB. Optional workdir, env (`NAME=value`), user, timeout_s (default 60, at most 600), engine. Dry run by default, which only reports what would run; dry_run=false needs the `run` right and is logged."
    )]
    pub(crate) async fn docker_exec(
        &self,
        Parameters(args): Parameters<DockerExecArgs>,
    ) -> Result<CallToolResult, McpError> {
        let host = self.docker(args.engine.as_deref())?;
        if args.command.is_empty() {
            return Err(McpError::invalid_params("command is empty", None));
        }
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_run": args.command,
                "container": args.container,
                "host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let options = ferris_idea_containers::ExecOptions {
            workdir: args.workdir.clone(),
            env: args.env.clone().unwrap_or_default(),
            user: args.user.clone(),
        };
        let timeout = std::time::Duration::from_secs(args.timeout_s.unwrap_or(60).clamp(1, 600));
        let (name, command) = (args.container.clone(), args.command.clone());
        let out =
            tokio::task::spawn_blocking(move || host.exec(&name, &command, &options, timeout))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "docker_exec", "container": args.container, "command": args.command, "exit_code": out.exit_code}),
        )?;
        json_result(serde_json::json!({
            "dry_run": false,
            "output": out.output,
            "exit_code": out.exit_code,
            "truncated": out.truncated,
            "timed_out": out.exit_code.is_none(),
        }))
    }

    #[tool(
        description = "Docker Compose of the project folder: `services`, `logs`; `up` (up --detach), `down` (whole project: containers and networks removed, volumes and images kept; with `service`: rm --stop --force of that service) and `scale` (`service`, `replicas` 0–20: up --detach --no-recreate --scale; a preview names the containers a scale-down removes) run the Compose CLI. up/down default to dry_run=true and return the command; dry_run=false needs the `run` right and is logged. Actions: `services` returns the files, project name and each service with its containers' state; `logs` the last output lines of a service's containers. Compose files: compose or docker-compose `.yaml`/`.yml`, plus override."
    )]
    pub(crate) async fn docker_compose(
        &self,
        Parameters(args): Parameters<DockerComposeArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_containers::compose::{self, ComposeAction};
        let root = self.workspace.root().to_path_buf();
        let project = compose::detect(&root).ok_or_else(|| {
            McpError::invalid_params("no Compose file in the project folder", None)
        })?;
        let host = self.docker(args.engine.as_deref())?;
        let action = match args.action.as_str() {
            "services" | "logs" => None,
            "up" => Some(ComposeAction::Up),
            "down" => Some(ComposeAction::Down),
            "scale" => Some(ComposeAction::Scale(args.replicas.ok_or_else(|| {
                McpError::invalid_params("scale needs `replicas`", None)
            })?)),
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown action `{other}` (services, logs, up, down, scale)"),
                    None,
                ));
            }
        };
        let Some(action) = action else {
            let (project, logs_of, tail) = (
                project.clone(),
                args.service.clone(),
                args.tail.unwrap_or(200).clamp(1, 5000),
            );
            let want_logs = args.action == "logs";
            return tokio::task::spawn_blocking(move || {
                let fail = |e: ferris_idea_containers::DockerError| {
                    McpError::invalid_params(e.to_string(), None)
                };
                let states = compose::service_states(&project, &host.containers().map_err(fail)?);
                if !want_logs {
                    // Each service with the file and line that define it (SPEC-0242 v5).
                    let services: Vec<serde_json::Value> = states
                        .iter()
                        .map(|s| {
                            let at = compose::service_line(&project, &s.service);
                            let mut v = serde_json::json!(s);
                            v["file"] = serde_json::json!(at.as_ref().map(|a| &a.0));
                            v["line"] = serde_json::json!(at.map(|a| a.1));
                            v
                        })
                        .collect();
                    return json_result(serde_json::json!({
                        "files": project.files,
                        "project": project.name,
                        "error": project.error,
                        "services": services,
                    }));
                }
                let name = logs_of
                    .ok_or_else(|| McpError::invalid_params("logs needs `service`", None))?;
                let state = states.iter().find(|s| s.service == name).ok_or_else(|| {
                    McpError::invalid_params(format!("no service `{name}`"), None)
                })?;
                json_result(serde_json::json!({
                    "service": name,
                    "logs": compose::service_logs(&host, state, tail).map_err(fail)?,
                }))
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        };
        let cli = self.compose_cli().ok_or_else(|| {
            McpError::invalid_params(
                "no Compose CLI: install the Docker CLI with its compose plugin or docker-compose",
                None,
            )
        })?;
        let line = cli
            .args(&project, action, args.service.as_deref())
            .map_err(|e| McpError::invalid_params(e, None))?;
        if args.dry_run.unwrap_or(true) {
            // Scaling down names the containers that would go (SPEC-0242 v5 behaviour 12).
            let removes = match (action, args.service.as_deref()) {
                (ComposeAction::Scale(n), Some(s)) => {
                    let (h, p, s) = (host.clone(), project.name.clone(), s.to_owned());
                    tokio::task::spawn_blocking(move || {
                        h.containers()
                            .map(|list| compose::scaled_away(&list, &p, &s, n as usize))
                            .unwrap_or_default()
                    })
                    .await
                    .unwrap_or_default()
                }
                _ => Vec::new(),
            };
            return json_result(serde_json::json!({
                "dry_run": true,
                "would_run": cli.describe(&line),
                "would_remove": removes,
                "docker_host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let service = args.service.clone();
        let out = tokio::task::spawn_blocking(move || {
            cli.run(&project, &host, action, service.as_deref())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "docker_compose", "action": args.action, "service": args.service, "replicas": args.replicas}),
        )?;
        json_result(serde_json::json!({"dry_run": false, "output": out}))
    }

    #[tool(
        description = "One Docker container: `logs`, `inspect` (env, ports, mounts, labels, inspect JSON; secrets masked), `top` (processes); `files` (`path`, default /) and `read_file` (`path`, first 256 KiB) read inside the running container and need the `run` right; `start`, `stop` (10 s grace), `restart`, `remove` (also when running), `pause`, `unpause` default to dry_run=true; dry_run=false needs the `run` right and is logged. `logs`: `tail`, `since`, `pattern` with case_sensitive/whole_word/regex: matching lines and count."
    )]
    pub(crate) async fn docker_container(
        &self,
        Parameters(args): Parameters<DockerContainerArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_containers::ContainerAction as A;
        let host = self.docker(args.engine.as_deref())?;
        let name = args.container.clone();
        if args.action == "logs" {
            use ferris_idea_containers::logs::{LogQuery, LogSearch, matching_lines, parse_since};
            let tail = args.tail.unwrap_or(200).clamp(1, 5000);
            let since = match &args.since {
                None => None,
                Some(s) => Some(parse_since(s, unix_time() as i64).ok_or_else(|| {
                    McpError::invalid_params(
                        format!("`since` {s:?} is not Unix seconds, an RFC 3339 time or a duration like 10m"),
                        None,
                    )
                })?),
            };
            let search = LogSearch {
                pattern: args.pattern.clone().unwrap_or_default(),
                case_sensitive: args.case_sensitive.unwrap_or(false),
                whole_word: args.whole_word.unwrap_or(false),
                regex: args.regex.unwrap_or(false),
            };
            // An invalid expression is refused before the engine is asked.
            search
                .compile()
                .map_err(|e| McpError::invalid_params(e, None))?;
            let query = LogQuery {
                tail: Some(tail),
                since,
                timestamps: false,
            };
            let text = tokio::task::spawn_blocking(move || host.logs_with(&name, &query))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            if search.pattern.is_empty() {
                return json_result(
                    serde_json::json!({ "container": args.container, "logs": text }),
                );
            }
            let (lines, matches) =
                matching_lines(&text, &search).map_err(|e| McpError::invalid_params(e, None))?;
            return json_result(serde_json::json!({
                "container": args.container,
                "pattern": search.pattern,
                "matches": matches,
                "logs": lines,
            }));
        }
        if args.action == "inspect" {
            let details = tokio::task::spawn_blocking(move || host.container_details(&name))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            return json_result(serde_json::json!(details));
        }
        if let Some(done) = self.docker_container_more(&args, host.clone()).await {
            return done;
        }
        let action: A = serde_json::from_value(serde_json::json!(args.action)).map_err(|_| {
            McpError::invalid_params(
                format!(
                    "unknown action `{}` (logs, inspect, start, stop, restart, remove, pause, unpause, top, files, read_file)",
                    args.action
                ),
                None,
            )
        })?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "would": format!("{} {}", args.action, args.container),
                "host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        tokio::task::spawn_blocking(move || host.act(&name, action))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "docker_container", "container": args.container, "action": args.action}),
        )?;
        json_result(
            serde_json::json!({ "dry_run": false, "container": args.container, "done": action.done() }),
        )
    }

    #[tool(
        description = "One Docker image: `pull` (digest; warns on no tag or `latest`), `remove` (refused while a container uses it), `inspect` (id, tags, size, platform, users). pull/remove default to dry_run=true; dry_run=false needs the `run` right and is logged."
    )]
    pub(crate) async fn docker_image(
        &self,
        Parameters(args): Parameters<DockerImageArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_containers::images::ImageRef;
        let host = self.docker(args.engine.as_deref())?;
        let fail =
            |e: ferris_idea_containers::DockerError| McpError::invalid_params(e.to_string(), None);
        let image = args.image.clone();
        match args.action.as_str() {
            "inspect" => {
                let d = tokio::task::spawn_blocking(move || host.image_details(&image))
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?
                    .map_err(fail)?;
                return json_result(serde_json::json!(d));
            }
            "pull" | "remove" => {}
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown action `{other}` (pull, remove, inspect)"),
                    None,
                ));
            }
        }
        let pull = args.action == "pull";
        let warning = if pull {
            let r = ImageRef::parse(&args.image).ok_or_else(|| {
                McpError::invalid_params(
                    format!(
                        "{:?} is not an image reference (repository[:tag] or repository@digest)",
                        args.image
                    ),
                    None,
                )
            })?;
            r.warning()
        } else {
            None
        };
        if args.dry_run.unwrap_or(true) {
            let used_by = if pull {
                Vec::new()
            } else {
                let image = image.clone();
                let h = host.clone();
                tokio::task::spawn_blocking(move || h.image_details(&image))
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?
                    .map_err(fail)?
                    .containers
            };
            return json_result(serde_json::json!({
                "dry_run": true,
                "would": format!("{} {}", args.action, args.image),
                "warning": warning,
                "used_by": used_by,
                "host": host.to_string(),
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        let out = if pull {
            let stop = ferris_idea_containers::StopFlag::new();
            let done = tokio::task::spawn_blocking(move || host.pull(&image, &stop, |_| {}))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(fail)?;
            serde_json::json!({"dry_run": false, "pulled": done})
        } else {
            let lines = tokio::task::spawn_blocking(move || host.remove_image(&image))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(fail)?;
            serde_json::json!({"dry_run": false, "removed": lines})
        };
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({"time": unix_time(), "tool": "docker_image", "image": args.image, "action": args.action}),
        )?;
        json_result(out)
    }

    #[tool(
        description = "Kubernetes through kubectl (the user's kubeconfig and credentials): the contexts, the namespaces of the chosen context, and its workloads and services in the namespace. Context defaults to the current one, namespace to the context's. Object fields: kind, name, status, ready count, restarts, age, images or ports."
    )]
    pub(crate) async fn kubernetes_status(
        &self,
        Parameters(args): Parameters<KubernetesStatusArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kubectl = self.kubectl()?;
        let server = self.clone();
        tokio::task::spawn_blocking(move || {
            let fail = |e: ferris_idea_containers::KubeError| {
                McpError::invalid_params(e.to_string(), None)
            };
            let contexts = kubectl.contexts().map_err(fail)?;
            let (context, namespace) =
                server.kube_target(&kubectl, args.context, args.namespace)?;
            let resources = kubectl.resources(&context, &namespace).map_err(fail)?;
            json_result(serde_json::json!({
                "contexts": contexts,
                "context": context,
                "namespace": namespace,
                "namespaces": kubectl.namespaces(&context).unwrap_or_default(),
                "resources": resources,
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "One Kubernetes workload through kubectl: `logs` returns the last output lines of all its containers; `restart` runs `kubectl rollout restart` or deletes the pod so its controller replaces it. restart defaults to dry_run=true and returns the command; dry_run=false needs the `run` right and is logged. Kinds: Deployment, StatefulSet, DaemonSet."
    )]
    pub(crate) async fn kubernetes_workload(
        &self,
        Parameters(args): Parameters<KubernetesWorkloadArgs>,
    ) -> Result<CallToolResult, McpError> {
        if args.action == "restart" && !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
        }
        let kubectl = self.kubectl()?;
        let server = self.clone();
        let root = self.workspace.root().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let fail = |e: ferris_idea_containers::KubeError| McpError::invalid_params(e.to_string(), None);
            let (context, namespace) = server.kube_target(&kubectl, args.context, args.namespace)?;
            match args.action.as_str() {
                "logs" => {
                    let object = match args.kind.as_str() {
                        "Pod" => args.name.clone(),
                        "Deployment" | "StatefulSet" | "DaemonSet" | "Job" => {
                            format!("{}/{}", args.kind.to_lowercase(), args.name)
                        }
                        other => {
                            return Err(McpError::invalid_params(format!("{other} has no logs"), None));
                        }
                    };
                    let tail = args.tail.unwrap_or(200).clamp(1, 5000);
                    let text = kubectl.logs(&context, &namespace, &object, tail).map_err(fail)?;
                    json_result(serde_json::json!({"context": context, "namespace": namespace, "logs": text}))
                }
                "restart" => {
                    if args.dry_run.unwrap_or(true) {
                        let target = format!("{}/{}", args.kind.to_lowercase(), args.name);
                        return json_result(serde_json::json!({
                            "dry_run": true,
                            "would_run": if args.kind == "Pod" {
                                kubectl.describe(&["delete", "pod", &args.name, "--wait=false", "--context", &context, "--namespace", &namespace])
                            } else {
                                kubectl.describe(&["rollout", "restart", &target, "--context", &context, "--namespace", &namespace])
                            },
                        }));
                    }
                    let out = kubectl
                        .restart(&context, &namespace, &args.kind, &args.name)
                        .map_err(fail)?;
                    server.log(
                        &root,
                        serde_json::json!({"time": unix_time(), "tool": "kubernetes_workload", "context": context, "namespace": namespace, "kind": args.kind, "name": args.name, "action": "restart"}),
                    )?;
                    json_result(serde_json::json!({"dry_run": false, "output": out.trim()}))
                }
                other => Err(McpError::invalid_params(format!("unknown action `{other}` (logs, restart)"), None)),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "Runs one command (an argument list) in a Kubernetes pod or in a pod of a Deployment, StatefulSet, DaemonSet or Job through `kubectl exec` without a TTY. Optional context, namespace, container, timeout_s (default 60, at most 600). Dry run by default: returns the command; dry_run=false needs the `run` right and is logged. Result: output (stdout, then stderr), exit code, whether output was cut at 1 MiB."
    )]
    pub(crate) async fn kubernetes_exec(
        &self,
        Parameters(args): Parameters<KubernetesExecArgs>,
    ) -> Result<CallToolResult, McpError> {
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
        }
        let kubectl = self.kubectl()?;
        let server = self.clone();
        let root = self.workspace.root().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let fail = |e: ferris_idea_containers::KubeError| McpError::invalid_params(e.to_string(), None);
            let (context, namespace) = server.kube_target(&kubectl, args.context, args.namespace)?;
            let object = ferris_idea_containers::exec_object(&args.kind, &args.name).map_err(fail)?;
            let line = kubectl
                .exec_args(&context, &namespace, &object, args.container.as_deref(), &args.command, false)
                .map_err(fail)?;
            if args.dry_run.unwrap_or(true) {
                let refs: Vec<&str> = line.iter().map(String::as_str).collect();
                return json_result(serde_json::json!({"dry_run": true, "would_run": kubectl.describe(&refs)}));
            }
            let timeout = std::time::Duration::from_secs(args.timeout_s.unwrap_or(60).clamp(1, 600));
            let out = kubectl.exec(&line, timeout).map_err(fail)?;
            server.log(
                &root,
                serde_json::json!({"time": unix_time(), "tool": "kubernetes_exec", "context": context, "namespace": namespace, "object": object, "command": args.command, "exit_code": out.exit_code}),
            )?;
            json_result(serde_json::json!({
                "dry_run": false,
                "output": out.output,
                "exit_code": out.exit_code,
                "truncated": out.truncated,
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }

    #[tool(
        description = "Kubernetes port forwards owned by this Ferris IDEA process, shared with the Containers window: `list`; `start` runs `kubectl port-forward <kind>/<name> <local>:<remote> --address 127.0.0.1` for a Pod, Service, Deployment, StatefulSet or DaemonSet and waits for kubectl's forwarding line; `stop` ends forward `id`. start defaults to dry_run=true and returns the command; starting and stopping for real need the `run` right and are logged. Forwards listen on 127.0.0.1 only and end with the process. Port defaults: remote_port defaults to the object's first TCP port, local_port to the same number when free and >= 1024, else a free one."
    )]
    pub(crate) async fn kubernetes_port_forward(
        &self,
        Parameters(args): Parameters<KubernetesPortForwardArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_containers::ports::{self, PortForwards};
        let forwards = PortForwards::global();
        match args.action.as_str() {
            "list" => return json_result(serde_json::json!({"forwards": forwards.list()})),
            "stop" => {
                let id = args
                    .id
                    .ok_or_else(|| McpError::invalid_params("stop needs `id`", None))?;
                self.require(ferris_idea_core::Grant::Run).await?;
                if !forwards.stop(id) {
                    return Err(McpError::invalid_params(format!("no forward {id}"), None));
                }
                let root = self.workspace.root().to_path_buf();
                self.log(
                    &root,
                    serde_json::json!({"time": unix_time(), "tool": "kubernetes_port_forward", "action": "stop", "id": id}),
                )?;
                return json_result(
                    serde_json::json!({"stopped": id, "forwards": forwards.list()}),
                );
            }
            "start" => {}
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown action `{other}` (list, start, stop)"),
                    None,
                ));
            }
        }
        if !args.dry_run.unwrap_or(true) {
            self.require(ferris_idea_core::Grant::Run).await?;
            self.require_trusted()?;
        }
        let kubectl = self.kubectl()?;
        let server = self.clone();
        let root = self.workspace.root().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let fail = |e: ferris_idea_containers::KubeError| McpError::invalid_params(e.to_string(), None);
            let (kind, name) = match (args.kind, args.name) {
                (Some(k), Some(n)) => (k, n),
                _ => return Err(McpError::invalid_params("start needs `kind` and `name`", None)),
            };
            let (context, namespace) = server.kube_target(&kubectl, args.context, args.namespace)?;
            let remote = match args.remote_port {
                Some(p) => p,
                None => kubectl
                    .resources(&context, &namespace)
                    .map_err(fail)?
                    .into_iter()
                    .find(|r| r.kind == kind && r.name == name)
                    .and_then(|r| r.ports.first().copied())
                    .ok_or_else(|| McpError::invalid_params(format!("{kind} {name} has no TCP port; pass remote_port"), None))?,
            };
            let target = ports::forward_target(&kind, &name).map_err(fail)?;
            if args.dry_run.unwrap_or(true) {
                let local = args.local_port.map_or_else(|| format!("<free, {remote} if possible>"), |p| p.to_string());
                let mut line = kubectl
                    .port_forward_args(&context, &namespace, &target, 0, remote)
                    .map_err(fail)?;
                line[2] = format!("{local}:{remote}");
                let refs: Vec<&str> = line.iter().map(String::as_str).collect();
                return json_result(serde_json::json!({"dry_run": true, "would_run": kubectl.describe(&refs)}));
            }
            let started = forwards
                .start(&kubectl, &context, &namespace, &kind, &name, remote, args.local_port)
                .map_err(fail)?;
            server.log(
                &root,
                serde_json::json!({"time": unix_time(), "tool": "kubernetes_port_forward", "action": "start", "target": started.target, "local_port": started.local_port, "remote_port": remote}),
            )?;
            json_result(serde_json::json!({"dry_run": false, "url": started.url(), "forward": started}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
    }
}
