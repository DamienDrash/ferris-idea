//! The Containers window's actions of `SPEC-0119` v7 and `SPEC-0242` v5 (gaps G1–G6 of OBS-0029)
//! in the workbench: networks, volumes and prune; processes and files of a container; Kubernetes
//! sections, YAML, describe and debug containers; Compose scaling and jump to source; the
//! context menu of a row and copying names.

use ferris_idea_containers::networks::PruneKind;
use ferris_idea_i18n::t;
use gpui::{AppContext, Context, Window, px};

use super::WorkbenchView;
use super::menus::MenuPlace;
use crate::TerminalView;
use crate::containers_view::MoreEvent;
use crate::context_menu::{MenuEntry, MenuItem};
use crate::status_note_model::StatusAnswer;

/// Action ids of the Containers menu: this prefix and the key the item presses.
pub(crate) const MENU_PREFIX: &str = "FerrisIDEA.Containers.key:";

impl WorkbenchView {
    /// Reads the engine's networks and volumes into the window (behaviours 15, 16).
    pub(crate) fn refresh_docker_more(&mut self, cx: &mut Context<Self>) {
        let Some(host) = self.docker_source() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            (
                host.networks().unwrap_or_default(),
                host.volumes().unwrap_or_default(),
            )
        });
        cx.spawn(async move |this, cx| {
            let (networks, volumes) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(view) = &this.containers {
                    view.update(cx, |v, cx| v.show_docker_more(networks, volumes, cx));
                }
            });
        })
        .detach();
    }

    /// The Containers menu of the selected row: its keys made visible (behaviour 22).
    pub(crate) fn containers_menu(&self, cx: &Context<Self>) -> Vec<MenuEntry> {
        let Some(view) = &self.containers else {
            return Vec::new();
        };
        view.read(cx)
            .menu()
            .into_iter()
            .map(|(label, key, enabled)| {
                MenuEntry::Item(MenuItem {
                    label,
                    action: format!("{MENU_PREFIX}{key}"),
                    enabled,
                    checked: false,
                })
            })
            .collect()
    }

    /// Runs a Containers menu item: presses its key in the window.
    pub(crate) fn containers_menu_item(&mut self, action: &str, cx: &mut Context<Self>) {
        let (Some(key), Some(view)) = (action.strip_prefix(MENU_PREFIX), self.containers.clone())
        else {
            return;
        };
        view.update(cx, |v, cx| v.menu_choose(key, cx));
    }

    /// Shows `result` as a titled text in the pane, or its error in the status line.
    fn containers_text(
        &mut self,
        title: String,
        work: impl FnOnce() -> Result<String, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.stop_log_follow();
        let task = cx.background_executor().spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let text = result.unwrap_or_else(|e| e);
                if let Some(view) = &this.containers {
                    view.update(cx, |v, cx| v.show_text(title, text, cx));
                }
            });
        })
        .detach();
    }

    /// Runs `work` in the background, puts its message into the status line and reads Docker
    /// again.
    fn containers_change(
        &mut self,
        work: impl FnOnce() -> StatusAnswer + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let task = cx.background_executor().spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let message = task.await;
            let _ = this.update(cx, |this, cx| {
                this.set_answer(message, cx);
                this.refresh_docker(cx);
                this.refresh_docker_more(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The window asked for one of the actions of `SPEC-0119` v7 or `SPEC-0242` v5.
    pub(crate) fn containers_more(
        &mut self,
        event: MoreEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let docker = self.docker_source();
        let kubectl = self.kubectl_source();
        let context = self.kube_context.clone().unwrap_or_default();
        let namespace = self
            .kube_namespace
            .clone()
            .unwrap_or_else(|| "default".into());
        let no_docker = |this: &mut Self, cx: &mut Context<Self>| {
            this.status = Some(t!("containers-no-docker"));
            cx.notify();
        };
        match event {
            MoreEvent::ReadSection(section) => {
                let Some(k) = kubectl else { return };
                if context.is_empty() {
                    return;
                }
                let task = cx.background_executor().spawn(async move {
                    k.section(&context, &namespace, section)
                        .map_err(|e| e.to_string())
                });
                cx.spawn(async move |this, cx| {
                    let result = task.await;
                    let _ = this.update(cx, |this, cx| {
                        if let Some(view) = &this.containers {
                            view.update(cx, |v, cx| v.show_kube_section(section, result, cx));
                        }
                    });
                })
                .detach();
            }
            MoreEvent::NetworkDetails(name) | MoreEvent::VolumeDetails(name)
                if docker.is_none() =>
            {
                let _ = name;
                no_docker(self, cx)
            }
            MoreEvent::NetworkDetails(name) => {
                let host = docker.expect("checked");
                self.containers_text(
                    // not-shown: shown_title words it
                    format!("Network: {name}"),
                    move || {
                        host.network_details(&name)
                            .map(details_text)
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            MoreEvent::VolumeDetails(name) => {
                let host = docker.expect("checked");
                self.containers_text(
                    // not-shown: shown_title words it
                    format!("Volume: {name}"),
                    move || {
                        host.volume_details(&name)
                            .map(details_text)
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            MoreEvent::RemoveNetwork(name) => {
                let Some(host) = docker else {
                    return no_docker(self, cx);
                };
                self.containers_change(
                    move || match host.remove_network(&name) {
                        Ok(()) => {
                            StatusAnswer::outcome(t!("containers-network-removed", name = &name))
                        }
                        Err(e) => StatusAnswer::failure(t!(
                            "containers-not-removed",
                            why = crate::crate_words::said(&e.to_string())
                        )),
                    },
                    cx,
                );
            }
            MoreEvent::RemoveVolume(name) => {
                let Some(host) = docker else {
                    return no_docker(self, cx);
                };
                self.containers_change(
                    move || match host.remove_volume(&name) {
                        Ok(()) => {
                            StatusAnswer::outcome(t!("containers-volume-removed", name = &name))
                        }
                        Err(e) => StatusAnswer::failure(t!(
                            "containers-not-removed",
                            why = crate::crate_words::said(&e.to_string())
                        )),
                    },
                    cx,
                );
            }
            MoreEvent::Prune(plan) => {
                let Some(host) = docker else {
                    return no_docker(self, cx);
                };
                self.containers_change(
                    move || {
                        let done = host.prune(&plan);
                        let failed: Vec<String> = done
                            .iter()
                            .filter_map(|(n, e)| e.as_ref().map(|e| format!("{n}: {e}")))
                            .collect();
                        let removed = done.len() - failed.len();
                        let done = match plan.kind {
                            PruneKind::Containers => {
                                t!("containers-pruned-containers", n = removed)
                            }
                            PruneKind::Images => t!("containers-pruned-images", n = removed),
                            PruneKind::Networks => t!("containers-pruned-networks", n = removed),
                            PruneKind::Volumes => t!("containers-pruned-volumes", n = removed),
                        };
                        if failed.is_empty() {
                            StatusAnswer::outcome(done)
                        } else {
                            StatusAnswer::failure(t!(
                                "containers-pruned-not",
                                done = done,
                                list = failed.join("; ")
                            ))
                        }
                    },
                    cx,
                );
            }
            MoreEvent::Top(name) => {
                let Some(host) = docker else {
                    return no_docker(self, cx);
                };
                self.containers_text(
                    // not-shown: shown_title words it
                    format!("Processes: {name}"),
                    move || {
                        host.top(&name)
                            .map(|t| t.lines().join("\n"))
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            MoreEvent::Files(name, path) => {
                let Some(host) = docker else {
                    return no_docker(self, cx);
                };
                self.stop_log_follow();
                let task = cx.background_executor().spawn(async move {
                    let entries = host.list_files(&name, &path).map_err(|e| e.to_string());
                    (name, path, entries)
                });
                cx.spawn(async move |this, cx| {
                    let (name, path, entries) = task.await;
                    let _ = this.update(cx, |this, cx| {
                        if let Some(view) = &this.containers {
                            view.update(cx, |v, cx| v.show_files(name, path, entries, cx));
                        }
                    });
                })
                .detach();
            }
            MoreEvent::ReadFile(name, path) => {
                let Some(host) = docker else {
                    return no_docker(self, cx);
                };
                self.containers_text(
                    // not-shown: shown_title words it
                    format!("File: {name}:{path}"),
                    move || {
                        host.read_file(&name, &path)
                            .map(|f| {
                                if f.binary {
                                    t!("containers-file-binary", file = &path, bytes = f.size)
                                } else if f.cut {
                                    format!(
                                        "{}\n— {}",
                                        f.text,
                                        t!(
                                            "containers-file-cut",
                                            shown = ferris_idea_containers::files::READ_LIMIT,
                                            bytes = f.size
                                        )
                                    )
                                } else {
                                    f.text
                                }
                            })
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            MoreEvent::Yaml(kind, name) | MoreEvent::Describe(kind, name) if kubectl.is_none() => {
                let _ = (kind, name);
                self.status = Some(t!("containers-no-kubectl"));
                cx.notify();
            }
            MoreEvent::Yaml(kind, name) => {
                let k = kubectl.expect("checked");
                self.containers_text(
                    format!("YAML: {kind} {name}"),
                    move || {
                        k.object_yaml(&context, &namespace, &kind, &name)
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            MoreEvent::Describe(kind, name) => {
                let k = kubectl.expect("checked");
                self.containers_text(
                    // not-shown: shown_title words it
                    format!("Describe: {kind} {name}"),
                    move || {
                        k.describe_object(&context, &namespace, &kind, &name)
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            MoreEvent::Debug(pod) => {
                let Some(k) = kubectl else {
                    self.status = Some(t!("containers-no-kubectl"));
                    cx.notify();
                    return;
                };
                let args = k
                    .first_container(&context, &namespace, &pod)
                    .and_then(|target| {
                        k.debug_args(
                            &context,
                            &namespace,
                            &pod,
                            &target,
                            ferris_idea_containers::kube_more::DEBUG_IMAGE,
                            None,
                        )
                    });
                match args {
                    Ok(args) => {
                        let command: Vec<String> = std::iter::once(k.program.display().to_string())
                            .chain(args)
                            .collect();
                        let root = self.root.clone();
                        let view = cx.new(|cx| TerminalView::with_command(root, command, cx));
                        self.restore_terminals(window, cx);
                        self.add_terminal_tab(
                            Some(view),
                            Some(t!("containers-debug", name = &pod)),
                            window,
                            cx,
                        );
                        self.show_terminal = true;
                        self.focus_terminal(window, cx);
                    }
                    Err(e) => self.status = Some(e.to_string()),
                }
                cx.notify();
            }
            MoreEvent::Scale(service, n) => self.compose_act(
                ferris_idea_containers::compose::ComposeAction::Scale(n),
                Some(service),
                cx,
            ),
            MoreEvent::JumpToSource(service) => {
                let found = ferris_idea_containers::compose::detect(&self.compose_source())
                    .and_then(|p| ferris_idea_containers::compose::service_line(&p, &service));
                match found {
                    Some((file, line)) => self.open_at(&file, Some(line), None, window, cx),
                    None => {
                        self.status = Some(t!("containers-service-not-in-file", name = &service));
                        cx.notify();
                    }
                }
            }
            MoreEvent::Copy(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                self.status = Some(t!("containers-copied", text = &text));
                cx.notify();
            }
            MoreEvent::ContextMenu(at) => {
                let at = at.unwrap_or_else(|| {
                    gpui::point(px(240.), window.viewport_size().height - px(200.))
                });
                self.open_context_menu(MenuPlace::Containers, None, at, cx);
            }
            MoreEvent::Note(text) => {
                self.status = Some(text);
                cx.notify();
            }
        }
    }
}

/// Details of a network or a volume as text: the lines, then the inspect JSON.
fn details_text(d: ferris_idea_containers::networks::ObjectDetails) -> String {
    let mut out: Vec<String> = d.lines.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    out.push(String::new());
    out.push(t!("containers-inspect"));
    out.push(serde_json::to_string_pretty(&d.inspect).unwrap_or_default());
    out.join("\n")
}
