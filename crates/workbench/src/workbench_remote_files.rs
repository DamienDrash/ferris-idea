//! The Remote tool window in the workbench: hosts, files, backends, search, symbols and run
//! configurations on a remote host. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use crate::status_note_model::StatusAnswer;
use ferris_idea_i18n::t;

/// What a person did with a file or folder of the host.
#[derive(Clone, Copy)]
pub(super) enum HostChange {
    Created,
    Renamed,
    Deleted,
}

impl HostChange {
    /// The sentence of the status bar about `file` (`host:path`).
    fn said(self, file: &str) -> String {
        match self {
            Self::Created => t!("remote-did-create", file = file),
            Self::Renamed => t!("remote-did-rename", file = file),
            Self::Deleted => t!("remote-did-delete", file = file),
        }
    }
}

/// The status line of a copy between the project and a host (`SPEC-0253` v4 behaviour 10):
/// where it went, how many files and folders, and the links left out.
fn transferred(up: bool, done: &ferris_idea_remote::transfer::Copied) -> String {
    let target = done.target.to_string();
    let mut s = if up {
        t!("remote-did-upload", n = done.files, target = target)
    } else {
        t!("remote-did-download", n = done.files, target = target)
    };
    if done.folders > 0 {
        s.push_str(&format!(", {}", t!("remote-did-folders", n = done.folders)));
    }
    if done.links_skipped > 0 {
        s.push_str(&format!(
            "; {}",
            t!("remote-did-links", n = done.links_skipped)
        ));
    }
    s
}

impl WorkbenchView {
    pub(super) fn ensure_remote(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<crate::RemoteView> {
        if let Some(v) = &self.remote_view {
            return v.clone();
        }
        let view = cx.new(crate::RemoteView::new);
        self._remote_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::RemoteEvent, window, cx| match event {
                crate::RemoteEvent::Hide => {
                    this.show_remote = false;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                crate::RemoteEvent::Connect(spec) => {
                    let target = this.remote_target(spec);
                    this.remote_connect(target, cx);
                }
                crate::RemoteEvent::Browse(path) => this.remote_browse(path.clone(), cx),
                crate::RemoteEvent::Expand(path) => {
                    if let (Some(remote), Some(v)) = (this.remote.clone(), this.remote_view.clone())
                    {
                        crate::remote_view::expand(remote, v, path.clone(), cx);
                    }
                }
                crate::RemoteEvent::Open(path) => this.remote_open(path.clone(), window, cx),
                crate::RemoteEvent::Refresh => match this.remote_dir.clone() {
                    Some(dir) => this.remote_browse(dir, cx),
                    None => this.load_remote_hosts(cx),
                },
                crate::RemoteEvent::Terminal => this.remote_terminal(window, cx),
                crate::RemoteEvent::StartBackend => this.remote_start_backend(cx),
                crate::RemoteEvent::Search(query) => this.remote_search(query.clone(), cx),
                crate::RemoteEvent::OpenAt(path, line) => {
                    this.remote_open_line = Some((path.clone(), *line));
                    this.remote_open(path.clone(), window, cx);
                }
                crate::RemoteEvent::Create(path, dir) => {
                    this.remote_create(path.clone(), *dir, window, cx)
                }
                crate::RemoteEvent::Rename(from, to) => {
                    this.remote_rename(from.clone(), to.clone(), cx)
                }
                crate::RemoteEvent::Upload(local, into) => {
                    this.remote_upload(local.clone(), into.clone(), cx)
                }
                crate::RemoteEvent::Move(from, to) => {
                    this.remote_move(from.clone(), to.clone(), cx)
                }
                crate::RemoteEvent::AskDelete(path) => this.remote_ask_delete(path.clone(), cx),
                crate::RemoteEvent::Delete(path, recursive) => {
                    this.remote_delete(path.clone(), *recursive, cx)
                }
                crate::RemoteEvent::FocusField => {
                    if let Some(v) = &this.remote_view {
                        window.focus(&v.read(cx).field_focus(cx), cx);
                    }
                }
                crate::RemoteEvent::Symbols(query) => this.remote_symbols(query.clone(), cx),
                crate::RemoteEvent::Problems => {
                    let problems = this.remote_problems.clone();
                    if let Some(v) = &this.remote_view {
                        v.update(cx, |v, cx| match problems {
                            Some(list) => v.show_hits(list, cx),
                            None => v.show_error(t!("remote-no-problems"), cx),
                        });
                    }
                }
                crate::RemoteEvent::RunConfigs => this.remote_run_configs(cx),
                crate::RemoteEvent::RunConfig(name) => {
                    this.remote_run_config(name.clone(), window, cx)
                }
                // Remote Development (SPEC-0317 v3 behaviours 1–3).
                crate::RemoteEvent::OpenProject(host, folder) => {
                    this.remote_open_project(host.clone(), folder.clone(), cx)
                }
                crate::RemoteEvent::CancelOpen => this.remote_cancel_open(cx),
                // Ferris IDEA's own hosts (SPEC-0121 v5 behaviour 1b).
                crate::RemoteEvent::AddHost(host) => this.remote_add_host(host.clone(), cx),
                crate::RemoteEvent::RemoveHost(alias) => this.remote_remove_host(alias.clone(), cx),
                crate::RemoteEvent::Hosts => {
                    this.remote = None;
                    this.remote_dir = None;
                    this.remote_backend = None;
                    this.remote_problems = None;
                    if let Some(v) = &this.remote_view {
                        v.update(cx, |v, cx| v.leave(cx));
                    }
                    this.load_remote_hosts(cx);
                }
            },
        ));
        self.remote_view = Some(view.clone());
        self.load_remote_hosts(cx);
        self.watch_remote_hosts(cx);
        view
    }

    /// The files the host list comes from (`SPEC-0121` v7 behaviour 5a): the SSH configuration
    /// and, without a `-F` file of the caller's own, Ferris IDEA's own host list
    /// (`<settings folder>/ssh/config`).
    pub(super) fn remote_host_files(&self) -> Vec<PathBuf> {
        let mut files = vec![self.remote_ssh_config()];
        let own_config = self.remote_extra.iter().any(|a| a.starts_with("-F"));
        if !own_config && let Some(own) = ferris_idea_remote::host_files() {
            files.push(own.own);
        }
        files
    }

    /// Reads the host list again whenever one of its files changes, while the window lives
    /// (`SPEC-0121` v7 behaviour 5a): checked every second by size and modification time.
    pub(super) fn watch_remote_hosts(&mut self, cx: &mut Context<Self>) {
        let stamp = |files: &[PathBuf]| -> Vec<Option<(std::time::SystemTime, u64)>> {
            files
                .iter()
                .map(|f| {
                    std::fs::metadata(f)
                        .ok()
                        .map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len()))
                })
                .collect()
        };
        let mut seen = stamp(&self.remote_host_files());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                let Ok(files) = this.update(cx, |this, _| this.remote_host_files()) else {
                    return;
                };
                let now = stamp(&files);
                if now != seen {
                    seen = now;
                    if this
                        .update(cx, |this, cx| this.load_remote_hosts(cx))
                        .is_err()
                    {
                        return;
                    }
                }
            }
        })
        .detach();
    }

    /// Uses these extra `ssh` arguments for every host (tests: a private config and key). A
    /// `-F <config>` among them is also where the host list comes from.
    pub fn set_remote_ssh(&mut self, extra: Vec<String>) {
        self.remote_extra = extra;
    }

    /// The SSH configuration the Remote Host window lists its hosts from: `~/.ssh/config`, or the
    /// `-F` file of [`Self::set_remote_ssh`] (tests).
    pub fn remote_ssh_config(&self) -> PathBuf {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        ferris_idea_remote::ssh_config_file(&self.remote_extra, &home)
    }

    /// Adds `host` to Ferris IDEA's own host list in the background (`SPEC-0121` v5 behaviour 1b):
    /// the form closes and the list is read again, or the form shows the refusal.
    pub fn remote_add_host(&mut self, host: ferris_idea_remote::OwnHost, cx: &mut Context<Self>) {
        let alias = host.alias.clone();
        let task = cx.background_executor().spawn(async move {
            let files = ferris_idea_remote::host_files()
                .ok_or(ferris_idea_remote::HostFileError::NoFiles)?;
            ferris_idea_remote::add_host(&files, &host, false)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let answer = result.as_ref().map(|_| ()).map_err(|e| e.to_string());
                if answer.is_ok() {
                    this.status = Some(t!("remote-host-added", name = &alias));
                    this.load_remote_hosts(cx);
                }
                if let Some(v) = &this.remote_view {
                    v.update(cx, |v, cx| v.host_added(answer, cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Removes `alias` from Ferris IDEA's own host list in the background; a refusal is shown in the
    /// window.
    pub fn remote_remove_host(&mut self, alias: String, cx: &mut Context<Self>) {
        let name = alias.clone();
        let task = cx.background_executor().spawn(async move {
            let files = ferris_idea_remote::host_files()
                .ok_or(ferris_idea_remote::HostFileError::NoFiles)?;
            ferris_idea_remote::remove_host(&files, &name, false)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(_) => {
                        this.status = Some(t!("remote-host-removed", name = &alias));
                        this.load_remote_hosts(cx);
                    }
                    Err(e) => {
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A target from what the user typed: an alias or `[user@]host[:port]`.
    pub(super) fn remote_target(&self, spec: &str) -> ferris_idea_remote::SshTarget {
        ferris_idea_remote::SshTarget::parse(spec, &self.remote_extra)
    }

    pub(super) fn load_remote_hosts(&mut self, cx: &mut Context<Self>) {
        let extra = self.remote_extra.clone();
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_remote::host_list(&extra) });
        cx.spawn(async move |this, cx| {
            let hosts = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.remote_view {
                    v.update(cx, |v, cx| v.show_hosts(hosts, cx));
                }
            });
        })
        .detach();
    }

    /// Shows or hides the Remote Host tool window (`Remote.ToolWindow`, SPEC-0121 behaviour 5).
    pub fn toggle_remote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_remote {
            self.show_remote = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = self.ensure_remote(window, cx);
        self.show_remote = true;
        window.focus(&view.read(cx).field_focus(cx), cx);
        cx.notify();
    }

    /// The Remote Host tool window, if shown.
    pub fn remote_view(&self) -> Option<Entity<crate::RemoteView>> {
        self.remote_view.clone().filter(|_| self.show_remote)
    }

    /// Connects to `target` in the background and shows its home folder (behaviour 1).
    pub fn remote_connect(
        &mut self,
        target: ferris_idea_remote::SshTarget,
        cx: &mut Context<Self>,
    ) {
        let label = target.host.clone();
        if let Some(v) = &self.remote_view {
            v.update(cx, |v, cx| {
                v.show_busy(t!("remote-connecting", host = &label), cx)
            });
        }
        let remote = ferris_idea_remote::Remote::new(target);
        let r = remote.clone();
        let task = cx.background_executor().spawn(async move {
            let home = r.home()?;
            let entries = r.list(&home)?;
            Ok::<_, ferris_idea_remote::RemoteError>((home, entries))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((home, entries)) => {
                        this.remote = Some(remote);
                        this.remote_home = Some(home.clone());
                        this.remote_dir = Some(home.clone());
                        this.status = Some(t!("remote-connected", host = &label));
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| v.show_dir(label, home, entries, cx));
                        }
                    }
                    Err(e) => {
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows folder `path` of the connected host (`~` is the home folder).
    pub fn remote_browse(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let path = match (path.strip_prefix('~'), &self.remote_home) {
            (Some(rest), Some(home)) => format!("{home}{rest}"),
            _ => path,
        };
        let label = remote.target.host.clone();
        let task = cx.background_executor().spawn(async move {
            let dir = remote.resolve_dir(&path)?;
            let entries = remote.list(&dir)?;
            Ok::<_, ferris_idea_remote::RemoteError>((dir, entries))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = this.remote_view.clone() {
                    match result {
                        Ok((dir, entries)) => {
                            this.remote_dir = Some(dir.clone());
                            v.update(cx, |v, cx| v.show_dir(label, dir, entries, cx));
                        }
                        Err(e) => v.update(cx, |v, cx| v.show_error(e.to_string(), cx)),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Copies remote file `path` into the cache and opens the copy (behaviour 4).
    pub fn remote_open(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let Some(local) = ferris_idea_remote::mirror_path(
            &ferris_idea_remote::cache_dir(),
            &remote.target,
            &path,
        ) else {
            self.set_answer(
                StatusAnswer::failure(t!("remote-cannot-open", file = &path)),
                cx,
            );
            cx.notify();
            return;
        };
        let r = remote.clone();
        let remote_path = path.clone();
        let task = cx.background_executor().spawn(async move {
            let file = r.read(&remote_path)?;
            if let Some(dir) = local.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| ferris_idea_remote::RemoteError::Failed(e.to_string()))?;
            }
            std::fs::write(&local, &file.bytes)
                .map_err(|e| ferris_idea_remote::RemoteError::Failed(e.to_string()))?;
            let local = local.canonicalize().unwrap_or(local);
            Ok::<_, ferris_idea_remote::RemoteError>((local, file))
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = cx.update_window(window_handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    match result {
                        Ok((local, file)) => {
                            // An editor still showing an older copy reads the new one.
                            if let Some(e) = this.editors.get(&local).cloned() {
                                e.update(cx, |e, cx| e.check_disk(cx));
                            }
                            this.remote_files.insert(
                                local.clone(),
                                RemoteOpened {
                                    remote: remote.clone(),
                                    path: path.clone(),
                                    stamp: file.stamp,
                                    base: file.bytes,
                                    host: None,
                                },
                            );
                            this.open(&local, window, cx);
                            if let Some((p, line)) = this.remote_open_line.take()
                                && p == path
                                && let Some(e) = this.active_editor()
                            {
                                e.update(cx, |e, cx| e.go_to(line, 0, cx));
                            }
                            this.status = Some(t!(
                                "remote-opened",
                                file = format!("{}:{path}", remote.target.host)
                            ));
                            this.remote_check(path.clone(), cx);
                        }
                        Err(e) => {
                            if let Some(v) = &this.remote_view {
                                v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                            }
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    /// Starts Ferris IDEA's backend on the connected host for the folder shown: a Ferris IDEA of this
    /// version there, or this one uploaded when the host has the same system (`SPEC-0158`
    /// behaviours 1–4).
    pub fn remote_start_backend(&mut self, cx: &mut Context<Self>) {
        let (Some(remote), Some(folder)) = (self.remote.clone(), self.remote_dir.clone()) else {
            return;
        };
        if let Some(v) = &self.remote_view {
            v.update(cx, |v, cx| {
                v.show_busy(t!("remote-backend-starting", folder = &folder), cx)
            });
        }
        let binary = self
            .remote_backend_binary
            .clone()
            .unwrap_or_else(|| std::env::current_exe().unwrap_or_default());
        let dir = folder.clone();
        let install = self.remote_backend_dir.clone();
        let task = cx.background_executor().spawn(async move {
            let installed = ferris_idea_remote::ensure_backend(
                &remote,
                &install,
                env!("CARGO_PKG_VERSION"),
                &binary,
            )?;
            let backend = ferris_idea_remote::Backend::start(&remote, installed.path(), &dir)?;
            Ok::<_, ferris_idea_remote::RemoteError>((installed, backend))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((installed, backend)) => {
                        let name = backend.server.clone();
                        let tools = backend.tools.len();
                        this.status = Some(match installed {
                            ferris_idea_remote::Installed::Present(_) => t!(
                                "remote-backend-found",
                                name = &name,
                                folder = &folder,
                                tools = tools
                            ),
                            ferris_idea_remote::Installed::Uploaded(_) => t!(
                                "remote-backend-uploaded",
                                name = &name,
                                folder = &folder,
                                tools = tools
                            ),
                        });
                        this.remote_backend = Some((
                            folder.clone(),
                            std::sync::Arc::new(std::sync::Mutex::new(backend)),
                        ));
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| {
                                v.clear_busy(cx);
                                v.set_backend(Some((name, folder.clone())), cx);
                            });
                        }
                    }
                    Err(e) => {
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Uploads backends to `dir` below the host's home instead (self-test).
    pub fn set_remote_backend_dir(&mut self, dir: &str) {
        self.remote_backend_dir = dir.to_owned();
    }

    /// Uploads `binary` as the backend instead of this program (window tests, which run in a test
    /// binary that is no `ferris-idea`).
    pub fn set_remote_backend_binary(&mut self, binary: PathBuf) {
        self.remote_backend_binary = Some(binary);
    }

    /// The backend's folder on the host, if one runs.
    pub fn remote_backend_folder(&self) -> Option<&str> {
        self.remote_backend.as_ref().map(|(f, _)| f.as_str())
    }

    /// Searches the host's project through its backend (`search_in_files` there) and lists the hits
    /// in the Remote Host window (`SPEC-0158` behaviour 5).
    pub fn remote_search(&mut self, query: String, cx: &mut Context<Self>) {
        let Some((folder, backend)) = self.remote_backend.clone() else {
            return;
        };
        if let Some(v) = &self.remote_view {
            v.update(cx, |v, cx| {
                v.show_busy(t!("remote-searching", text = &query), cx)
            });
        }
        let task = cx.background_executor().spawn(async move {
            let mut b = backend
                .lock()
                .map_err(|_| ferris_idea_remote::RemoteError::Failed(t!("remote-backend-busy")))?;
            b.call("search_in_files", serde_json::json!({"pattern": query}))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.remote_view {
                    match result {
                        Ok(found) => {
                            let hits: Vec<(String, usize, String)> = found["matches"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .map(|m| {
                                            (
                                                ferris_idea_remote::join(
                                                    &folder,
                                                    m["path"].as_str().unwrap_or_default(),
                                                ),
                                                m["line"].as_u64().unwrap_or(0) as usize,
                                                m["line_text"]
                                                    .as_str()
                                                    .unwrap_or_default()
                                                    .to_owned(),
                                            )
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            v.update(cx, |v, cx| v.show_hits(hits, cx));
                        }
                        Err(e) => v.update(cx, |v, cx| v.show_error(e.to_string(), cx)),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Creates a file or folder on the connected host, reads the folder again and opens a new
    /// file (`SPEC-0253` behaviours 1, 4).
    pub fn remote_create(
        &mut self,
        path: String,
        dir: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let kind = if dir {
            ferris_idea_remote::NewEntry::Dir
        } else {
            ferris_idea_remote::NewEntry::File
        };
        let r = remote.clone();
        let target = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { r.create(&target, kind) });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = cx.update_window(window_handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.remote_changed(&path, result, HostChange::Created, cx);
                    if !dir
                        && this
                            .status
                            .as_deref()
                            .is_some_and(|s| s.starts_with("Created"))
                    {
                        this.remote_open(path.clone(), window, cx);
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    /// Shows the outcome of a change on the host and reads its folder again, selecting `path`.
    pub(super) fn remote_changed(
        &mut self,
        path: &str,
        result: Result<(), ferris_idea_remote::RemoteError>,
        what: HostChange,
        cx: &mut Context<Self>,
    ) {
        let host = self
            .remote
            .as_ref()
            .map(|r| r.target.host.clone())
            .unwrap_or_default();
        match result {
            Ok(()) => {
                self.status = Some(what.said(&format!("{host}:{path}")));
                if let Some(v) = &self.remote_view {
                    let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                    v.update(cx, |v, _| v.select_after_refresh(name));
                }
                self.remote_browse(ferris_idea_remote::parent(path), cx);
            }
            Err(e) => {
                if let Some(v) = &self.remote_view {
                    v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                }
            }
        }
    }

    /// Renames or moves an entry on the connected host (`SPEC-0253` behaviour 2).
    pub fn remote_rename(&mut self, from: String, to: String, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let (f, t) = (from.clone(), to.clone());
        let task = cx
            .background_executor()
            .spawn(async move { remote.rename(&f, &t) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let ok = result.is_ok();
                this.remote_changed(&to, result, HostChange::Renamed, cx);
                if ok && this.remote_files.values().any(|o| o.path == from) {
                    this.status = Some(t!("remote-did-rename-open", to = &to, from = &from));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Uploads a project file or folder dropped on the Remote Host list into folder `into` of
    /// the connected host (`SPEC-0253` v4 behaviour 10). Only entries of this project are
    /// uploaded; a taken name is refused, nothing is replaced.
    pub fn remote_upload(&mut self, local: PathBuf, into: String, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        if !local.starts_with(&self.root) {
            if let Some(v) = &self.remote_view {
                v.update(cx, |v, cx| {
                    v.show_error(t!("remote-upload-only-project"), cx)
                });
            }
            return;
        }
        let (l, i) = (local.clone(), into.clone());
        let task = cx
            .background_executor()
            .spawn(async move { remote.upload(&l, &i) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(done) => {
                        this.status = Some(transferred(true, &done));
                        this.remote_refresh_shown(cx);
                    }
                    Err(e) => {
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Reads the folder shown in the Remote Host window again, with the folders open in it, so a
    /// drop leaves the view where it was (`SPEC-0253` v4 behaviour 10).
    pub(super) fn remote_refresh_shown(&mut self, cx: &mut Context<Self>) {
        let shown = self
            .remote_view
            .as_ref()
            .and_then(|v| v.read(cx).place().map(|(_, p)| p.clone()));
        if let Some(folder) = shown {
            self.remote_browse(folder, cx);
        }
    }

    /// Moves an entry dropped on another folder of the Remote Host list there; the folder shown
    /// stays (`SPEC-0253` v4 behaviour 10).
    pub fn remote_move(&mut self, from: String, to: String, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let (f, t) = (from.clone(), to.clone());
        let task = cx
            .background_executor()
            .spawn(async move { remote.rename(&f, &t) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.status = Some(t!("remote-moved", from = &from, to = &to));
                        this.remote_refresh_shown(cx);
                    }
                    Err(e) => {
                        if let Some(v) = &this.remote_view {
                            v.update(cx, |v, cx| v.show_error(e.to_string(), cx));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads an entry of the Remote Host list dropped on a folder of the Project tree into
    /// that folder (`SPEC-0253` v4 behaviour 10); a taken name is refused, nothing is replaced.
    pub fn remote_download(
        &mut self,
        drag: crate::remote_view::RemoteDrag,
        into: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        if !into.starts_with(&self.root) || !into.is_dir() {
            return;
        }
        let i = into.clone();
        let task = cx
            .background_executor()
            .spawn(async move { remote.download(&drag.path, drag.dir, &i) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(done) => {
                        // The tree follows the disk on its own (`SPEC-0059` v9.11 behaviour 31).
                        this.status = Some(transferred(false, &done));
                    }
                    Err(e) => this.status = Some(crate::crate_words::said(&e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Counts what `path` holds and asks before deleting it (`SPEC-0253` behaviour 3).
    pub fn remote_ask_delete(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let p = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { remote.count_entries(&p) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.remote_view {
                    v.update(cx, |v, cx| match result {
                        Ok(n) => v.ask_delete(path, n, cx),
                        Err(e) => v.show_error(e.to_string(), cx),
                    });
                }
            });
        })
        .detach();
    }

    /// Deletes `path` on the connected host after the question (`SPEC-0253` behaviour 3).
    pub fn remote_delete(&mut self, path: String, recursive: bool, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let p = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { remote.delete(&p, recursive) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.remote_changed(&path, result, HostChange::Deleted, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Calls `tool` of the running backend in the background.
    pub(super) fn remote_backend_task(
        &self,
        tool: &'static str,
        arguments: serde_json::Value,
        cx: &mut Context<Self>,
    ) -> Option<(
        String,
        gpui::Task<Result<serde_json::Value, ferris_idea_remote::RemoteError>>,
    )> {
        let (folder, backend) = self.remote_backend.clone()?;
        let task = cx.background_executor().spawn(async move {
            let mut b = backend
                .lock()
                .map_err(|_| ferris_idea_remote::RemoteError::Failed(t!("remote-backend-busy")))?;
            b.call(tool, arguments)
        });
        Some((folder, task))
    }

    /// Finds symbols and files of the host's project by name through the backend
    /// (`SPEC-0158` behaviour 7).
    pub fn remote_symbols(&mut self, query: String, cx: &mut Context<Self>) {
        let Some((folder, task)) = self.remote_backend_task(
            "search_everywhere",
            serde_json::json!({"query": query, "categories": ["symbols", "files"], "limit": 50}),
            cx,
        ) else {
            return;
        };
        if let Some(v) = &self.remote_view {
            v.update(cx, |v, cx| {
                v.show_busy(t!("remote-finding", text = &query), cx)
            });
        }
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.remote_view {
                    match result {
                        Ok(found) => {
                            let mut hits: Vec<(String, usize, String)> = Vec::new();
                            for s in found["symbols"].as_array().into_iter().flatten() {
                                hits.push((
                                    ferris_idea_remote::join(
                                        &folder,
                                        s["path"].as_str().unwrap_or_default(),
                                    ),
                                    s["line"].as_u64().unwrap_or(0) as usize,
                                    format!(
                                        "{}  {}",
                                        s["name"].as_str().unwrap_or_default(),
                                        s["kind"].as_str().unwrap_or_default()
                                    ),
                                ));
                            }
                            for f in found["files"].as_array().into_iter().flatten() {
                                hits.push((
                                    ferris_idea_remote::join(
                                        &folder,
                                        f["path"].as_str().unwrap_or_default(),
                                    ),
                                    0,
                                    "file".into(),
                                ));
                            }
                            v.update(cx, |v, cx| v.show_hits(hits, cx));
                        }
                        Err(e) => v.update(cx, |v, cx| v.show_error(e.to_string(), cx)),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lets the backend's language server check host file `path` when it lies in the backend's
    /// folder (`SPEC-0158` behaviour 8); the status bar says what it found.
    pub(super) fn remote_check(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(folder) = self.remote_backend_folder().map(str::to_owned) else {
            return;
        };
        let Some(rel) = path
            .strip_prefix(&format!("{}/", folder.trim_end_matches('/')))
            .map(str::to_owned)
        else {
            return;
        };
        let Some((_, task)) =
            self.remote_backend_task("file_diagnostics", serde_json::json!({"path": rel}), cx)
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let name = rel.rsplit('/').next().unwrap_or(&rel).to_owned();
                match result {
                    Ok(found) => {
                        let list: Vec<(String, usize, String)> = found
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|d| {
                                (
                                    path.clone(),
                                    d["start_line"].as_u64().unwrap_or(0) as usize,
                                    format!(
                                        "{} {}",
                                        d["severity"].as_str().unwrap_or_default(),
                                        d["message"].as_str().unwrap_or_default()
                                    ),
                                )
                            })
                            .collect();
                        this.status = Some(t!("remote-problems", n = list.len(), file = &name));
                        this.remote_problems = Some(list);
                    }
                    Err(e) => {
                        this.status = Some(t!(
                            "remote-check-failed",
                            file = &name,
                            why = crate::crate_words::said(&e.to_string())
                        ));
                        this.remote_problems = Some(Vec::new());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lists the run configurations of the host's project (`SPEC-0158` behaviour 9).
    pub fn remote_run_configs(&mut self, cx: &mut Context<Self>) {
        let Some((_, task)) =
            self.remote_backend_task("run_configurations", serde_json::json!({}), cx)
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = &this.remote_view {
                    match result {
                        Ok(found) => {
                            let configs: Vec<(String, String)> = found["configs"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .map(|c| {
                                    let command = c["command"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .filter_map(|a| a.as_str())
                                        .collect::<Vec<_>>()
                                        .join(" ");
                                    (c["name"].as_str().unwrap_or_default().to_owned(), command)
                                })
                                .collect();
                            if configs.is_empty() {
                                v.update(cx, |v, cx| v.show_error(t!("remote-no-configs"), cx));
                            } else {
                                v.update(cx, |v, cx| v.show_configs(configs, cx));
                            }
                        }
                        Err(e) => v.update(cx, |v, cx| v.show_error(e.to_string(), cx)),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs configuration `name` of the host's project with its before-launch chain in a new SSH
    /// terminal tab (`SPEC-0158` behaviour 9).
    pub fn remote_run_config(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(remote), Some((folder, backend))) =
            (self.remote.clone(), self.remote_backend.clone())
        else {
            return;
        };
        let task_name = name.clone();
        let task = cx.background_executor().spawn(async move {
            let mut b = backend
                .lock()
                .map_err(|_| "the backend is busy".to_owned())?;
            let configs = b
                .call("run_configurations", serde_json::json!({}))
                .map_err(|e| e.to_string())?;
            let plan = b
                .call(
                    "run_configuration",
                    serde_json::json!({"name": task_name, "dry_run": true}),
                )
                .map_err(|e| e.to_string())?;
            ferris_idea_remote::run_steps(&configs, &plan)
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let steps = task.await;
            let _ = cx.update_window(window_handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    match steps {
                        Ok(steps) => {
                            let script = ferris_idea_remote::run_script(&folder, &steps);
                            // ADR-0025: the one start point checks the client and every hop.
                            let command = match remote.script_command(&script) {
                                Ok(c) => c,
                                Err(e) => {
                                    this.status = Some(crate::crate_words::said(&e.to_string()));
                                    cx.notify();
                                    return;
                                }
                            };
                            let root = this.root.clone();
                            let view = cx.new(|cx| TerminalView::with_command(root, command, cx));
                            this.restore_terminals(window, cx);
                            // The tab is named after the configuration (behaviour 9).
                            this.add_terminal_tab(Some(view), Some(name.clone()), window, cx);
                            this.show_terminal = true;
                            this.status = Some(t!(
                                "remote-running",
                                name = &name,
                                host = &remote.target.host
                            ));
                        }
                        Err(e) => {
                            if let Some(v) = &this.remote_view {
                                v.update(cx, |v, cx| v.show_error(e, cx));
                            }
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    /// The host file behind a local copy, if `path` is one.
    pub fn remote_file_of(&self, path: &Path) -> Option<(String, String)> {
        let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.remote_files
            .get(&key)
            .map(|f| (f.remote.target.host.clone(), f.path.clone()))
    }

    /// Sends a saved local copy back to its host (behaviour 4). When the host's file changed
    /// since the base was read, nothing is sent: the host's version is read and the window asks
    /// what to do (`SPEC-0121` v7 behaviour 4a) — a save alone never overwrites it.
    pub(crate) fn upload_remote(&mut self, path: &Path, cx: &mut Context<Self>) {
        let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let Some(opened) = self.remote_files.get(&key).cloned() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&key) else {
            return;
        };
        let label = format!("{}:{}", opened.remote.target.host, opened.path);
        self.status = Some(t!("remote-uploading", file = &label));
        let task = cx.background_executor().spawn(async move {
            let expected = (opened.stamp != "absent").then_some(opened.stamp.as_str());
            match opened.remote.write(&opened.path, &bytes, expected) {
                Ok(stamp) => Ok(Ok((stamp, bytes))),
                Err(ferris_idea_remote::RemoteError::Changed { host, .. }) => {
                    // The host's version, for the question and a merge.
                    if host == "absent" {
                        return Ok(Err((None, host)));
                    }
                    let now = opened.remote.read(&opened.path)?;
                    Ok(Err((Some(now.bytes), now.stamp)))
                }
                Err(e) => Err(e),
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let entry = this.remote_files.get_mut(&key);
                match (result, entry) {
                    (Ok(Ok((stamp, bytes))), Some(e)) => {
                        e.stamp = stamp;
                        e.base = bytes;
                        e.host = None;
                        let path = e.path.clone();
                        this.status = Some(t!("remote-uploaded", file = &label));
                        this.remote_check(path, cx);
                    }
                    (Ok(Err(host)), Some(e)) => {
                        e.host = Some(host);
                        this.set_answer(
                            StatusAnswer::failure(t!("remote-upload-changed", file = &label)),
                            cx,
                        );
                        this.ask_remote_conflict(&key, cx);
                    }
                    (Err(err), _) => {
                        let why = t!(
                            "remote-upload-failed",
                            why = crate::crate_words::said(&err.to_string())
                        );
                        this.set_answer(StatusAnswer::failure(why), cx);
                    }
                    (Ok(_), None) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens a terminal tab with an SSH login in the folder shown (`Remote.OpenTerminal`,
    /// behaviour 6).
    pub fn remote_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(remote) = self.remote.clone() else {
            self.status = Some(t!("remote-connect-first"));
            cx.notify();
            return;
        };
        // ADR-0025: the terminal's `ssh` comes from the one start point; a local client without a
        // post-quantum key exchange or a refused hop is reported here instead of inside the
        // terminal.
        let command = match remote.shell_command(self.remote_dir.as_deref()) {
            Ok(c) => c,
            Err(e) => {
                self.status = Some(crate::crate_words::said(&e.to_string()));
                cx.notify();
                return;
            }
        };
        let root = self.root.clone();
        let view = cx.new(|cx| TerminalView::with_command(root, command, cx));
        self.restore_terminals(window, cx);
        self.add_terminal_tab(Some(view), None, window, cx);
        self.show_terminal = true;
        self.focus_terminal(window, cx);
        cx.notify();
    }
}
