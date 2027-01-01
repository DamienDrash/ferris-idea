//! The Services tool window's Docker and Kubernetes part in the workbench: engines, containers, images,
//! logs and compose. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use crate::status_note_model::StatusAnswer;
use ferris_idea_i18n::t;

/// The sentence of the status bar after `action` on the container `name`.
fn done(action: ferris_idea_containers::ContainerAction, name: &str) -> String {
    use ferris_idea_containers::ContainerAction as A;
    match action {
        A::Start => t!("containers-did-start", name = name),
        A::Stop => t!("containers-did-stop", name = name),
        A::Restart => t!("containers-did-restart", name = name),
        A::Remove => t!("containers-did-remove", name = name),
        A::Pause => t!("containers-did-pause", name = name),
        A::Unpause => t!("containers-did-unpause", name = name),
    }
}

impl WorkbenchView {
    /// Uses this Docker daemon and `kubectl` instead of the ones found on the machine (tests).
    pub fn set_container_sources(
        &mut self,
        docker: Option<ferris_idea_containers::DockerHost>,
        kubectl: Option<ferris_idea_containers::Kubectl>,
    ) {
        self.docker_host = docker.clone();
        self.docker_engines =
            docker.map(|h| vec![ferris_idea_containers::Engine::from_host("test", h)]);
        self.docker_engine = None;
        self.kubectl = kubectl;
        self.kube_contexts.clear();
        self.kube_context = None;
        self.kube_namespace = None;
    }

    /// Uses these Docker engines instead of the machine's (tests, SPEC-0243).
    pub fn set_container_engines(&mut self, engines: Vec<ferris_idea_containers::Engine>) {
        self.docker_host = engines.iter().find_map(|e| e.host.clone());
        self.docker_engines = Some(engines);
        self.docker_engine = None;
    }

    /// Uses this folder and Compose CLI for Compose instead of the project's (tests, SPEC-0242).
    pub fn set_compose_sources(
        &mut self,
        dir: Option<PathBuf>,
        cli: Option<ferris_idea_containers::compose::ComposeCli>,
    ) {
        self.compose_dir = dir;
        self.compose_cli = cli;
    }

    /// Addresses the Containers window opened (for tests).
    pub fn opened_urls(&self) -> &[String] {
        &self.opened_urls
    }

    pub(super) fn engine_list(&self) -> Vec<ferris_idea_containers::Engine> {
        self.docker_engines
            .clone()
            .unwrap_or_else(ferris_idea_containers::engines_here)
    }

    pub(super) fn docker_source(&self) -> Option<ferris_idea_containers::DockerHost> {
        let list = self.engine_list();
        ferris_idea_containers::choose(&list, self.docker_engine.as_deref())
            .and_then(|e| e.host.clone())
            .or_else(|| self.docker_host.clone())
    }

    pub(super) fn compose_source(&self) -> PathBuf {
        self.compose_dir
            .clone()
            .unwrap_or_else(|| self.root.clone())
    }

    pub(super) fn compose_cli_source(&self) -> Option<ferris_idea_containers::compose::ComposeCli> {
        self.compose_cli.clone().or_else(|| {
            ferris_idea_containers::compose::ComposeCli::find(std::env::var_os("PATH").as_deref())
        })
    }

    pub(super) fn kubectl_source(&self) -> Option<ferris_idea_containers::Kubectl> {
        self.kubectl
            .clone()
            .or_else(|| ferris_idea_containers::Kubectl::find(std::env::var_os("PATH").as_deref()))
    }

    /// Uses the next usable Docker engine (SPEC-0243 behaviour 2).
    pub(super) fn next_docker_engine(&mut self, cx: &mut Context<Self>) {
        let list: Vec<ferris_idea_containers::Engine> = self
            .engine_list()
            .into_iter()
            .filter(|e| e.host.is_some())
            .collect();
        if list.len() < 2 {
            self.status = Some(t!("containers-no-engine"));
            cx.notify();
            return;
        }
        let all = self.engine_list();
        let current = ferris_idea_containers::choose(&all, self.docker_engine.as_deref())
            .map(|e| e.name.clone());
        let at = list
            .iter()
            .position(|e| Some(&e.name) == current.as_ref())
            .map_or(0, |i| (i + 1) % list.len());
        self.status = Some(t!(
            "containers-engine-chosen",
            name = &list[at].name,
            address = list[at].address.to_string()
        ));
        self.docker_engine = Some(list[at].name.clone());
        self.refresh_containers(cx);
        cx.notify();
    }

    /// Opens a shell inside a container or pod in a new terminal tab (SPEC-0240 behaviours 1–3).
    pub fn container_shell(
        &mut self,
        target: crate::ContainerTarget,
        running: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (title, command) = match &target {
            crate::ContainerTarget::Docker(name) => {
                if !running {
                    self.status = Some(t!("containers-not-running", name = name));
                    cx.notify();
                    return;
                }
                let (Some(host), Ok(exe)) = (self.docker_source(), std::env::current_exe()) else {
                    self.status = Some(t!("containers-no-docker"));
                    cx.notify();
                    return;
                };
                let mut command = vec![
                    exe.display().to_string(),
                    "container-exec".into(),
                    host.to_string(),
                    name.clone(),
                ];
                if let ferris_idea_containers::DockerHost::Ssh { extra, .. } = &host {
                    command.extend(extra.iter().cloned());
                }
                (t!("containers-exec", name = name), command)
            }
            crate::ContainerTarget::Kube(kind, name) => {
                let Some(k) = self.kubectl_source() else {
                    self.status = Some(t!("containers-no-kubectl"));
                    cx.notify();
                    return;
                };
                let args = ferris_idea_containers::exec_object(kind, name).and_then(|object| {
                    k.exec_args(
                        self.kube_context.as_deref().unwrap_or_default(),
                        self.kube_namespace.as_deref().unwrap_or("default"),
                        &object,
                        None,
                        &ferris_idea_containers::exec::shell_command(),
                        true,
                    )
                });
                match args {
                    Ok(args) => (
                        format!("Exec: {kind} {name}"),
                        std::iter::once(k.program.display().to_string())
                            .chain(args)
                            .collect(),
                    ),
                    Err(e) => {
                        self.status = Some(e.to_string());
                        cx.notify();
                        return;
                    }
                }
            }
        };
        let root = self.root.clone();
        let view = cx.new(|cx| TerminalView::with_command(root, command, cx));
        self.restore_terminals(window, cx);
        self.add_terminal_tab(Some(view), Some(title), window, cx);
        self.show_terminal = true;
        self.focus_terminal(window, cx);
        cx.notify();
    }

    /// Opens an address of a published port or a forward in the browser (SPEC-0241).
    pub(super) fn container_open(&mut self, url: Result<String, String>, cx: &mut Context<Self>) {
        match url {
            Ok(url) => {
                // Test sources never start the user's browser.
                if self.docker_engines.is_none() && self.kubectl.is_none() {
                    cx.open_url(&url);
                }
                self.status = Some(t!("containers-opened", url = &url));
                self.opened_urls.push(url);
            }
            Err(e) => self.status = Some(e),
        }
        cx.notify();
    }

    /// Starts a port forward in the background (SPEC-0241 behaviour 3).
    pub(super) fn container_forward(
        &mut self,
        kind: String,
        name: String,
        port: u16,
        cx: &mut Context<Self>,
    ) {
        let Some(k) = self.kubectl_source() else {
            self.status = Some(t!("containers-no-kubectl"));
            cx.notify();
            return;
        };
        let (ctx, ns) = (
            self.kube_context.clone().unwrap_or_default(),
            self.kube_namespace
                .clone()
                .unwrap_or_else(|| "default".into()),
        );
        self.status = Some(t!(
            "containers-forwarding",
            kind = &kind,
            name = &name,
            port = port.to_string()
        ));
        let task = cx.background_executor().spawn(async move {
            ferris_idea_containers::ports::PortForwards::global()
                .start(&k, &ctx, &ns, &kind, &name, port, None)
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let said = match result {
                    Ok(f) => StatusAnswer::outcome(t!(
                        "containers-forwarded",
                        target = f.target.to_string(),
                        url = f.url()
                    )),
                    Err(e) => StatusAnswer::failure(t!(
                        "containers-forward-failed",
                        why = crate::crate_words::said(&e.to_string())
                    )),
                };
                this.set_answer(said, cx);
                this.refresh_containers(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Compose up or down for the project or one service, in the background (SPEC-0242).
    pub(super) fn compose_act(
        &mut self,
        action: ferris_idea_containers::compose::ComposeAction,
        service: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = ferris_idea_containers::compose::detect(&self.compose_source()) else {
            return;
        };
        let Some(cli) = self.compose_cli_source() else {
            self.status = Some(t!("containers-no-compose"));
            cx.notify();
            return;
        };
        let Some(host) = self.docker_source() else {
            self.status = Some(t!("containers-no-docker"));
            cx.notify();
            return;
        };
        let name = service.as_deref().unwrap_or(&project.name);
        let what = match action {
            ferris_idea_containers::compose::ComposeAction::Up => {
                t!("containers-compose-up", name = name)
            }
            ferris_idea_containers::compose::ComposeAction::Down => {
                t!("containers-compose-down", name = name)
            }
            ferris_idea_containers::compose::ComposeAction::Scale(_) => {
                t!("containers-compose-scale", name = name)
            }
        };
        self.status = Some(format!("{what}…"));
        let task = cx
            .background_executor()
            .spawn(async move { cli.run(&project, &host, action, service.as_deref()) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let said = match result {
                    Ok(out) => {
                        let line = ferris_idea_containers::compose::last_line(&out);
                        // not-shown: a sentence of its own and the program's line
                        format!("{what}: {line}").into()
                    }
                    Err(e) => StatusAnswer::failure(t!(
                        "containers-compose-failed",
                        what = &what,
                        why = crate::crate_words::said(&e.to_string())
                    )),
                };
                this.set_answer(said, cx);
                this.refresh_containers(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Shows the logs of a Compose service's containers (SPEC-0242 behaviour 4).
    pub(super) fn compose_logs(&mut self, service: String, cx: &mut Context<Self>) {
        let (Some(project), Some(host)) = (
            ferris_idea_containers::compose::detect(&self.compose_source()),
            self.docker_source(),
        ) else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            let containers = host.containers().map_err(|e| e.to_string())?;
            let states = ferris_idea_containers::compose::service_states(&project, &containers);
            let state = states
                .iter()
                .find(|s| s.service == service)
                .ok_or_else(|| t!("containers-no-service", name = &service))?;
            if state.containers.is_empty() {
                return Err(t!("containers-service-empty", name = &service));
            }
            ferris_idea_containers::compose::service_logs(&host, state, 200)
                .map(|t| (service, t))
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((service, text)) => {
                        if let Some(view) = &this.containers {
                            view.update(cx, |v, cx| {
                                v.show_logs(
                                    // not-shown: shown_title words it
                                    format!("Logs: service {service}"),
                                    text,
                                    cx,
                                )
                            });
                        }
                    }
                    Err(e) => this.status = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows or hides the Containers tool window (`Containers.ToolWindow`, SPEC-0119 behaviour 7).
    pub fn toggle_containers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_containers {
            self.show_containers = false;
            self.stop_container_streams();
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = match &self.containers {
            Some(v) => v.clone(),
            None => {
                let view = cx.new(crate::ContainersView::new);
                let root = self.root.clone();
                view.update(cx, |v, _| v.set_project_root(root));
                self._containers_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &crate::ContainersEvent, window, cx| match event {
                        crate::ContainersEvent::Hide => {
                            this.show_containers = false;
                            this.stop_container_streams();
                            this.focus_active(window, cx);
                            cx.notify();
                        }
                        crate::ContainersEvent::Refresh => this.refresh_containers(cx),
                        crate::ContainersEvent::Logs(t) => this.container_logs(t.clone(), cx),
                        crate::ContainersEvent::Act(t, a) => this.container_act(t.clone(), *a, cx),
                        crate::ContainersEvent::NextContext => this.next_kube_context(cx),
                        crate::ContainersEvent::NextNamespace => this.next_kube_namespace(cx),
                        crate::ContainersEvent::NextEngine => this.next_docker_engine(cx),
                        crate::ContainersEvent::Exec(t, running) => {
                            this.container_shell(t.clone(), *running, window, cx)
                        }
                        crate::ContainersEvent::Open(url) => this.container_open(url.clone(), cx),
                        crate::ContainersEvent::Forward(kind, name, port) => {
                            this.container_forward(kind.clone(), name.clone(), *port, cx)
                        }
                        crate::ContainersEvent::StopForward(id) => {
                            ferris_idea_containers::ports::PortForwards::global().stop(*id);
                            this.status = Some(t!("containers-forward-stopped"));
                            this.refresh_containers(cx);
                        }
                        crate::ContainersEvent::Compose(action, service) => {
                            this.compose_act(*action, service.clone(), cx)
                        }
                        crate::ContainersEvent::ServiceLogs(service) => {
                            this.compose_logs(service.clone(), cx)
                        }
                        crate::ContainersEvent::Details(name) => {
                            this.container_details(name.clone(), cx)
                        }
                        crate::ContainersEvent::Pull(reference) => {
                            this.pull_image(reference.clone(), cx)
                        }
                        crate::ContainersEvent::RemoveImage(name) => {
                            this.remove_image(name.clone(), cx)
                        }
                        crate::ContainersEvent::ImageDetails(name) => {
                            this.image_details(name.clone(), cx)
                        }
                        crate::ContainersEvent::More(m) => {
                            this.containers_more(m.clone(), window, cx)
                        }
                    },
                ));
                // The watcher's and the followed logs' messages, in order (behaviours 9, 10).
                let (tx, rx) = async_channel::unbounded::<ContainerFeed>();
                self.container_feed = Some(tx);
                cx.spawn(async move |this, cx| {
                    while let Ok(m) = rx.recv().await {
                        if this
                            .update(cx, |this, cx| this.container_feed(m, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                self.containers = Some(view.clone());
                view
            }
        };
        self.refresh_containers(cx);
        self.show_containers = true;
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// The Containers tool window, if shown.
    pub fn containers_view(&self) -> Option<Entity<crate::ContainersView>> {
        self.containers.clone().filter(|_| self.show_containers)
    }

    /// Reads Docker and the chosen Kubernetes context and namespace in the background
    /// (behaviours 1, 4, 5).
    pub fn refresh_containers(&mut self, cx: &mut Context<Self>) {
        self.watch_docker_events();
        self.refresh_docker_more(cx);
        let docker = self.docker_source();
        let list = self.engine_list();
        let used = ferris_idea_containers::choose(&list, self.docker_engine.as_deref())
            .map(|e| e.name.clone());
        let engines: Vec<crate::containers_view::EngineRow> = list
            .into_iter()
            .map(|e| {
                let used = Some(&e.name) == used.as_ref();
                (e.name, e.address, e.note, used)
            })
            .collect();
        let compose = ferris_idea_containers::compose::detect(&self.compose_source());
        let kubectl = self.kubectl_source();
        let (context, namespace) = (self.kube_context.clone(), self.kube_namespace.clone());
        let known = self.kube_contexts.clone();
        let task = cx.background_executor().spawn(async move {
            let docker = match docker {
                None => Err(t!("containers-no-docker-found")),
                Some(host) => host
                    .info()
                    .and_then(|info| Ok((info, host.containers()?, host.images()?)))
                    .map(|(info, c, i)| (host.to_string(), info, c, i))
                    .map_err(|e| e.to_string()),
            };
            let kube = match kubectl {
                None => Err(
                    "kubectl is not installed (https://kubernetes.io/docs/tasks/tools/)".to_owned(),
                ),
                Some(k) => (|| {
                    let contexts = if known.is_empty() {
                        k.contexts()?
                    } else {
                        known
                    };
                    let chosen = context
                        .and_then(|c| contexts.iter().find(|x| x.name == c).cloned())
                        .or_else(|| contexts.iter().find(|x| x.current).cloned())
                        .or_else(|| contexts.first().cloned())
                        .ok_or_else(|| {
                            ferris_idea_containers::KubeError::Failed(t!("containers-no-contexts"))
                        })?;
                    let ns = namespace.unwrap_or_else(|| chosen.namespace.clone());
                    let resources = k.resources(&chosen.name, &ns);
                    let namespaces = k.namespaces(&chosen.name).unwrap_or_default();
                    Ok::<_, ferris_idea_containers::KubeError>((
                        contexts,
                        chosen.name,
                        ns,
                        namespaces,
                        resources,
                    ))
                })()
                .map_err(|e| e.to_string()),
            };
            let compose = match (&docker, compose) {
                (Ok((_, _, containers, _)), Some(p)) => {
                    let states = ferris_idea_containers::compose::service_states(&p, containers);
                    Some((p, states))
                }
                _ => None,
            };
            (docker, kube, compose)
        });
        cx.spawn(async move |this, cx| {
            let (docker, kube, compose) = task.await;
            let forwards = ferris_idea_containers::ports::PortForwards::global().list();
            let _ = this.update(cx, |this, cx| {
                let kube_view = match kube {
                    Ok((contexts, ctx, ns, namespaces, resources)) => {
                        this.kube_contexts = contexts;
                        this.kube_namespaces = namespaces;
                        this.kube_context = Some(ctx.clone());
                        this.kube_namespace = Some(ns.clone());
                        resources
                            .map(|r| (ctx.clone(), ns.clone(), r))
                            .map_err(|e| format!("{ctx} / {ns}: {e}"))
                    }
                    Err(e) => Err(e),
                };
                if let Some(view) = &this.containers {
                    view.update(cx, |v, cx| {
                        v.show_engines(engines, cx);
                        v.show_compose(compose, cx);
                        v.show_forwards(forwards, cx);
                        v.show_docker(docker, cx);
                        v.show_kube(kube_view, cx);
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Stops the event stream and the followed logs (the window is hidden).
    pub(super) fn stop_container_streams(&mut self) {
        self.docker_watch = None;
        self.stop_log_follow();
    }

    pub(super) fn stop_log_follow(&mut self) {
        if let Some(stop) = self.log_follow.take() {
            stop.stop();
        }
    }

    /// Follows the event stream of the engine in use while the window is shown (behaviour 9).
    pub(super) fn watch_docker_events(&mut self) {
        let (Some(host), Some(tx)) = (self.docker_source(), self.container_feed.clone()) else {
            self.docker_watch = None;
            return;
        };
        let address = host.to_string();
        if self
            .docker_watch
            .as_ref()
            .is_some_and(|(a, _)| *a == address)
        {
            return;
        }
        let watch = ferris_idea_containers::events::EventWatch::start(host, move |e| {
            let _ = tx.send_blocking(ContainerFeed::Watch(e));
        });
        self.docker_watch = Some((address, watch));
    }

    /// Follows the output of container `name` in the pane (behaviour 10); `since` continues
    /// after a restart in the pane already shown.
    pub(super) fn follow_container_logs(
        &mut self,
        name: String,
        since: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        self.stop_log_follow();
        let (Some(host), Some(tx)) = (self.docker_source(), self.container_feed.clone()) else {
            self.status = Some(t!("containers-no-docker"));
            cx.notify();
            return;
        };
        let stop = ferris_idea_containers::StopFlag::new();
        self.log_follow = Some(stop.clone());
        self.log_follow_gen += 1;
        let generation = self.log_follow_gen;
        let fresh = since.is_none();
        std::thread::Builder::new()
            .name("docker-logs".into())
            .spawn(move || {
                if fresh {
                    let starts = match host.start_times(&name) {
                        Ok(s) => s,
                        Err(e) => {
                            let _ = tx
                                .send_blocking(ContainerFeed::LogFailed(generation, e.to_string()));
                            return;
                        }
                    };
                    let _ =
                        tx.send_blocking(ContainerFeed::LogStart(generation, name.clone(), starts));
                }
                let query = ferris_idea_containers::logs::LogQuery {
                    tail: if fresh {
                        Some(ferris_idea_containers::logs::KEEP_LINES)
                    } else {
                        None
                    },
                    since,
                    timestamps: true,
                };
                let result = host.follow_logs(&name, &query, &stop, |text| {
                    let _ = tx.send_blocking(ContainerFeed::Log(
                        generation,
                        name.clone(),
                        text.to_owned(),
                    ));
                });
                if !stop.is_stopped() {
                    let _ = match result {
                        Ok(()) => tx.send_blocking(ContainerFeed::LogEnded(generation, name)),
                        Err(e) => {
                            tx.send_blocking(ContainerFeed::LogFailed(generation, e.to_string()))
                        }
                    };
                }
            })
            .ok();
    }

    /// Shows the details of container `name` in the pane (behaviour 11).
    pub(super) fn container_details(&mut self, name: String, cx: &mut Context<Self>) {
        self.stop_log_follow();
        let Some(host) = self.docker_source() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            let d = host.container_details(&name).map_err(|e| e.to_string());
            (name, d)
        });
        cx.spawn(async move |this, cx| {
            let (name, details) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(view) = &this.containers {
                    view.update(cx, |v, cx| v.show_details(&name, details, cx));
                }
            });
        })
        .detach();
    }

    /// Pulls an image with its progress in the pane (SPEC-0119 v6 behaviour 13).
    pub(super) fn pull_image(&mut self, reference: String, cx: &mut Context<Self>) {
        let (Some(host), Some(tx), Some(view)) = (
            self.docker_source(),
            self.container_feed.clone(),
            self.containers.clone(),
        ) else {
            return;
        };
        self.stop_log_follow();
        // not-shown: shown_title words it
        let title = format!("Pull: {reference}");
        let warning =
            ferris_idea_containers::images::ImageRef::parse(&reference).and_then(|r| r.warning());
        view.update(cx, |v, cx| {
            v.show_logs(
                title.clone(),
                warning
                    .map(|w| format!("{}\n", t!("containers-warning", warning = w.to_string())))
                    .unwrap_or_default(),
                cx,
            )
        });
        self.status = Some(t!("containers-pulling", name = &reference));
        cx.notify();
        std::thread::Builder::new()
            .name("docker-pull".into())
            .spawn(move || {
                let stop = ferris_idea_containers::StopFlag::new();
                let result = host.pull(&reference, &stop, |line| {
                    // Layer states without the moving progress bars.
                    if !line.contains(": Downloading") && !line.contains(": Extracting") {
                        let _ = tx
                            .send_blocking(ContainerFeed::Pull(title.clone(), format!("{line}\n")));
                    }
                });
                let _ = tx.send_blocking(ContainerFeed::PullDone(
                    title,
                    reference,
                    result.map_err(|e| e.to_string()),
                ));
            })
            .ok();
    }

    /// Removes an image, refused while a container uses it (behaviour 13).
    pub(super) fn remove_image(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(host) = self.docker_source() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            host.remove_image(&name)
                .map(|_| t!("containers-image-removed", name = &name))
                .map_err(|e| match e {
                    ferris_idea_containers::DockerError::Http(_, m) => m,
                    e => e.to_string(),
                })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let said = match result {
                    Ok(m) => StatusAnswer::outcome(m),
                    Err(e) => StatusAnswer::failure(t!(
                        "containers-not-removed",
                        why = crate::crate_words::said(&e)
                    )),
                };
                this.set_answer(said, cx);
                this.refresh_docker(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows an image's details in the pane (behaviour 13).
    pub(super) fn image_details(&mut self, name: String, cx: &mut Context<Self>) {
        self.stop_log_follow();
        let Some(host) = self.docker_source() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            let d = host.image_details(&name).map_err(|e| e.to_string());
            (name, d)
        });
        cx.spawn(async move |this, cx| {
            let (name, details) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(view) = &this.containers {
                    view.update(cx, |v, cx| v.show_image(&name, details, cx));
                }
            });
        })
        .detach();
    }

    /// A message of the watcher or the followed logs.
    pub(super) fn container_feed(&mut self, m: ContainerFeed, cx: &mut Context<Self>) {
        let Some(view) = self.containers.clone() else {
            return;
        };
        use ferris_idea_containers::events::WatchEvent;
        match m {
            ContainerFeed::Watch(WatchEvent::Connected) => {
                // Whatever happened while the stream was gone is read anew.
                let was_lost = view.read(cx).has_events_note();
                view.update(cx, |v, cx| v.set_events_note(None, cx));
                if was_lost {
                    self.refresh_docker(cx);
                }
            }
            ContainerFeed::Watch(WatchEvent::Lost { reason, retry_in }) => {
                let first = !view.read(cx).has_events_note();
                let note = crate::containers_view::UpdatesPaused {
                    why: reason.to_string(),
                    seconds: retry_in.as_secs_f32(),
                };
                view.update(cx, |v, cx| v.set_events_note(Some(note), cx));
                if first {
                    self.refresh_docker(cx);
                }
            }
            ContainerFeed::Watch(WatchEvent::Event(e)) => {
                if e.kind == "container"
                    && e.action == "start"
                    && let Some((name, last)) = view.read(cx).followed()
                    && e.name.as_deref() == Some(name.as_str())
                {
                    view.update(cx, |v, cx| v.log_new_run(&name, e.time, cx));
                    let since = last.map_or(0, |t| (t / 1_000_000_000) as i64);
                    self.follow_container_logs(name, Some(since), cx);
                }
                if e.changes_lists() && !self.docker_refresh_due {
                    // Events come in bursts (create, start, …): one reading shortly after.
                    self.docker_refresh_due = true;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(120))
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            this.docker_refresh_due = false;
                            this.refresh_docker(cx);
                        });
                    })
                    .detach();
                }
            }
            ContainerFeed::LogStart(g, name, starts) if g == self.log_follow_gen => {
                view.update(cx, |v, cx| {
                    v.start_log_follow(
                        // not-shown: shown_title words it
                        format!("Logs: {name}"),
                        name.clone(),
                        starts,
                        cx,
                    )
                });
            }
            ContainerFeed::Log(g, name, text) if g == self.log_follow_gen => {
                view.update(cx, |v, cx| {
                    v.log_live(&name, true, cx);
                    v.append_logs(&name, &text, cx);
                });
            }
            ContainerFeed::LogEnded(g, name) if g == self.log_follow_gen => {
                view.update(cx, |v, cx| v.log_live(&name, false, cx));
            }
            ContainerFeed::LogFailed(g, e) if g == self.log_follow_gen => {
                self.status = Some(e);
                cx.notify();
            }
            ContainerFeed::Pull(title, line) => {
                view.update(cx, |v, cx| v.append_titled(&title, &line, cx));
            }
            ContainerFeed::PullDone(title, reference, result) => {
                let (line, status) = match result {
                    Ok(done) => {
                        let (long, short) = match &done.digest {
                            Some(d) => (
                                format!("{} ({d})", done.reference),
                                format!("{} {d}", done.reference),
                            ),
                            None => (done.reference.to_string(), done.reference.to_string()),
                        };
                        (
                            format!("{}\n", t!("containers-pulled", name = long)),
                            StatusAnswer::outcome(t!("containers-pulled", name = short)),
                        )
                    }
                    Err(e) => (
                        format!(
                            "{}\n",
                            t!(
                                "containers-failed",
                                why = crate::crate_words::said(&e.to_string())
                            )
                        ),
                        StatusAnswer::failure(t!(
                            "containers-pull-failed",
                            name = &reference,
                            why = crate::crate_words::said(&e.to_string())
                        )),
                    ),
                };
                view.update(cx, |v, cx| v.append_titled(&title, &line, cx));
                self.set_answer(status, cx);
                self.refresh_docker(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    /// Reads Docker again without Kubernetes (after events, behaviour 9); the selection stays on
    /// its row.
    pub(super) fn refresh_docker(&mut self, cx: &mut Context<Self>) {
        let Some(host) = self.docker_source() else {
            return;
        };
        self.refresh_docker_more(cx);
        let compose = ferris_idea_containers::compose::detect(&self.compose_source());
        let task = cx.background_executor().spawn(async move {
            let docker = host
                .info()
                .and_then(|info| Ok((info, host.containers()?, host.images()?)))
                .map(|(info, c, i)| (host.to_string(), info, c, i))
                .map_err(|e| e.to_string());
            let compose = match (&docker, compose) {
                (Ok((_, _, containers, _)), Some(p)) => {
                    let states = ferris_idea_containers::compose::service_states(&p, containers);
                    Some((p, states))
                }
                _ => None,
            };
            (docker, compose)
        });
        cx.spawn(async move |this, cx| {
            let (docker, compose) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(view) = &this.containers {
                    view.update(cx, |v, cx| {
                        if docker.is_ok() {
                            v.show_compose(compose, cx);
                        }
                        v.show_docker(docker, cx);
                    });
                }
            });
        })
        .detach();
    }

    pub(super) fn next_kube_context(&mut self, cx: &mut Context<Self>) {
        if self.kube_contexts.is_empty() {
            return;
        }
        let at = self
            .kube_contexts
            .iter()
            .position(|c| Some(&c.name) == self.kube_context.as_ref())
            .map_or(0, |i| (i + 1) % self.kube_contexts.len());
        let next = self.kube_contexts[at].clone();
        self.status = Some(t!("containers-kube-context", name = &next.name));
        self.kube_context = Some(next.name);
        self.kube_namespace = Some(next.namespace);
        self.refresh_containers(cx);
        cx.notify();
    }

    pub(super) fn next_kube_namespace(&mut self, cx: &mut Context<Self>) {
        if self.kube_namespaces.is_empty() {
            return;
        }
        let at = self
            .kube_namespaces
            .iter()
            .position(|n| Some(n) == self.kube_namespace.as_ref())
            .map_or(0, |i| (i + 1) % self.kube_namespaces.len());
        self.kube_namespace = Some(self.kube_namespaces[at].clone());
        self.status = Some(t!(
            "containers-kube-namespace",
            name = &self.kube_namespaces[at]
        ));
        self.refresh_containers(cx);
        cx.notify();
    }

    /// Shows the last 200 lines of a container's or workload's output (behaviours 3, 5).
    pub fn container_logs(&mut self, target: crate::ContainerTarget, cx: &mut Context<Self>) {
        if let crate::ContainerTarget::Docker(name) = &target {
            self.follow_container_logs(name.clone(), None, cx);
            return;
        }
        self.stop_log_follow();
        let docker = self.docker_source();
        let kubectl = self.kubectl_source();
        let (ctx, ns) = (self.kube_context.clone(), self.kube_namespace.clone());
        let task = cx.background_executor().spawn(async move {
            match &target {
                crate::ContainerTarget::Docker(name) => {
                    let host = docker.ok_or_else(|| t!("containers-no-docker"))?;
                    host.logs(name, 200)
                        .map(|t| (name.clone(), t))
                        .map_err(|e| e.to_string())
                }
                crate::ContainerTarget::Kube(kind, name) => {
                    let k = kubectl.ok_or_else(|| t!("containers-no-kubectl"))?;
                    let object = match kind.as_str() {
                        "Pod" => name.clone(),
                        "Deployment" | "StatefulSet" | "DaemonSet" | "Job" => {
                            format!("{}/{name}", kind.to_lowercase())
                        }
                        other => return Err(t!("containers-no-logs", kind = other)),
                    };
                    k.logs(
                        ctx.as_deref().unwrap_or_default(),
                        ns.as_deref().unwrap_or("default"),
                        &object,
                        200,
                    )
                    .map(|t| (format!("{kind} {name}"), t))
                    .map_err(|e| e.to_string())
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result: Result<(String, String), String> = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((title, text)) => {
                        if let Some(view) = &this.containers {
                            view.update(cx, |v, cx| {
                                v.show_logs(
                                    // not-shown: shown_title words it
                                    format!("Logs: {title}"),
                                    text,
                                    cx,
                                )
                            });
                        }
                    }
                    Err(e) => this.status = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Starts, stops, restarts or removes a container, or restarts a Kubernetes workload, then
    /// reads everything again (behaviours 2, 6).
    pub fn container_act(
        &mut self,
        target: crate::ContainerTarget,
        action: ferris_idea_containers::ContainerAction,
        cx: &mut Context<Self>,
    ) {
        let docker = self.docker_source();
        let kubectl = self.kubectl_source();
        let (ctx, ns) = (self.kube_context.clone(), self.kube_namespace.clone());
        let task = cx.background_executor().spawn(async move {
            match &target {
                crate::ContainerTarget::Docker(name) => {
                    let host = docker.ok_or_else(|| t!("containers-no-docker"))?;
                    host.act(name, action)
                        .map(|_| done(action, name))
                        .map_err(|e| e.to_string())
                }
                crate::ContainerTarget::Kube(kind, name) => {
                    let k = kubectl.ok_or_else(|| t!("containers-no-kubectl"))?;
                    k.restart(
                        ctx.as_deref().unwrap_or_default(),
                        ns.as_deref().unwrap_or("default"),
                        kind,
                        name,
                    )
                    .map(|out| out.trim().to_owned())
                    .map_err(|e| e.to_string())
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result: Result<String, String> = task.await;
            let _ = this.update(cx, |this, cx| {
                let said = match result {
                    Ok(done) => done.into(),
                    Err(e) => StatusAnswer::failure(t!(
                        "containers-failed",
                        why = crate::crate_words::said(&e)
                    )),
                };
                this.set_answer(said, cx);
                this.refresh_containers(cx);
                cx.notify();
            });
        })
        .detach();
    }
}
