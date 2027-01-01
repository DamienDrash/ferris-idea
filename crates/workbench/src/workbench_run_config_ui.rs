//! The run chooser and the run configuration editor in the workbench. Moved out of
//! `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::{protected, t};

impl WorkbenchView {
    /// Opens the configuration chooser (`ChooseRunConfiguration`, behaviour 2).
    pub fn open_run_chooser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_run_chooser_as(false, window, cx);
    }

    /// Opens the configuration chooser; from the run widget (`select_only`) choosing only selects
    /// (D23).
    pub fn open_run_chooser_as(
        &mut self,
        select_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_run_chooser_with(select_only, false, window, cx);
    }

    /// Opens the configuration chooser: only selecting (`select_only`, the run widget's list), or
    /// with Enter debugging and ⇧ running (`debugging`, `ChooseDebugConfiguration`, `SPEC-0087`
    /// v8 behaviour 16).
    pub(super) fn open_run_chooser_with(
        &mut self,
        select_only: bool,
        debugging: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reload_run_configs();
        run_editor_trace(&format!(
            // not-shown: a line of the trace
            "open list: {} configurations, problem {:?}",
            self.run_configs.configs.len(),
            self.run_problem()
        ));
        if let Some(problem) = self.run_problem() {
            self.status = Some(problem);
            cx.notify();
            return;
        }
        let configs = self.run_configs.configs.clone();
        let current = self.run_selected.clone();
        let detected = self.run_detected.clone();
        let plugin = self.run_plugin.clone();
        let temporary: Vec<String> = self.run_temporary.iter().map(|c| c.name.clone()).collect();
        let pins = crate::run_list_model::load_pins(&self.root);
        let blockers = self.run_blockers();
        let chooser = cx.new(|cx| {
            let c = RunChooser::new(configs, detected, current.as_deref(), cx)
                .with_plugin_entries(plugin)
                .with_temporary(temporary)
                .with_pins(pins)
                .with_blockers(blockers);
            let c = if debugging { c.debugging() } else { c };
            if select_only { c.selecting() } else { c }
        });
        self._run_chooser_events = Some(cx.subscribe_in(
            &chooser,
            window,
            |this, chooser, event: &RunChooserEvent, window, cx| {
                if let RunChooserEvent::Revoke(name) = event {
                    // The chooser stays open (SPEC-0276 behaviour 8).
                    this.revoke_plugin_run(name);
                    chooser.update(cx, |c, cx| c.forget(name, cx));
                    cx.notify();
                    return;
                }
                if let RunChooserEvent::TogglePin(name) = event {
                    // The chooser stays open (SPEC-0087 v6 behaviour 10).
                    match crate::run_list_model::toggle_pin(&this.root, name) {
                        Ok(pins) => chooser.update(cx, |c, cx| c.set_pins(pins, cx)),
                        Err(e) => {
                            this.say_failure(t!("run-config-pin-not-kept", why = e.to_string()));
                        }
                    }
                    cx.notify();
                    return;
                }
                // not-shown: a line of the trace
                run_editor_trace(&format!("list event {}", event.label()));
                this.run_chooser = None;
                match event {
                    RunChooserEvent::Revoke(_) | RunChooserEvent::TogglePin(_) => {}
                    RunChooserEvent::Run(name) => {
                        this.run_selected = Some(name.clone());
                        this.run_current_file = false;
                        this.focus_active(window, cx);
                        this.run_selected(window, cx);
                    }
                    RunChooserEvent::Select(name) => {
                        this.run_selected = Some(name.clone());
                        this.run_current_file = false;
                        this.focus_active(window, cx);
                    }
                    RunChooserEvent::Debug(name) => {
                        this.run_selected = Some(name.clone());
                        this.run_current_file = false;
                        this.focus_active(window, cx);
                        this.debug_selected(window, cx);
                    }
                    RunChooserEvent::CurrentFile { debug, select_only } => {
                        this.focus_active(window, cx);
                        if *select_only {
                            this.run_selected = None;
                            this.run_current_file = true;
                        } else {
                            this.run_context(*debug, window, cx);
                        }
                    }
                    // Opened after this event is handled, outside the closing chooser's
                    // subscription, so the dialog and its focus do not depend on the chooser
                    // (window check of #485, D1).
                    RunChooserEvent::Edit(name) => {
                        let name = name.clone();
                        cx.defer_in(window, move |this, window, cx| {
                            this.open_run_config_editor(name, window, cx)
                        });
                    }
                    RunChooserEvent::Delete(name) => {
                        this.focus_active(window, cx);
                        this.ask_delete_run(name);
                    }
                    RunChooserEvent::SaveTemporary(name) => {
                        this.focus_active(window, cx);
                        this.save_temporary_run(name);
                    }
                    RunChooserEvent::CopyDetected(name) => {
                        this.focus_active(window, cx);
                        this.copy_detected_run(name);
                    }
                    RunChooserEvent::Close => this.focus_active(window, cx),
                }
                cx.notify();
            },
        ));
        window.focus(&chooser.read(cx).focus(), cx);
        self.run_chooser = Some(chooser);
        cx.notify();
    }

    /// Runs `config` as a configuration of this session, selected in the run widget (SPEC-0097
    /// behaviour 4, SPEC-0100 behaviour 2).
    pub(super) fn run_temporary_config(
        &mut self,
        config: ferris_idea_core::RunConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = config.name.clone();
        self.push_temporary(config);
        self.run_selected = Some(name);
        self.run_current_file = false;
        self.run_selected(window, cx);
    }

    /// Keeps `config` as the newest temporary configuration; at most five are kept
    /// (`SPEC-0327` behaviour 9). Agents see them for `save_temporary`.
    pub(super) fn push_temporary(&mut self, config: ferris_idea_core::RunConfig) {
        ferris_idea_core::push_temporary(&mut self.run_temporary, config);
        self.publish_temporary();
    }

    pub(super) fn publish_temporary(&self) {
        ferris_idea_ai::live::Live::global()
            .set_temporary_runs(&self.root, self.run_temporary.clone());
    }

    /// Opens the run configuration editor (`editRunConfigurations`, `SPEC-0327` behaviour 1),
    /// with configuration `select` selected.
    pub fn open_run_config_editor(
        &mut self,
        select: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // not-shown: a line of the trace
        run_editor_trace(&format!("open editor (select {select:?})"));
        if self.run_chooser.take().is_some() {
            self._run_chooser_events = None;
        }
        // A remote project's configurations live on its host (SPEC-0318).
        let read_only = if self.files_elsewhere() {
            Some(t!("run-config-remote"))
        } else if !ferris_idea_core::trust::allows_project_code(&self.root) {
            Some(protected!("git-safe-configurations").into())
        } else {
            None
        };
        let (all, detected_names) = all_run_configs(&self.root);
        let detected: Vec<ferris_idea_core::RunConfig> = all
            .configs
            .into_iter()
            .filter(|c| detected_names.contains(&c.name))
            .collect();
        let temporary = self.run_temporary.clone();
        let select = select.or_else(|| self.run_selected.clone());
        let root = self.root.clone();
        let dialog = cx.new(|cx| {
            crate::RunConfigDialog::new(
                &root,
                temporary,
                detected,
                select.as_deref(),
                read_only,
                cx,
            )
        });
        self._run_config_dialog_events = Some(cx.subscribe_in(
            &dialog,
            window,
            |this, _, event: &crate::RunConfigDialogEvent, window, cx| {
                use crate::RunConfigDialogEvent as E;
                // not-shown: a line of the trace
                run_editor_trace(&format!("editor event {event:?}"));
                match event {
                    E::Close => {
                        this.run_config_dialog = None;
                        this.focus_active(window, cx);
                    }
                    E::AskDiscard => {
                        this.drawn_question = Some((
                            crate::dialogs::DrawnQuestion {
                                message: protected!("run-config-ask-discard").to_string(),
                                detail: protected!("run-config-ask-discard-detail").to_string(),
                                buttons: vec![
                                    protected!("run-config-ask-yes-discard").to_string(),
                                    protected!("run-config-ask-cancel").to_string(),
                                ],
                                default: 1,
                                cancel: Some(1),
                                keys: Default::default(),
                            },
                            DrawnFor::DiscardRunEdits,
                        ));
                    }
                    E::Saved => {
                        this.reload_run_configs();
                        this.status = Some(t!(
                            "run-config-saved-file",
                            file = ferris_idea_core::RUN_FILE
                        ));
                    }
                    E::Temporary(list) => {
                        this.run_temporary = list.clone();
                        this.publish_temporary();
                        this.reload_run_configs();
                    }
                    E::Start { name, debug } => {
                        this.reload_run_configs();
                        this.run_selected = Some(name.clone());
                        this.run_current_file = false;
                        this.run_config_dialog = None;
                        this.focus_active(window, cx);
                        if *debug {
                            this.debug_selected(window, cx);
                        } else {
                            this.run_selected(window, cx);
                        }
                    }
                    E::Status(text) => this.status = Some(text.clone()),
                }
                cx.notify();
            },
        ));
        let focus = dialog.read(cx).focus();
        window.focus(&focus, cx);
        self.run_config_dialog = Some(dialog);
        // Once more after the frame that draws it, in case the closing popup took the focus with
        // it (window check of #485, D1: no element had the keyboard focus afterwards).
        // not-shown: a line of the trace
        run_editor_trace("editor created, focus set");
        let me = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            let open = me
                .upgrade()
                .is_some_and(|b| b.read(cx).run_config_dialog.is_some());
            let held = focus.contains_focused(window, cx);
            run_editor_trace(&format!(
                // not-shown: a line of the trace
                "first frame: editor open {open}, holds the focus {held}"
            ));
            if open && !held {
                window.focus(&focus, cx);
            }
        });
        cx.notify();
    }

    /// The run configuration editor, if it is open.
    pub fn run_config_dialog(&self) -> Option<Entity<crate::RunConfigDialog>> {
        self.run_config_dialog.clone()
    }

    /// Asks before deleting run configuration `name` (`SPEC-0087` v6 behaviour 10).
    pub(super) fn ask_delete_run(&mut self, name: &str) {
        let temporary = self.run_temporary.iter().any(|c| c.name == name);
        let (message, detail) = crate::run_list_model::delete_question(name, temporary);
        self.drawn_question = Some((
            crate::dialogs::DrawnQuestion {
                message,
                detail,
                buttons: vec![
                    protected!("run-config-ask-yes-delete").to_string(),
                    protected!("run-config-ask-cancel").to_string(),
                ],
                default: 1,
                cancel: Some(1),
                keys: Default::default(),
            },
            DrawnFor::DeleteRun(name.to_owned(), temporary),
        ));
    }

    /// Deletes run configuration `name`: a temporary one from the session, else from `run.toml`
    /// (the file keeps its other content and the Local History has the old one).
    pub fn delete_run_configuration(&mut self, name: &str, temporary: bool) {
        if temporary {
            self.run_temporary.retain(|c| c.name != name);
            self.publish_temporary();
            self.status = Some(t!("run-config-deleted-temporary", name = name));
        } else {
            match self.edit_run_toml(ferris_idea_core::RunEditOp::Remove(name.to_owned())) {
                Ok(_) => {
                    self.status = Some(t!(
                        "run-config-deleted",
                        name = name,
                        file = ferris_idea_core::RUN_FILE
                    ));
                }
                Err(e) => self.say_failure(t!(
                    "run-config-not-deleted",
                    name = name,
                    why = e.to_string()
                )),
            }
        }
        self.reload_run_configs();
    }

    /// Applies `op` to `run.toml` with the editor's writer (`SPEC-0327` behaviour 5).
    pub(super) fn edit_run_toml(&self, op: ferris_idea_core::RunEditOp) -> Result<String, String> {
        ferris_idea_core::trust::require_trusted(&self.root)?;
        let text =
            std::fs::read_to_string(self.root.join(ferris_idea_core::RUN_FILE)).unwrap_or_default();
        let mut entries = ferris_idea_core::entries_of(&text)?;
        let made = ferris_idea_core::apply_op(&mut entries, op)?;
        ferris_idea_core::save_run_entries(&self.root, &entries).map_err(|p| p.join("; "))?;
        Ok(made)
    }

    /// Save Configuration of the temporary configuration `name` (`SPEC-0327` behaviour 9): it is
    /// written to `run.toml` with a free name and selected.
    pub fn save_temporary_run(&mut self, name: &str) {
        let Some(config) = self.run_temporary.iter().find(|c| c.name == name).cloned() else {
            return;
        };
        match self.edit_run_toml(ferris_idea_core::RunEditOp::SaveTemporary(config)) {
            Ok(saved) => {
                self.run_temporary.retain(|c| c.name != name);
                self.publish_temporary();
                self.reload_run_configs();
                self.run_selected = Some(saved.clone());
                self.run_current_file = false;
                self.status = Some(t!(
                    "run-config-saved",
                    name = saved,
                    file = ferris_idea_core::RUN_FILE
                ));
            }
            Err(e) => {
                self.say_failure(t!("run-config-not-saved", name = name, why = e.to_string()))
            }
        }
    }

    /// Copy to run.toml of the detected configuration `name` (`SPEC-0087` v6 behaviour 10).
    pub(super) fn copy_detected_run(&mut self, name: &str) {
        let Some(config) = self
            .run_configs
            .configs
            .iter()
            .find(|c| c.name == name)
            .cloned()
        else {
            return;
        };
        match self.edit_run_toml(ferris_idea_core::RunEditOp::SaveTemporary(config)) {
            Ok(saved) => {
                self.status = Some(t!(
                    "run-config-copied",
                    name = saved,
                    file = ferris_idea_core::RUN_FILE
                ));
            }
            Err(e) => self.say_failure(t!(
                "run-config-not-copied",
                name = name,
                why = e.to_string()
            )),
        }
        self.reload_run_configs();
    }
}
