//! The Profiler and Python tool windows in the workbench: profiling runs, interpreters, environments
//! and packages. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::t;

impl WorkbenchView {
    pub(super) fn ensure_profiler(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<crate::ProfilerView> {
        if let Some(v) = &self.profiler {
            return v.clone();
        }
        let view = cx.new(crate::ProfilerView::new);
        self._profiler_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::ProfilerEvent, window, cx| match event {
                crate::ProfilerEvent::Hide => {
                    this.show_profiler = false;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                crate::ProfilerEvent::Again(kind) => this.profile_selected_kind(*kind, window, cx),
                crate::ProfilerEvent::Attach(pid, kind) => this.profile_attach(*pid, *kind, cx),
                crate::ProfilerEvent::ClosePicker => cx.notify(),
                crate::ProfilerEvent::Changed => this.refresh_profile_lines(cx),
                crate::ProfilerEvent::Open(file, line) => {
                    match ferris_idea_profiler::find_source(&this.root, file) {
                        Some(path) => {
                            this.open_at_line(&path, line.saturating_sub(1) as usize, window, cx)
                        }
                        None => {
                            this.set_answer(
                                StatusAnswer::outcome(t!(
                                    "profiler-not-in-workspace",
                                    file = file.to_string()
                                )),
                                cx,
                            );
                        }
                    }
                }
            },
        ));
        // "Only project code" of this project (SPEC-0120 v5 behaviour 12).
        let root = self.root.clone();
        view.update(cx, |v, _| v.set_project(root));
        // The last profile of the workspace, if one was stored.
        if let Some(run) =
            ferris_idea_profiler::last_profile(&self.root.join(ferris_idea_profiler::PROFILES_DIR))
        {
            let title = run.plan.command.join(" ");
            view.update(cx, |v, cx| v.show_run(title, Ok(run), cx));
        }
        self.profiler = Some(view.clone());
        view
    }

    /// Shows or hides the Profiler tool window (`Profiler.ToolWindow`, SPEC-0120 behaviour 8).
    pub fn toggle_profiler(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_profiler {
            self.show_profiler = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = self.ensure_profiler(window, cx);
        self.show_profiler = true;
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// The Profiler tool window, if shown.
    pub fn profiler_view(&self) -> Option<Entity<crate::ProfilerView>> {
        self.profiler.clone().filter(|_| self.show_profiler)
    }

    /// Profiles the selected run configuration in the background and shows the result
    /// (`Profiler.ProfileSelected`, behaviour 5).
    pub fn profile_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.profile_selected_kind(ferris_idea_profiler::Kind::Cpu, window, cx);
    }

    /// Lists the user's processes in the Profiler window to attach to one
    /// (`Profiler.AttachToProcess`, SPEC-0251 behaviour 6).
    pub fn profile_attach_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.ensure_profiler(window, cx);
        self.show_profiler = true;
        window.focus(&view.read(cx).focus(), cx);
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_profiler::processes() });
        cx.spawn(async move |this, cx| {
            let list = task.await;
            let _ = this.update(cx, |this, cx| {
                match list {
                    Ok(list) => {
                        if let Some(view) = &this.profiler {
                            view.update(cx, |v, cx| v.show_processes(list, cx));
                        }
                    }
                    Err(e) => this.set_answer(
                        StatusAnswer::failure(t!("profiler-cannot-list", error = e.to_string())),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Seconds a running process is sampled from the window (SPEC-0251 behaviour 3).
    const ATTACH_SECONDS: u64 = 10;

    /// Attaches to `pid` in the background: CPU samples or a heap snapshot (SPEC-0251).
    pub fn profile_attach(
        &mut self,
        pid: u32,
        kind: ferris_idea_profiler::Kind,
        cx: &mut Context<Self>,
    ) {
        if self.profiling {
            self.set_answer(StatusAnswer::outcome(t!("profiler-already")), cx);
            return;
        }
        self.profiling = true;
        let title = t!("profiler-process", pid = pid.to_string());
        if let Some(view) = &self.profiler {
            view.update(cx, |v, cx| {
                v.show_busy(t!("profiler-attached-title", name = title.to_string()), cx)
            });
        }
        let dir = self.root.join(ferris_idea_profiler::PROFILES_DIR);
        let seconds = self.attach_seconds.unwrap_or(Self::ATTACH_SECONDS);
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_profiler::attach(pid, seconds, kind, &dir) });
        cx.spawn(async move |this, cx| {
            let run = task.await;
            let _ = this.update(cx, |this, cx| {
                this.profiling = false;
                let answer = match &run {
                    Ok(_) => StatusAnswer::outcome(t!("profiler-attached", pid = pid.to_string())),
                    Err(e) => StatusAnswer::failure(t!(
                        "profiler-attach-failed",
                        pid = pid.to_string(),
                        error = e.to_string()
                    )),
                };
                this.set_answer(answer, cx);
                if let Some(view) = &this.profiler {
                    view.update(cx, |v, cx| v.show_run(title, run, cx));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Samples attached processes for `seconds` instead of 10 (self-test).
    pub fn set_attach_seconds(&mut self, seconds: u64) {
        self.attach_seconds = Some(seconds);
    }

    /// Profiles the selected run configuration for CPU or memory (SPEC-0120, SPEC-0250).
    pub fn profile_selected_kind(
        &mut self,
        kind: ferris_idea_profiler::Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reload_run_configs();
        if let Some(problem) = self.run_problem() {
            self.status = Some(problem);
            cx.notify();
            return;
        }
        let Some(name) = self.run_selected.clone() else {
            return;
        };
        let view = self.ensure_profiler(window, cx);
        self.show_profiler = true;
        window.focus(&view.read(cx).focus(), cx);
        if self.profiling {
            self.set_answer(StatusAnswer::outcome(t!("profiler-already")), cx);
            return;
        }
        self.profiling = true;
        view.update(cx, |v, cx| v.show_busy(name.clone(), cx));
        let root = self.root.clone();
        let configs = self.run_configs.clone();
        let task_name = name.clone();
        let task = cx.background_executor().spawn(async move {
            ferris_idea_profiler::profile_config_kind(&root, &configs, &task_name, kind)
        });
        cx.spawn(async move |this, cx| {
            let run = task.await;
            let _ = this.update(cx, |this, cx| {
                this.profiling = false;
                let answer = match &run {
                    Ok(r) => StatusAnswer::outcome(t!(
                        "profiler-done",
                        name = name.to_string(),
                        ms = r.millis
                    )),
                    Err(e) => StatusAnswer::failure(t!(
                        "profiler-failed",
                        name = name.to_string(),
                        error = e.to_string()
                    )),
                };
                this.set_answer(answer, cx);
                if let Some(view) = &this.profiler {
                    view.update(cx, |v, cx| v.show_run(name, run, cx));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The environment last read, if any.
    pub fn python_env(&self) -> Option<&ferris_idea_core::PythonEnvironments> {
        self.python_env.as_ref()
    }

    /// Label of the status bar widget, when the workspace is a Python project (behaviour 1).
    pub fn python_label(&self) -> Option<String> {
        let env = self.python_env.as_ref().filter(|_| self.python_project)?;
        Some(ferris_idea_core::interpreter_label(env, &self.root))
    }

    /// Shows or hides the Python Packages tool window (`ActivatePythonPackagesToolWindow`,
    /// behaviour 4).
    pub fn toggle_python(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_python {
            self.show_python = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = self.python_panel(window, cx);
        view.update(cx, |v, cx| v.loading(cx));
        self.refresh_python(cx);
        self.show_python = true;
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// The Python Packages view, made on first use.
    pub(super) fn python_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<crate::PythonView> {
        match &self.python {
            Some(v) => v.clone(),
            None => {
                let root = self.root.clone();
                let view = cx.new(|cx| crate::PythonView::new(root, cx));
                if let Some(paths) = self.python_tool_path.clone() {
                    view.update(cx, |v, cx| v.set_tool_path(Some(paths), cx));
                }
                self._python_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &crate::PythonEvent, window, cx| match event {
                        crate::PythonEvent::Hide => {
                            this.show_python = false;
                            this.focus_active(window, cx);
                            cx.notify();
                        }
                        crate::PythonEvent::Install(specs) => {
                            this.install_python(specs.clone(), window, cx)
                        }
                        crate::PythonEvent::ChooseInterpreter => {
                            this.choose_interpreter(window, cx)
                        }
                        crate::PythonEvent::CreateEnvironment => this.create_python_env(window, cx),
                        crate::PythonEvent::Search(query) => {
                            this.search_python_index(query.clone(), cx)
                        }
                        crate::PythonEvent::Details(name) => {
                            this.python_package_details(name.clone(), cx)
                        }
                        crate::PythonEvent::InstallCommand(command, what) => {
                            if !this.python_busy {
                                this.run_python_tool(
                                    command.clone(),
                                    &t!("python-installing", what = what.to_string()),
                                    None,
                                    window,
                                    cx,
                                )
                            }
                        }
                    },
                ));
                self.python = Some(view.clone());
                view
            }
        }
    }

    /// Shows an install that failed or could not start where it cannot be missed (SPEC-0117 v5
    /// behaviour 9): the Python Packages window opens (the keyboard focus stays where it is)
    /// with `failure`, and `message` is held in the status bar in front of the caret's problem.
    pub(super) fn show_python_failure(
        &mut self,
        message: String,
        failure: crate::InstallFailure,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.python_panel(window, cx);
        view.update(cx, |v, cx| v.show_failure(Some(failure), cx));
        if !self.show_python {
            self.show_python = true;
            self.refresh_python(cx);
        }
        self.hold_status(message, cx);
    }

    /// The Python Packages tool window, if shown.
    pub fn python_view(&self) -> Option<Entity<crate::PythonView>> {
        self.python.clone().filter(|_| self.show_python)
    }

    /// The interpreter chooser, if open.
    pub fn python_popup(&self) -> Option<Entity<crate::ChoiceView>> {
        self.python_popup.clone()
    }

    /// Opens the interpreter chooser (`Python.SelectInterpreter`, the status bar widget; behaviour
    /// 2): every interpreter found, the automatic choice and a new environment.
    pub fn choose_interpreter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(env) = self.python_env.clone() else {
            self.set_answer(StatusAnswer::outcome(t!("python-reading")), cx);
            self.refresh_python(cx);
            cx.notify();
            return;
        };
        let mut items = ferris_idea_core::interpreter_choices(&env);
        let paths: Vec<String> = env.interpreters.iter().map(|i| i.path.clone()).collect();
        items.push(format!("  {}", t!("python-automatic")));
        items.push(format!("  {}", t!("python-new-venv")));
        let view = cx.new(|cx| {
            crate::ChoiceView::new(t!("python-interpreter"), items, cx).with_effects(&[
                crate::semantics::Effect::Write,
                crate::semantics::Effect::Run,
            ])
        });
        self._python_popup_events = Some(cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &crate::ChoiceEvent, window, cx| {
                this.python_popup = None;
                this.focus_active(window, cx);
                if let crate::ChoiceEvent::Chosen(i) = *event {
                    match paths.get(i) {
                        Some(path) => this.set_interpreter(Some(PathBuf::from(path)), cx),
                        None if i == paths.len() => this.set_interpreter(None, cx),
                        None => this.create_python_env(window, cx),
                    }
                }
                cx.notify();
            },
        ));
        let focus = view.read(cx).focus();
        window.focus(&focus, cx);
        self.close_on_focus_out(Popup::Python, &view, &focus, window, cx);
        self.python_popup = Some(view);
        cx.notify();
    }

    /// Saves `interpreter` as the workspace's choice, or returns to the automatic one (behaviour 2).
    pub fn set_interpreter(&mut self, interpreter: Option<PathBuf>, cx: &mut Context<Self>) {
        let answer = match ferris_idea_core::save_interpreter(&self.root, interpreter.as_deref()) {
            Ok(Some(stored)) => {
                StatusAnswer::outcome(t!("python-chosen", path = stored.to_string()))
            }
            Ok(None) => StatusAnswer::outcome(t!("python-chosen-automatic")),
            Err(e) => StatusAnswer::failure(t!("python-cannot-save", error = e.to_string())),
        };
        self.set_answer(answer, cx);
        self.refresh_python(cx);
        cx.notify();
    }

    /// Creates `.venv` from the selected (or base) interpreter and chooses it
    /// (`Python.CreateVirtualEnv`, behaviour 3). An existing `.venv` is not touched.
    pub fn create_python_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.python_busy {
            return;
        }
        let target = self.root.join(".venv");
        if target.exists() {
            self.set_answer(StatusAnswer::outcome(t!("python-venv-exists")), cx);
            return;
        }
        let base = self
            .python_env
            .as_ref()
            .map(ferris_idea_core::venv_base)
            .unwrap_or_else(|| PathBuf::from("python3"));
        let command = ferris_idea_core::venv_command(&base, Path::new(".venv"));
        self.run_python_tool(
            command,
            &t!("python-creating"),
            Some(ferris_idea_core::venv_python(&target)),
            window,
            cx,
        );
    }

    /// Installs `specs` into the selected environment (SPEC-0117 behaviour 5) with the installer
    /// the project and the environment ask for (SPEC-0171 v2 behaviour 4: uv or pip). A plain
    /// system interpreter is refused (IMP-0042), as is an environment without pip when uv is not
    /// found; a refusal is shown like a failed install (behaviour 9).
    pub fn install_python(
        &mut self,
        specs: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.python_busy || specs.is_empty() {
            return;
        }
        let chosen = self
            .python_env
            .as_ref()
            .and_then(|e| e.selected.and_then(|i| e.interpreters.get(i)))
            .cloned();
        let tools = self.python_tool_path.clone();
        let plan =
            ferris_idea_core::environment_install_plan(&self.root, chosen.as_ref(), &specs, &|p| {
                ferris_idea_core::find_tool(tools.as_deref(), p)
            });
        if let Some(why) = plan.refused {
            let message = match &chosen {
                None => t!("python-none"),
                Some(_) => t!("python-not-installed", why = why.to_string()),
            };
            let failure = crate::InstallFailure {
                title: t!("python-not-installed", why = specs.join(" ").to_string()),
                command: None,
                output: vec![why],
            };
            self.show_python_failure(message, failure, window, cx);
            return;
        }
        self.run_python_tool(
            plan.command,
            &t!("python-installing", what = specs.join(" ").to_string()),
            None,
            window,
            cx,
        );
    }

    /// Runs an install or venv command in the background, then reads the environment again;
    /// `choose` is saved as the interpreter when the command succeeded. A failure is shown in the
    /// Python Packages window and held in the status bar (SPEC-0117 v5 behaviour 9).
    pub(super) fn run_python_tool(
        &mut self,
        command: Vec<String>,
        busy: &str,
        choose: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.python_busy = true;
        self.set_answer(StatusAnswer::outcome(busy.to_owned()), cx);
        if let Some(view) = &self.python {
            view.update(cx, |v, cx| v.set_busy(Some(busy.to_owned()), cx));
        }
        let root = self.root.clone();
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_core::run_tool(&command, &root) });
        cx.spawn_in(window, async move |this, cx| {
            let run = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.python_busy = false;
                if let Some(view) = &this.python {
                    view.update(cx, |v, cx| v.set_busy(None, cx));
                }
                if run.ok {
                    let answer = match &choose {
                        Some(_) => StatusAnswer::outcome(t!("python-created")),
                        None => StatusAnswer::outcome(t!(
                            "python-installed",
                            what = ferris_idea_core::last_line(&run).to_string()
                        )),
                    };
                    this.set_answer(answer, cx);
                    if let Some(python) = choose.clone() {
                        let _ = ferris_idea_core::save_interpreter(&this.root, Some(&python));
                    }
                    // The Python language server reads the environment again, so imports of
                    // what was just installed resolve (SPEC-0117 v3 behaviour 7, D25).
                    ferris_idea_languages::pool::restart_language(
                        &this.root,
                        ferris_idea_languages::LanguageId::Python,
                    );
                    let open: Vec<PathBuf> = this
                        .editors
                        .keys()
                        .filter(|p| crate::python_widget::is_python_path(p))
                        .cloned()
                        .collect();
                    for path in open {
                        this.request_diagnostics(&path, cx);
                    }
                } else {
                    let message = t!(
                        "python-failed",
                        why = ferris_idea_core::last_line(&run).to_string()
                    );
                    let failure = crate::InstallFailure::of_run(&run);
                    this.show_python_failure(message, failure, window, cx);
                }
                this.refresh_python(cx);
                cx.notify();
            });
        })
        .detach();
    }
}
