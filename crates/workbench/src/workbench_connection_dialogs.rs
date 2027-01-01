//! Git stashes and the database connection dialogs in the workbench. Moved out of `workbench_view.rs`
//! without a change (ROADMAP M8.8).

use super::*;
use crate::said::Said;
use ferris_idea_i18n::{protected, t};

impl WorkbenchView {
    /// Runs a stash, cherry-pick or rebase in the background, then reports it in the status bar,
    /// refreshes the branch and lets open editors pick up the new file contents (SPEC-0106).
    pub fn git_operation(
        &mut self,
        label: crate::git_ops_model::GitOp,
        op: impl FnOnce(&Repo) -> Result<ferris_idea_vcs::OpOutcome, ferris_idea_vcs::GitError>
        + Send
        + 'static,
        cx: &mut Context<Self>,
    ) {
        self.git_operation_then(label, op, |_, _| {}, cx);
    }

    /// As [`Self::git_operation`], then `then` with the outcome when the operation ran.
    pub fn git_operation_then(
        &mut self,
        label: crate::git_ops_model::GitOp,
        op: impl FnOnce(&Repo) -> Result<ferris_idea_vcs::OpOutcome, ferris_idea_vcs::GitError>
        + Send
        + 'static,
        then: impl FnOnce(&mut Self, &ferris_idea_vcs::OpOutcome) + 'static,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        self.status = Some(label.running());
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { Repo::discover(&root).and_then(|r| op(&r)) });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                let text = crate::git_ops_model::report(&label, &done);
                if crate::git_ops_model::failed(&done) {
                    this.say_failure(text);
                } else {
                    this.status = Some(text);
                }
                this.open_conflicts_next = matches!(&done, Ok(o) if !o.conflicts.is_empty());
                this.close_merge_next = this.merge.is_some() && !this.open_conflicts_next;
                this.refresh_branch();
                if let Ok(o) = &done {
                    then(this, o);
                }
                this.reload_git_log(cx);
                for editor in this.editors.values() {
                    editor.update(cx, |e, cx| e.check_disk(cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the stash popup (SPEC-0106 behaviour 7).
    pub fn open_stashes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            self.remote_open_stashes(window, cx);
            return;
        }
        let listed = Repo::discover(&self.root).and_then(|r| r.stashes());
        let stashes = match listed {
            Ok(s) => s,
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        self.show_stashes(stashes, window, cx);
    }

    /// The stash popup on `stashes` (of this machine or the host).
    pub(super) fn show_stashes(
        &mut self,
        stashes: Vec<ferris_idea_vcs::Stash>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| crate::StashView::new(stashes, cx));
        self._stash_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::StashEvent, window, cx| {
                this.stashes = None;
                if this.files_elsewhere() {
                    if !this.remote_stash_event(event.clone(), window, cx) {
                        this.focus_active(window, cx);
                    }
                    cx.notify();
                    return;
                }
                match event.clone() {
                    crate::StashEvent::Push(untracked) => this.git_operation(
                        crate::git_ops_model::GitOp::new("stash"),
                        move |r| r.stash_push(None, untracked),
                        cx,
                    ),
                    crate::StashEvent::Apply(i, pop) => this.git_operation(
                        crate::git_ops_model::GitOp::new(if pop {
                            "stash-pop"
                        } else {
                            "stash-apply"
                        }),
                        move |r| r.stash_apply(i, pop),
                        cx,
                    ),
                    crate::StashEvent::Drop(i) => this.git_operation(
                        crate::git_ops_model::GitOp::new("stash-drop"),
                        move |r| r.stash_drop(i),
                        cx,
                    ),
                    crate::StashEvent::Show(i) => {
                        this.show_stash_diff(i, window, cx);
                        cx.notify();
                        return;
                    }
                    crate::StashEvent::Close => {}
                }
                this.focus_active(window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.stashes = Some(view);
        cx.notify();
    }

    /// Shows the changes of stash `index` side by side, file after file (`SPEC-0145`).
    pub fn show_stash_diff(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let files = Repo::discover(&self.root).and_then(|r| {
            let message = r
                .stashes()?
                .get(index)
                .map(|s| s.message.clone())
                .unwrap_or_default();
            Ok((message, r.stash_files(index)?))
        });
        let (message, files) = match files {
            Ok(f) => f,
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        self.present_stash_diff(index, &message, &files, window, cx);
    }

    /// The diff of a stash over the editor area (also from the host).
    pub(super) fn present_stash_diff(
        &mut self,
        index: usize,
        message: &str,
        files: &[ferris_idea_vcs::StashFile],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = ferris_idea_i18n::t!(
            "diff-stash-title",
            n = files.len(),
            stash = format!("stash@{{{index}}}"),
            message = message
        );
        let rows = crate::vcs_ops_model::stash_diff_rows(files);
        let view = cx.new(|cx| {
            DiffView::new(title, rows, cx).with_sides(
                &ferris_idea_i18n::t!("diff-stash-base"),
                &ferris_idea_i18n::t!("diff-stash"),
            )
        });
        self._diff_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &DiffEvent, window, cx| match event {
                DiffEvent::Unified(u) => this.diff_unified = *u,
                DiffEvent::Revert(_) | DiffEvent::Stepped { .. } => {}
                DiffEvent::Close => {
                    this.diff = None;
                    this.focus_active(window, cx);
                    cx.notify();
                }
            },
        ));
        let unified = self.diff_unified;
        view.update(cx, |v, _| v.set_unified(unified));
        self.diff_file = None;
        self.diff_sides = None;
        self.diff_asked = None;
        window.focus(&view.read(cx).focus(), cx);
        self.diff = Some(view);
        cx.notify();
    }

    /// The stash popup, if it is open.
    pub fn stash_popup(&self) -> Option<Entity<crate::StashView>> {
        self.stashes.clone()
    }

    /// Opens the connection dialog for a new connection or for `profile` (SPEC-0108 behaviour 1).
    pub fn open_connection_dialog(
        &mut self,
        profile: Option<ferris_idea_database::ConnectionProfile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| crate::ConnectionDialog::new(profile.as_ref(), cx));
        self.show_connection_dialog(view, window, cx);
    }

    /// Opens the dialog for a first connection where something needs one; `why` stands in it
    /// (`SPEC-0089` v20 behaviour 32).
    pub(super) fn offer_connection(
        &mut self,
        why: impl Into<crate::said::Said>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_connection_dialog(None, window, cx);
        if let Some(dialog) = &self.connection_dialog {
            dialog.update(cx, |d, cx| d.set_note(why.into(), false, cx));
        }
    }

    /// Opens the connection dialog for a saved store (`SPEC-0310` v5 behaviour 10).
    pub fn open_store_dialog(
        &mut self,
        store: &ferris_idea_nosql::StoreProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The profile was read from its file, so its URL parses; a reason still beats a panic.
        let mut problem = None;
        let view = cx.new(|cx| {
            crate::ConnectionDialog::for_store(store, cx).unwrap_or_else(|e| {
                problem = Some(e.to_string());
                crate::ConnectionDialog::new(None, cx)
            })
        });
        match problem {
            None => self.show_connection_dialog(view, window, cx),
            Some(why) => {
                self.status = Some(why);
                cx.notify();
            }
        }
    }

    fn show_connection_dialog(
        &mut self,
        view: Entity<crate::ConnectionDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._connection_dialog_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, view, event: &crate::ConnectionDialogEvent, window, cx| match event {
                crate::ConnectionDialogEvent::Save {
                    id,
                    form,
                    password,
                    keyring,
                } => {
                    // SPEC-0108 v4 behaviour 12 (OBS-0026 L26): the keychain is written off the UI
                    // thread, so a system prompt for keychain access never blocks drawing; the
                    // window is redrawn when the answer is back.
                    let (root, id, form, password) = (
                        this.root.clone(),
                        id.clone(),
                        form.clone(),
                        password.clone(),
                    );
                    let pasted = view.read(cx).pasted().cloned();
                    // SPEC-0016 v7 behaviour 16: the status after saving repeats what a weaker
                    // mode does not check.
                    let weaker = view
                        .read(cx)
                        .ssl_warning()
                        .map(|w| crate::connection_words::ssl_warning(&w));
                    view.update(cx, |v, cx| {
                        v.set_note(Said::new(|| t!("conn-saving")), false, cx)
                    });
                    let keyring = keyring.clone();
                    let task = cx.background_executor().spawn(async move {
                        let secrets = ferris_idea_database::SystemStore::asking(keyring);
                        // A non-relational store becomes a store profile (SPEC-0310 behaviour 6).
                        match ferris_idea_nosql::dialog_store(
                            &root,
                            id.as_deref(),
                            &form,
                            pasted.as_ref(),
                        ) {
                            Some(store) => store
                                .and_then(|p| {
                                    ferris_idea_nosql::save_store(
                                        &root,
                                        p,
                                        id.as_deref(),
                                        password.as_deref(),
                                        &secrets,
                                    )
                                })
                                .map_err(|e| e.to_string()),
                            None => ferris_idea_database::save_connection(
                                &root,
                                id.as_deref(),
                                &form,
                                password.as_deref(),
                                &secrets,
                            ),
                        }
                    });
                    let view = view.clone();
                    cx.spawn_in(window, async move |this, cx| {
                        let saved = task.await;
                        let _ = this.update_in(cx, |this, window, cx| {
                            match saved {
                                Ok(name) => {
                                    this.connection_dialog = None;
                                    let said = match &weaker {
                                        Some(w) => protected!(
                                            "conn-asks-saved-weaker",
                                            name = &name,
                                            warning = w
                                        )
                                        .into(),
                                        None => t!("conn-saved", name = &name),
                                    };
                                    this.set_answer(StatusAnswer::outcome(said), cx);
                                    if let Some(db) = &this.database {
                                        db.update(cx, |d, cx| d.reload_keeping(cx));
                                    }
                                    // The saved connection has the cursor (SPEC-0108 v16).
                                    let shown = this.database.clone().filter(|db| {
                                        db.update(cx, |d, cx| d.select_connection(&name, cx))
                                    });
                                    match shown {
                                        Some(db) => window.focus(&db.read(cx).focus(), cx),
                                        None => this.focus_active(window, cx),
                                    }
                                }
                                Err(e) => view.update(cx, |v, cx| v.set_note(e, true, cx)),
                            }
                            window.refresh();
                            cx.notify();
                        });
                    })
                    .detach();
                }
                crate::ConnectionDialogEvent::Test {
                    id,
                    form,
                    password,
                    keyring,
                } => {
                    // A system with a connector plugin connects through it (SPEC-0314).
                    if this.test_through_plugin(
                        view.clone(),
                        id.clone(),
                        form,
                        password.clone(),
                        keyring.clone(),
                        window,
                        cx,
                    ) {
                        return;
                    }
                    let (root, id, form, password) = (
                        this.root.clone(),
                        id.clone(),
                        form.clone(),
                        password.clone(),
                    );
                    let pasted = view.read(cx).pasted().cloned();
                    let view = view.clone();
                    let keyring = keyring.clone();
                    let task = cx.background_executor().spawn(async move {
                        let secrets = ferris_idea_database::SystemStore::asking(keyring);
                        match ferris_idea_nosql::dialog_store(
                            &root,
                            id.as_deref(),
                            &form,
                            pasted.as_ref(),
                        ) {
                            Some(Ok(store)) => ferris_idea_nosql::test_store_form(
                                &root,
                                id.as_deref(),
                                &store,
                                password.as_deref(),
                                &secrets,
                            )
                            .map(|note| (Said::from(note), Vec::new())),
                            Some(Err(e)) => Err(e.to_string()),
                            // SPEC-0108 v3: the summary plus version, driver, round trip, TLS.
                            None => ferris_idea_database::test_form(
                                &root,
                                id.as_deref(),
                                &form,
                                password.as_deref(),
                                &secrets,
                            )
                            .map(crate::connection_words::tested),
                        }
                    });
                    cx.spawn(async move |_, cx| {
                        let result = task.await;
                        view.update(cx, |v, cx| match result {
                            Ok((note, details)) => v.set_test_result(note, details, cx),
                            Err(e) => v.set_note(e, true, cx),
                        });
                    })
                    .detach();
                }
                // SPEC-0108 v13 behaviour 23: the user's click creates the file, anywhere the
                // user can write; never over an existing one.
                crate::ConnectionDialogEvent::CreateFile { form } => {
                    let (root, form) = (this.root.clone(), form.clone());
                    let view = view.clone();
                    let task = cx.background_executor().spawn(async move {
                        ferris_idea_database::create_database_file(
                            &root,
                            &form,
                            ferris_idea_database::FileScope::Anywhere,
                        )
                    });
                    cx.spawn(async move |_, cx| {
                        let result = task.await;
                        view.update(cx, |v, cx| match result {
                            Ok(file) => v.set_note(created_note(&file), false, cx),
                            Err(e) => v.set_note(e, true, cx),
                        });
                    })
                    .detach();
                }
                crate::ConnectionDialogEvent::Report { id, form, error } => {
                    let profile = form
                        .to_profile(id.as_deref().unwrap_or("new"), None, None)
                        .ok();
                    let catalogue = ferris_idea_database::catalogue();
                    if let Some(connector) =
                        catalogue.for_profile(form.dialect, form.system.as_deref())
                    {
                        let step = if error.is_some() {
                            ferris_idea_database::report::ReportStep::Connect
                        } else {
                            ferris_idea_database::report::ReportStep::Other
                        };
                        this.open_report_dialog(
                            connector.clone(),
                            profile,
                            step,
                            error.clone().unwrap_or_default(),
                            None,
                            window,
                            cx,
                        );
                    }
                }
                crate::ConnectionDialogEvent::Close => {
                    view.update(cx, |v, _| v.withdraw_keyring());
                    this.connection_dialog = None;
                    // Back into the Database window while it is shown.
                    match this.database_view() {
                        Some(db) => window.focus(&db.read(cx).entry_focus(), cx),
                        None => this.focus_active(window, cx),
                    }
                    cx.notify();
                }
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        if let Some(before) = self.connection_dialog.replace(view) {
            before.update(cx, |v, _| v.withdraw_keyring());
        }
        cx.notify();
    }

    /// The connection dialog, if it is open.
    pub fn connection_dialog(&self) -> Option<Entity<crate::ConnectionDialog>> {
        self.connection_dialog.clone()
    }

    /// The warning before a connector plugin first connects, if it is open (`SPEC-0314`).
    pub fn plugin_network_dialog(&self) -> Option<Entity<crate::PluginNetworkDialog>> {
        self.plugin_network_dialog.clone()
    }

    /// Test Connection for a system whose connector plugin speaks the protocol (`SPEC-0314`
    /// behaviour 7): without the user's grant for this plugin, host and port the warning comes
    /// first. False when the form's system has no plugin.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn test_through_plugin(
        &mut self,
        dialog: Entity<crate::ConnectionDialog>,
        id: Option<String>,
        form: &ferris_idea_database::ConnectionForm,
        password: Option<String>,
        keyring: ferris_idea_database::KeyringPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let catalogue = ferris_idea_database::catalogue();
        let Some(connector) = form.system.as_deref().and_then(|s| catalogue.get(s)) else {
            return false;
        };
        let Some(module) = connector.plugin_module().map(str::to_owned) else {
            return false;
        };
        let port = form
            .port
            .trim()
            .parse::<u16>()
            .ok()
            .or(connector.connection.default_port)
            .unwrap_or_default();
        let host = match form.host.trim() {
            "" => "localhost",
            h => h,
        };
        let target = ferris_idea_plugins::Target::new(host, port);
        let Some(dir) = self.plugins_dir.clone() else {
            dialog.update(cx, |v, cx| {
                v.set_note(Said::new(|| t!("conn-no-plugins")), true, cx)
            });
            return true;
        };
        let non_empty = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
        let pending = PendingPluginTest {
            dialog: dialog.clone(),
            id,
            keyring,
            // The form's SSL mode and CA file go with the grant (`SPEC-0314` v2 behaviour 10).
            request: ferris_idea_plugins::ConnectorRequest {
                op: "test".into(),
                host: target.host.clone(),
                port,
                database: non_empty(&form.database),
                user: non_empty(&form.user),
                password,
                ssl: plugin_ssl(form.ssl),
                plain: false,
                ca_file: form
                    .extras
                    .tls
                    .ca_file
                    .as_deref()
                    .map(ferris_idea_database::expand_home),
            },
            dir,
            module,
            target,
            connector: connector.name.clone(),
            status: connector.status_name(),
        };
        self.continue_plugin_test(pending, window, cx);
        true
    }

    /// Runs the held-back test if the grant is there, else shows the warning.
    pub(super) fn continue_plugin_test(
        &mut self,
        pending: PendingPluginTest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_plugins::Readiness;
        match ferris_idea_plugins::readiness(
            &pending.dir,
            &pending.module,
            &pending.connector,
            pending.status,
            &pending.target,
            ferris_idea_plugins::Holder::User,
            false,
        ) {
            Readiness::Missing(e) | Readiness::NotPermitted(e, _) => {
                pending.dialog.update(cx, |v, cx| v.set_note(e, true, cx));
            }
            Readiness::NeedsGrant(warning) => {
                let view = cx.new(|cx| crate::PluginNetworkDialog::new(warning, cx));
                self._plugin_network_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &crate::PluginNetworkDialogEvent, window, cx| {
                        this.plugin_network_dialog = None;
                        let Some(pending) = this.plugin_network_pending.take() else {
                            return;
                        };
                        window.focus(&pending.dialog.read(cx).focus(cx), cx);
                        match event {
                            crate::PluginNetworkDialogEvent::Allow => {
                                match ferris_idea_plugins::grant_network(
                                    &pending.dir,
                                    &pending.module,
                                    &pending.target,
                                    ferris_idea_plugins::Holder::User,
                                ) {
                                    Ok(_) => this.continue_plugin_test(pending, window, cx),
                                    Err(e) => pending
                                        .dialog
                                        .update(cx, |v, cx| v.set_note(e.to_string(), true, cx)),
                                }
                            }
                            crate::PluginNetworkDialogEvent::Cancel => {
                                let name = ferris_idea_plugins::Plugin::load(
                                    &pending.dir.join(format!("{}.wasm", pending.module)),
                                )
                                .map_or_else(|_| pending.module.clone(), |p| p.manifest.name);
                                pending.dialog.update(cx, |v, cx| {
                                    v.set_note(
                                        Said::new(move || t!("conn-plugin-refused", name = &name)),
                                        true,
                                        cx,
                                    )
                                });
                            }
                        }
                        cx.notify();
                    },
                ));
                window.focus(&view.read(cx).focus(), cx);
                self.plugin_network_dialog = Some(view);
                self.plugin_network_pending = Some(pending);
            }
            Readiness::Ready(plugin, access, _) => {
                let PendingPluginTest {
                    dialog,
                    id,
                    keyring,
                    mut request,
                    ..
                } = pending;
                let root = self.root.clone();
                let task =
                    cx.background_executor().spawn(async move {
                        if request.password.is_none() {
                            // The stored password of a saved connection, read off the UI thread.
                            request.password =
                                id.as_deref()
                                    .and_then(|id| {
                                        ferris_idea_database::load_profiles(&root)
                                            .ok()?
                                            .into_iter()
                                            .find(|p| p.id == id)
                                    })
                                    .and_then(|p| match ferris_idea_database::resolve_credentials(
                                        &p,
                                        &ferris_idea_database::SystemStore::asking(keyring),
                                    ) {
                                        Ok(ferris_idea_database::Credentials::Available(s)) => {
                                            Some(s.expose().to_owned())
                                        }
                                        _ => None,
                                    });
                        }
                        plugin.run_connector(&request, access)
                    });
                cx.spawn(async move |_, cx| {
                    let result = task.await;
                    dialog.update(cx, |v, cx| match result {
                        Ok(a) if a.ok => v.set_note(
                            a.note.map_or_else(
                                || Said::new(|| t!("conn-plugin-connected")),
                                Said::from,
                            ),
                            false,
                            cx,
                        ),
                        Ok(a) => v.set_note(
                            a.error
                                .map_or_else(|| Said::new(|| t!("conn-plugin-failed")), Said::from),
                            true,
                            cx,
                        ),
                        Err(e) => v.set_note(e.to_string(), true, cx),
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// Opens "Report a problem with this database" (`SPEC-0301`) above everything else; the
    /// destination comes from the setting `database.report_url`.
    #[allow(clippy::too_many_arguments)]
    pub fn open_report_dialog(
        &mut self,
        connector: ferris_idea_database::Connector,
        profile: Option<ferris_idea_database::ConnectionProfile>,
        step: ferris_idea_database::report::ReportStep,
        error: String,
        statement: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let setting = crate::appearance::ide_settings(cx).database.report_url;
        let view = cx.new(|cx| {
            crate::ReportDialog::new(connector, profile, step, error, statement, setting, cx)
        });
        self._report_dialog_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::ReportDialogEvent, window, cx| match event {
                crate::ReportDialogEvent::Close => {
                    this.report_dialog = None;
                    match &this.connection_dialog {
                        Some(d) => window.focus(&d.read(cx).focus(cx), cx),
                        None => this.focus_active(window, cx),
                    }
                    cx.notify();
                }
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.report_dialog = Some(view);
        cx.notify();
    }

    /// The problem report dialog, if it is open.
    pub fn report_dialog(&self) -> Option<Entity<crate::ReportDialog>> {
        self.report_dialog.clone()
    }

    /// `Database.ExportConnection` (`SPEC-0302` behaviour 5): the connection selected in the Database
    /// tool window as a `.idcsources` file without secrets, its user or imported system's
    /// definition next to it.
    pub(super) fn export_connection(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self
            .database
            .as_ref()
            .and_then(|d| d.read(cx).selected_profile())
        else {
            self.set_answer(StatusAnswer::outcome(t!("conn-select-first")), cx);
            return;
        };
        let dir = std::env::var_os("HOME")
            .map(|h| std::path::PathBuf::from(h).join("Downloads"))
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| self.root.clone());
        let name = ferris_idea_database::connector_share::export_profile_file_name(&profile);
        let chosen = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = chosen.await {
                let _ = this.update(cx, |this, cx| {
                    this.status = Some(write_connection_export(&profile, &path));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// `Database.ReportProblem`: a report about the connection selected in the Database tool window
    /// (`SPEC-0301` behaviour 1).
    pub(super) fn report_database_problem(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self
            .database
            .as_ref()
            .and_then(|d| d.read(cx).selected_profile());
        let Some(profile) = selected else {
            self.set_answer(StatusAnswer::outcome(t!("conn-select-first")), cx);
            return;
        };
        let catalogue = ferris_idea_database::catalogue();
        let Some(connector) = catalogue
            .for_profile(profile.dialect, profile.system.as_deref())
            .cloned()
        else {
            let system = profile.system.clone().unwrap_or_default();
            let said = t!("conn-unknown-system", system = system);
            self.set_answer(StatusAnswer::failure(said), cx);
            return;
        };
        self.open_report_dialog(
            connector,
            Some(profile),
            ferris_idea_database::report::ReportStep::Other,
            String::new(),
            None,
            window,
            cx,
        );
    }

    /// Removes the connection `id` and its keychain password (SPEC-0108 behaviour 5); the keychain
    /// is touched off the UI thread (v4 behaviour 12).
    pub(super) fn remove_connection(&mut self, id: &str, cx: &mut Context<Self>) {
        let (root, id) = (self.root.clone(), id.to_owned());
        let task = cx.background_executor().spawn(async move {
            let secrets = ferris_idea_database::SystemStore;
            // Ids are unique over connections and stores (SPEC-0310 behaviour 1).
            let stores = ferris_idea_nosql::load_stores(&root).unwrap_or_default();
            if stores.iter().any(|s| s.id == id) {
                return ferris_idea_nosql::remove_store(&root, &id, &secrets)
                    .map_err(|e| e.to_string());
            }
            ferris_idea_database::remove_connection(&root, &id, &secrets)
        });
        cx.spawn(async move |this, cx| {
            let removed = task.await;
            let _ = this.update(cx, |this, cx| this.connection_removed(removed, cx));
        })
        .detach();
    }

    /// Shows the outcome of removing a connection and reads the tree again.
    pub(super) fn connection_removed(
        &mut self,
        removed: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let answer = match removed {
            Ok(name) => StatusAnswer::outcome(t!("conn-removed", name = name)),
            Err(e) => StatusAnswer::failure(e),
        };
        self.set_answer(answer, cx);
        if let Some(db) = &self.database {
            db.update(cx, |d, cx| d.reload_keeping(cx));
        }
        cx.notify();
    }
}

/// What the dialog says after Create File, with the path as people write it (`SPEC-0207`).
fn created_note(file: &std::path::Path) -> Said {
    let path = ferris_idea_core::verbatim::shown(file).to_string();
    Said::new(move || t!("conn-created-file", path = &path))
}

#[cfg(test)]
mod tests {
    #[test]
    fn create_file_names_the_path_without_the_verbatim_prefix() {
        let note = |file: &str| super::created_note(std::path::Path::new(file)).text();
        assert_eq!(
            note(r"\\?\C:\work\neu.sqlite"),
            r"Created C:\work\neu.sqlite"
        );
        assert_eq!(note("/work/neu.sqlite"), "Created /work/neu.sqlite");
    }
}
