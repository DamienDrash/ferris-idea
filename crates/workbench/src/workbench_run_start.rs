//! Starting and stopping runs in the workbench: run configurations, blockers, plugin runs and the run
//! context. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::{protected, t};

impl WorkbenchView {
    /// Reads `.ferris-idea/run.toml` again; the selection stays if the configuration still exists,
    /// else the first one is selected (SPEC-0087 behaviour 1).
    pub(super) fn reload_run_configs(&mut self) {
        // The configurations of a project on another machine are the host's (SPEC-0318 v2
        // detail 3); a `local://` window reads this machine's files (SPEC-0317 v15.3 detail 6).
        if self.files_elsewhere() {
            self.remote_take_run_configs(true);
            return;
        }
        (self.run_configs, self.run_detected) = all_run_configs(&self.root);
        // The Before Run tasks of the build tools window go first (SPEC-0100 v3 behaviour 18);
        // the window's own temporary task runs below do not get them.
        let mut configs = std::mem::take(&mut self.run_configs.configs);
        self.add_before_run_tasks(&mut configs);
        self.run_configs.configs = configs;
        for t in &self.run_temporary {
            if !self.run_configs.configs.iter().any(|c| c.name == t.name) {
                self.run_configs.configs.push(t.clone());
            }
        }
        // Then what plugins suggest, for those the user granted it (SPEC-0276 behaviour 4).
        let active = self.active_path().and_then(|p| {
            p.strip_prefix(&self.root)
                .ok()
                .map(|r| r.to_string_lossy().replace('\\', "/"))
        });
        let types = ferris_idea_plugins::run_types(
            &self.plugins,
            self.plugins_dir.as_deref(),
            &self.root,
            active,
        );
        let allowances = self
            .plugin_run_file
            .as_deref()
            .map(|f| ferris_idea_plugins::load_allowances(f, &self.root))
            .unwrap_or_default();
        self.run_plugin.clear();
        for (t, entry) in types
            .iter()
            .flat_map(|t| t.commands.iter().map(move |c| (t, c)))
            .zip(crate::plugin_run_model::entries(&types, &allowances))
        {
            let (t, command) = t;
            if !self
                .run_configs
                .configs
                .iter()
                .any(|c| c.name == entry.config_name)
            {
                self.run_configs.configs.push(t.run_config(command));
                self.run_plugin.push(entry);
            }
        }
        let keep = self
            .run_selected
            .as_ref()
            .is_some_and(|n| self.run_configs.configs.iter().any(|c| &c.name == n));
        // "Current File" chosen in the run widget stays chosen (SPEC-0087 v6 behaviour 9).
        if self.run_current_file {
            self.run_selected = None;
        } else if !keep {
            self.run_selected = self.run_configs.configs.first().map(|c| c.name.clone());
        }
    }

    /// Why nothing can run, if so (behaviour 1).
    pub(super) fn run_problem(&self) -> Option<String> {
        if let Some(p) = self.run_configs.problems.first() {
            return Some(t!("run-config-problem", why = p.to_string()));
        }
        if self.run_configs.configs.is_empty() {
            return Some(t!("run-config-none-yet", file = ferris_idea_core::RUN_FILE));
        }
        None
    }

    pub(super) fn ensure_run_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<RunView> {
        if let Some(v) = &self.run_view {
            return v.clone();
        }
        let root = self.root.clone();
        let view = cx.new(|cx| RunView::new(&root, cx));
        self._run_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &RunViewEvent, window, cx| match event {
                RunViewEvent::Hide => {
                    this.show_run = false;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                RunViewEvent::ContextMenu(at) => {
                    this.open_context_menu(MenuPlace::Run, None, *at, cx)
                }
                // SPEC-0087 v6 behaviour 12: Rerun stops a run that still goes first.
                RunViewEvent::Rerun(name) => {
                    this.reload_run_configs();
                    if this.run_configs.configs.iter().any(|c| &c.name == name) {
                        this.run_selected = Some(name.clone());
                        this.run_current_file = false;
                        // The tab's own run is the one to stop: no question, no further
                        // instance (SPEC-0047 v3 behaviour 10).
                        let title = this
                            .run_view
                            .as_ref()
                            .and_then(|v| v.read(cx).selected_title())
                            .unwrap_or_else(|| name.clone());
                        this.start_run_in(name, RunStart::InTab(title), window, cx);
                    } else {
                        this.answer_cannot_start(name, &t!("run-config-gone"), cx);
                    }
                }
                RunViewEvent::OpenConfiguration(name) => {
                    this.open_run_config_editor(Some(name.clone()), window, cx)
                }
                // SPEC-0088 v5 behaviour 12: a test's source, the editor focused.
                RunViewEvent::OpenSource(path, line) => {
                    this.open_at_line(path, *line, window, cx);
                    this.focus_active(window, cx);
                }
                RunViewEvent::TestsFinished(report) => this.take_test_results(report.clone(), cx),
                RunViewEvent::Offer(action) => {
                    this.menu_action(action, window, cx);
                }
                RunViewEvent::Failed(text) => {
                    this.set_answer(StatusAnswer::failure(text.clone()), cx);
                }
                RunViewEvent::Status(text) => {
                    this.status = Some(text.clone());
                    cx.notify();
                }
                // SPEC-0088 v3 behaviour 7: only the tests that failed run again.
                RunViewEvent::RerunFailed(name, report) => {
                    this.reload_run_configs();
                    let config = this
                        .run_configs
                        .configs
                        .iter()
                        .find(|c| &c.name == name)
                        .cloned();
                    match config.map(|c| ferris_idea_core::rerun_failed(&c, report)) {
                        Some(Ok(again)) => this.run_temporary_config(again, window, cx),
                        Some(Err(why)) => {
                            this.answer_cannot_start(name, &why, cx);
                        }
                        None => {
                            this.answer_cannot_start(name, &t!("run-config-gone"), cx);
                        }
                    }
                }
            },
        ));
        self.run_view = Some(view.clone());
        view
    }

    /// Runs the selected configuration (`Run`, SPEC-0087 behaviour 3); the editor keeps the focus.
    pub fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.next_action();
        self.reload_run_configs();
        // First of all, and before any question (SPEC-0278 behaviour 5e).
        if self.refuses_here(cx) {
            match self.run_selected.clone() {
                Some(name) => {
                    self.refuse_run(&name, ferris_idea_core::trust::NOTHING_RUNS, window, cx);
                }
                None => self.refuse_held(crate::held_back::Held::Start, cx),
            }
            return;
        }
        if let Some(problem) = self.run_problem() {
            self.set_answer(StatusAnswer::failure(problem), cx);
            return;
        }
        let Some(name) = self.run_selected.clone() else {
            return;
        };
        // A command suggested by a plugin starts only after the user confirms it, unless they
        // always allow exactly this command here (SPEC-0276 behaviours 5 and 7).
        if let Some(entry) = self.plugin_run_entry(&name)
            && !entry.always_allowed
        {
            self.confirm_plugin_run(entry, window, cx);
            return;
        }
        self.start_run_named(&name, window, cx);
    }

    /// Writes the modified documents before something is started (SPEC-0087 v5 behaviour 3a): what
    /// runs reads the files, not the editors. False, with the reason in the status bar, when a
    /// document could not be saved; then nothing is started.
    pub(super) fn save_before_launch(&mut self, cx: &mut Context<Self>) -> bool {
        self.next_action();
        let folders = self.remote_folders();
        let mut left: Vec<String> = self
            .save_all_editors(cx)
            .iter()
            .map(|p| chrome::shown_path(p, None, folders.as_ref()))
            .collect();
        left.extend(self.remote_unsaved_names(cx));
        match crate::run_model::unsaved_refusal(&left) {
            Some(refusal) => {
                self.set_answer(self.with_decide(StatusAnswer::failure(refusal), cx), cx);
                false
            }
            None => true,
        }
    }

    /// Why configuration `name` cannot start here, if it cannot (`SPEC-0087` v6 behaviour 14).
    pub(super) fn run_blocker(&self, name: &str) -> Option<String> {
        let c = self.run_configs.configs.iter().find(|c| c.name == name)?;
        let problems: Vec<String> = if self.run_temporary.iter().any(|t| t.name == name)
            || self.run_detected.iter().any(|d| d == name)
        {
            Vec::new()
        } else {
            self.run_configs.problems.clone()
        };
        ferris_idea_core::start_blocker(&self.root, c, &problems)
    }

    /// Why each configuration cannot start, for the warning signs of the list (v6 behaviour 14).
    pub(super) fn run_blockers(&self) -> HashMap<String, String> {
        if self.files_elsewhere() {
            return HashMap::new();
        }
        self.run_configs
            .configs
            .iter()
            .filter_map(|c| self.run_blocker(&c.name).map(|why| (c.name.clone(), why)))
            .collect()
    }

    /// Answers that configuration `name` cannot start, and why.
    pub(super) fn answer_cannot_start(&mut self, name: &str, reason: &str, cx: &mut Context<Self>) {
        let why = crate::run_model::cannot_start(name, reason);
        self.answer_refused_start(why, cx);
    }

    /// Shows why configuration `name` cannot start: in the status bar and in its Run tab
    /// (`SPEC-0087` v6 behaviour 14, IMP-0394).
    pub(super) fn refuse_run(
        &mut self,
        name: &str,
        reason: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.answer_cannot_start(name, reason, cx);
        let view = self.ensure_run_view(window, cx);
        view.update(cx, |v, cx| v.refuse(name, reason, cx));
        self.show_run = true;
        cx.notify();
    }

    /// Starts configuration `name` in the Run tool window. While it runs already, a configuration
    /// that allows one instance asks first (Stop and Rerun, Cancel) and one that allows several
    /// starts a further instance in a tab of its own (`SPEC-0047` v3 behaviour 10).
    pub(super) fn start_run_named(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_run_in(name, RunStart::ByRule, window, cx);
    }

    /// Starts configuration `name` as `how` says.
    pub(super) fn start_run_in(
        &mut self,
        name: &str,
        how: RunStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The instance rule, for runs on this machine (a remote project's host keeps one run
        // per configuration).
        let mut how = how;
        if how == RunStart::ByRule && !self.files_elsewhere() {
            let running = self
                .run_view
                .as_ref()
                .map_or(0, |v| v.read(cx).running_instances(name));
            let rule = self
                .run_configs
                .configs
                .iter()
                .find(|c| c.name == name)
                .map(|c| ferris_idea_core::second_start(c, running));
            match rule {
                Some(ferris_idea_core::SecondStart::Ask) => {
                    let (message, detail, answers) = ferris_idea_core::second_start_question(name);
                    self.drawn_question = Some((
                        crate::dialogs::DrawnQuestion {
                            message,
                            detail,
                            buttons: answers.iter().map(|a| (*a).to_owned()).collect(),
                            default: 0,
                            cancel: Some(1),
                            keys: Default::default(),
                        },
                        DrawnFor::RerunRunning(name.to_owned()),
                    ));
                    self.show_run = true;
                    cx.notify();
                    return;
                }
                Some(ferris_idea_core::SecondStart::NewInstance) => how = RunStart::NewInstance,
                _ => {}
            }
        }
        if !self.files_elsewhere()
            && let Some(reason) = self.run_blocker(name)
        {
            self.refuse_run(name, &reason, window, cx);
            return;
        }
        if !self.save_before_launch(cx) {
            return;
        }
        if self.files_elsewhere() {
            self.remote_start_run(
                ferris_idea_remote::RunTarget::Name(name.to_owned()),
                window,
                cx,
            );
            return;
        }
        if self.starts_in_room() {
            self.start_run_in_room(name, how, window, cx);
            return;
        }
        let view = self.ensure_run_view(window, cx);
        let configs = self.run_configs.clone();
        let started = view.update(cx, |v, cx| match &how {
            RunStart::NewInstance => v.run_instance(&configs, name, cx).map(|_| ()),
            RunStart::InTab(title) => v.run_in_tab(&configs, name, title, cx),
            RunStart::ByRule | RunStart::Replace => v.run(&configs, name, cx),
        });
        if let Err(e) = started {
            view.update(cx, |v, cx| v.refuse(name, &e, cx));
            self.answer_cannot_start(name, &e, cx);
        } else if let Some(page) = configs
            .configs
            .iter()
            .find(|c| c.name == name)
            .and_then(|c| {
                // not-shown: the id of the action
                let key = crate::keymaps::label("Debug");
                crate::run_model::page_run_status(c, &key)
            })
        {
            // SPEC-0133 v2 behaviour 1 (hand test 60).
            self.set_answer(StatusAnswer::outcome(page), cx);
        }
        self.show_run = true;
        cx.notify();
    }

    /// The plugin suggestion behind run configuration `name`, if it is one (SPEC-0276).
    pub(super) fn plugin_run_entry(
        &self,
        name: &str,
    ) -> Option<crate::plugin_run_model::PluginRunEntry> {
        self.run_plugin
            .iter()
            .find(|e| e.config_name == name)
            .cloned()
    }

    /// Shows the confirmation for the plugin suggestion `entry` (SPEC-0276 behaviour 5).
    pub(super) fn confirm_plugin_run(
        &mut self,
        entry: crate::plugin_run_model::PluginRunEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        let dialog = cx.new(|cx| crate::PluginRunDialog::new(entry, &root, cx));
        self._plugin_run_dialog_events = Some(cx.subscribe_in(
            &dialog,
            window,
            |this, dialog, event: &crate::PluginRunDialogEvent, window, cx| {
                let crate::PluginRunDialogEvent::Chosen(choice) = *event;
                let entry = dialog.read(cx).entry().clone();
                this.plugin_run_dialog = None;
                this.focus_active(window, cx);
                this.plugin_run_chosen(&entry, choice, window, cx);
                cx.notify();
            },
        ));
        window.focus(&dialog.read(cx).focus(), cx);
        self.plugin_run_dialog = Some(dialog);
        cx.notify();
    }

    /// Carries out the choice of the confirmation (SPEC-0276 behaviours 5–7).
    pub(super) fn plugin_run_chosen(
        &mut self,
        entry: &crate::plugin_run_model::PluginRunEntry,
        choice: crate::plugin_run_model::ConfirmChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::plugin_run_model::ConfirmChoice;
        match choice {
            ConfirmChoice::Cancel => {
                let left = t!("git-run-not-started", name = &entry.config_name);
                self.set_answer(StatusAnswer::outcome(left), cx);
            }
            ConfirmChoice::RunOnce => self.start_run_named(&entry.config_name, window, cx),
            ConfirmChoice::AlwaysAllow => {
                let stored = match self.plugin_run_file.as_deref() {
                    Some(file) => ferris_idea_plugins::allow(file, &self.root, &entry.allowance),
                    None => Err(t!("git-run-no-settings")),
                };
                if let Some(e) = self
                    .run_plugin
                    .iter_mut()
                    .find(|e| e.config_name == entry.config_name)
                {
                    e.always_allowed = stored.is_ok();
                }
                self.start_run_named(&entry.config_name, window, cx);
                if let Err(e) = stored {
                    let said = protected!("git-run-not-kept", why = e.to_string());
                    self.say_failure(said.into());
                }
            }
        }
        cx.notify();
    }

    /// The confirmation before a plugin's command starts, if it is open (SPEC-0276).
    pub fn plugin_run_dialog(&self) -> Option<Entity<crate::PluginRunDialog>> {
        self.plugin_run_dialog.clone()
    }

    /// Forgets "always allow" of the plugin suggestion `name` in this workspace (SPEC-0276
    /// behaviour 8).
    pub(super) fn revoke_plugin_run(&mut self, name: &str) {
        let Some(entry) = self.plugin_run_entry(name) else {
            return;
        };
        let a = &entry.allowance;
        let result = match self.plugin_run_file.as_deref() {
            Some(file) => ferris_idea_plugins::revoke(
                file,
                &self.root,
                &a.plugin,
                Some(&a.kind),
                Some(&a.name),
            ),
            None => Ok(0),
        };
        match result {
            Ok(_) => self.status = Some(protected!("git-run-asks-again", name = name).into()),
            Err(e) => {
                let said = protected!("git-run-not-revoked", why = e.to_string());
                self.say_failure(said.into());
            }
        }
        for e in self.run_plugin.iter_mut().filter(|e| e.config_name == name) {
            e.always_allowed = false;
        }
    }

    /// Runs or debugs the file in the editor (`RunClass` ⌃⇧R, `DebugClass` ⌃⇧D; SPEC-0097
    /// behaviours 3–4): a configuration named after the class or file is made for the session,
    /// selected and started.
    pub(super) fn run_context(
        &mut self,
        debug: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.files_elsewhere() {
            return self.remote_run_context(debug, window, cx);
        }
        let Some(editor) = self.active_editor() else {
            return false;
        };
        let Some(path) = self.active_path() else {
            return false;
        };
        let Ok(rel) = path.strip_prefix(&self.root) else {
            return false;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let text = editor.read(cx).state.buffer.text();
        // Inside a test method only that method runs (SPEC-0122 behaviour 1).
        if !debug
            && let Some(lang) = ferris_idea_languages::jvm::Jvm::of(&rel)
            && let Some((line, _)) = self.caret_position(cx)
            && let Some(marker) =
                ferris_idea_languages::jvm::test_method_at(lang, &text, line.saturating_sub(1))
            && let Some(method) = marker.method.as_deref()
            && let Some(config) =
                ferris_idea_core::test_method_config(&self.project_model(), &rel, &text, method)
        {
            self.run_temporary_config(config, window, cx);
            return true;
        }
        let model = ferris_idea_core::Workspace::open(&self.root)
            .ok()
            .and_then(|w| w.files().ok())
            .map(|files| ferris_idea_core::read_project(&self.root, &files))
            .unwrap_or_default();
        // Inside a test or suite of Vitest or Jest only that one runs (SPEC-0045 v4 behaviour 12).
        if !debug
            && let Some((line, _)) = self.caret_position(cx)
            && let Some(marker) =
                ferris_idea_languages::js_tests::marker_at(&rel, &text, line.saturating_sub(1))
            && let Some(config) = ferris_idea_core::js_test_config(
                &model,
                &rel,
                &text,
                &marker.class,
                marker.kind == ferris_idea_languages::jvm::MarkerKind::TestClass,
            )
        {
            self.run_temporary_config(config, window, cx);
            return true;
        }
        // Inside a test of pytest, Go or Rust only that test runs; a pytest class runs its tests
        // (SPEC-0045 v5 behaviour 13, OBS-0034 R1).
        if !debug
            && let Some((line, _)) = self.caret_position(cx)
            && let Some(marker) =
                ferris_idea_languages::test_markers::marker_at(&rel, &text, line.saturating_sub(1))
            && let Some(config) = ferris_idea_core::single_test_config(
                &model,
                &rel,
                &text,
                &marker.class,
                marker.method.as_deref(),
            )
        {
            self.run_temporary_config(config, window, cx);
            return true;
        }
        // An HTML page opens in the browser; Debug opens it in Chrome (SPEC-0133 behaviour 3).
        let page = (rel.ends_with(".html") || rel.ends_with(".htm")).then(|| {
            ferris_idea_core::RunConfig {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                command: Vec::new(),
                cwd: std::path::Path::new(&rel)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .filter(|p| !p.is_empty()),
                env: Default::default(),
                kind: ferris_idea_core::RunKind::Run,
                report: None,
                report_file: None,
                before: Vec::new(),
                timeout: None,
                url: Some(format!("file://{}", path.display())),
                folder: None,
                allow_multiple: false,
                before_launch: Vec::new(),
                verbatim: false,
                http: None,
            }
        });
        let Some(config) =
            page.or_else(|| ferris_idea_core::context_config_in(&self.root, &model, &rel, &text))
        else {
            self.status = Some(t!("says-run-nothing"));
            cx.notify();
            return true;
        };
        if debug {
            let name = config.name.clone();
            self.push_temporary(config);
            self.run_selected = Some(name);
            self.run_current_file = false;
            self.debug_selected(window, cx);
        } else {
            self.run_temporary_config(config, window, cx);
        }
        true
    }

    /// Whether the active file offers something to run, as the editor's Run would find it
    /// (SPEC-0061 v17 behaviour 66): no editor or a file outside the project offers nothing, an
    /// HTML page opens in the browser; a remote project's host decides, so it counts as runnable.
    pub fn current_file_runnable(&self, cx: &gpui::App) -> bool {
        if self.files_elsewhere() {
            return true;
        }
        let (Some(editor), Some(path)) = (self.active_editor(), self.active_path()) else {
            return false;
        };
        let Ok(rel) = path.strip_prefix(&self.root) else {
            return false;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let revision = editor.read(cx).revision();
        let mut cache = self.run_file.borrow_mut();
        if let Some(f) = cache.as_ref()
            && f.path == path
            && f.revision == revision
        {
            return f.runnable;
        }
        let model = match cache.take() {
            Some(f) if f.path == path => f.model,
            _ => self.project_model(),
        };
        let text = editor.read(cx).state.buffer.text();
        let runnable = rel.ends_with(".html")
            || rel.ends_with(".htm")
            || ferris_idea_core::context_config_in(&self.root, &model, &rel, &text).is_some();
        *cache = Some(RunFile {
            path,
            revision,
            model,
            runnable,
        });
        runnable
    }

    /// Whether the toolbar's Run and Debug can act: a configuration is chosen, or "Current File"
    /// offers something to run (SPEC-0061 v17 behaviour 66).
    pub fn run_buttons_enabled(&self, cx: &gpui::App) -> bool {
        self.run_selected.is_some() || self.current_file_runnable(cx)
    }

    /// Stops the run shown in the Run tool window (`Stop`, behaviour 5).
    pub fn stop_run(&mut self, cx: &mut Context<Self>) {
        if let Some(v) = &self.run_view {
            v.update(cx, |v, cx| {
                v.stop_selected();
                cx.notify();
            });
        }
    }
}
