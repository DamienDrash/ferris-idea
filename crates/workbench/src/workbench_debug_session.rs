//! Debug sessions and breakpoints in the workbench: start, attach, execution point, breakpoint marks
//! and the breakpoint list. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::t;

impl WorkbenchView {
    /// Debugs the selected run configuration with lldb-dap, with the breakpoints of the open editors
    /// (`Debug`, SPEC-0091 behaviour 2).
    pub fn debug_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.next_action();
        if self.files_elsewhere() {
            match self.run_selected.clone() {
                Some(name) => {
                    self.remote_debug(ferris_idea_remote::RunTarget::Name(name), window, cx);
                }
                None => {
                    self.remote_run_context(true, window, cx);
                }
            }
            return;
        }
        self.reload_run_configs();
        // First of all, and before a document is saved (SPEC-0278 behaviour 5e).
        if self.refuses_here(cx) {
            match self.run_selected.clone() {
                Some(name) => {
                    self.answer_cannot_start(&name, ferris_idea_core::trust::NOTHING_RUNS, cx);
                }
                None => self.refuse_held(crate::held_back::Held::Start, cx),
            }
            return;
        }
        if let Some(problem) = self.run_problem() {
            self.status = Some(problem);
            cx.notify();
            return;
        }
        // SPEC-0276 behaviour 5 (D53).
        if let Some(refusal) =
            crate::plugin_run_model::debug_refusal(self.run_selected.as_deref(), &self.run_plugin)
        {
            self.status = Some(refusal);
            cx.notify();
            return;
        }
        if !self.save_before_launch(cx) {
            return;
        }
        let Some(config) = self
            .run_selected
            .as_ref()
            .and_then(|n| self.run_configs.configs.iter().find(|c| &c.name == n))
            .cloned()
        else {
            return;
        };
        let cwd = match config.cwd.as_deref().filter(|_| config.verbatim) {
            // A plugin's suggestion: only a folder of the project that no symbolic link leads to
            // (SPEC-0276 v3 behaviour 3).
            Some(d) => match ferris_idea_core::folder_below(&self.root, Path::new(d)) {
                Ok(folder) => folder,
                Err(why) => {
                    self.status = Some(t!(
                        "debug-folder-failed",
                        name = config.name.as_str(),
                        folder = d.to_string(),
                        why = why.to_string()
                    ));
                    cx.notify();
                    return;
                }
            },
            None => self.root.join(config.cwd.as_deref().unwrap_or("")),
        };
        // A configuration with a page is debugged in Chrome (SPEC-0133 behaviour 2).
        let planned = match &config.url {
            Some(url) => {
                if ferris_idea_debugger::chrome().is_none() {
                    self.status = Some(t!("debug-no-chrome"));
                    cx.notify();
                    return;
                }
                Some((
                    crate::debug_model::Kind::Browser,
                    None,
                    PathBuf::from(url),
                    Vec::new(),
                ))
            }
            // The command as it starts, with the workspace's Python interpreter (SPEC-0050 v2).
            None => match crate::debug_model::plan_run_config(&self.root, &config, &cwd) {
                Ok(planned) => planned,
                Err(why) => {
                    self.status = Some(why);
                    cx.notify();
                    return;
                }
            },
        };
        let Some((kind, mut interpreter, program, args)) = planned else {
            return;
        };
        // A script without an interpreter in its command runs with the project's.
        if kind == crate::debug_model::Kind::Python && interpreter.is_none() {
            interpreter =
                ferris_idea_languages::python_server::interpreter(&self.root).map(|(p, _)| p);
        }
        // The project's trust was asked for above, so its own interpreter may be asked for debugpy.
        let adapter = match &interpreter {
            Some(python) => ferris_idea_debugger::debugpy_for(python).map_err(NoAdapter::python),
            None => debug_adapter(kind, &self.root),
        };
        let adapter = match adapter {
            Ok(a) => a,
            Err(e) => {
                self.say_failure(e.said(false));
                cx.notify();
                return;
            }
        };
        let breakpoints = self.all_source_breakpoints();
        // For Kotlin the plan's arguments are the build command (SPEC-0132 behaviour 2).
        let (args, prepare) = if kind == crate::debug_model::Kind::Kotlin {
            (Vec::new(), args.join(" "))
        } else if let Some(run) =
            ferris_idea_languages::debug_plan::cargo_run(&config.command, &cwd)
        {
            // `cargo run` builds first, then its program runs under lldb-dap (SPEC-0097 v3
            // behaviour 9).
            (args, run.build)
        } else {
            (args, String::new())
        };
        let mut launch = crate::debug_model::Launch {
            prepare,
            kind,
            adapter,
            interpreter,
            program,
            args,
            cwd,
            env: config.env.clone(),
            breakpoints,
            special: self.special_breakpoints(),
            attach: None,
            // One profile per project, outside it (SPEC-0133 v3 behaviour 2).
            browser: (kind == crate::debug_model::Kind::Browser)
                .then(|| ferris_idea_debugger::BrowserProfile::for_project(&self.root))
                .flatten(),
            remote: None,
        };
        self.debug_in_room(&mut launch);
        let view = self.ensure_debug_view(window, cx);
        view.update(cx, |v, cx| v.start(&config.name, launch, cx));
        self.show_debug = true;
        cx.notify();
    }

    /// All breakpoints of the workspace, also those of files without an editor; none while muted
    /// (`SPEC-0194` v3 behaviour 8).
    pub(super) fn all_source_breakpoints(
        &self,
    ) -> std::collections::BTreeMap<PathBuf, Vec<ferris_idea_debugger::SourceBreakpoint>> {
        let all = self
            .breakpoints
            .iter()
            .map(|(p, lines)| {
                (
                    p.clone(),
                    crate::debug_model::source_breakpoints(lines, self.breakpoint_props.get(p)),
                )
            })
            .collect();
        crate::debug_model::unless_muted(self.breakpoints_muted, all)
    }

    /// The exception and method breakpoints a session gets; none while muted.
    pub(super) fn special_breakpoints(&self) -> ferris_idea_debugger::SpecialBreakpoints {
        crate::debug_model::unless_muted(
            self.breakpoints_muted,
            ferris_idea_debugger::saved::load_special_breakpoints(&self.root),
        )
    }

    /// Whether breakpoints are muted.
    pub fn breakpoints_muted(&self) -> bool {
        self.breakpoints_muted
    }

    /// Mutes or unmutes all breakpoints (`XDebugger.MuteBreakpoints`, `SPEC-0194` v3 behaviour 8):
    /// a running session gets none or all of them again; the editors draw them grey.
    pub fn toggle_mute_breakpoints(&mut self, cx: &mut Context<Self>) {
        self.breakpoints_muted = !self.breakpoints_muted;
        let muted = self.breakpoints_muted;
        for e in self.editors.values() {
            e.update(cx, |e, cx| e.set_breakpoints_muted(muted, cx));
        }
        for (path, lines) in self.all_source_breakpoints() {
            self.debug_command(crate::debug_model::Command::Breakpoints(path, lines), cx);
        }
        if muted {
            let paths: Vec<PathBuf> = self.breakpoints.keys().cloned().collect();
            for path in paths {
                self.debug_command(
                    crate::debug_model::Command::Breakpoints(path, Vec::new()),
                    cx,
                );
            }
        }
        let special = self.special_breakpoints();
        self.debug_command(crate::debug_model::Command::Special(special), cx);
        if let Some(v) = &self.debug_view {
            v.update(cx, |v, cx| v.set_muted(muted, cx));
        }
        cx.notify();
    }

    /// Starts the Debug window's last configuration again with the current breakpoints, ending a
    /// session that still runs (`Rerun`, `SPEC-0194` v3 behaviour 7); false without one.
    pub fn rerun_debug(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.debug_view.clone() else {
            return false;
        };
        let Some((name, mut launch)) = view.read(cx).last_launch() else {
            return false;
        };
        // The trust may have gone since the last start; attaching to a running program starts
        // nothing (SPEC-0278 behaviour 5).
        if launch.attach.is_none() && self.refuses_here(cx) {
            self.answer_cannot_start(&name, ferris_idea_core::trust::NOTHING_RUNS, cx);
            return true;
        }
        if !self.save_before_launch(cx) {
            return true;
        }
        launch.breakpoints = self.all_source_breakpoints();
        launch.special = self.special_breakpoints();
        self.debug_in_room(&mut launch);
        view.update(cx, |v, cx| v.start(&name, launch, cx));
        self.show_debug = true;
        cx.notify();
        true
    }

    /// Opens the Attach to Process dialog (`XDebugger.AttachToProcess`, ⌥⇧F5; `SPEC-0147`).
    pub fn open_attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            self.remote_open_attach(window, cx);
            return;
        }
        let processes = ferris_idea_debugger::processes();
        let view = cx.new(|cx| crate::AttachView::new(processes, cx));
        self.show_attach_dialog(view, window, cx);
    }

    /// Shows `view` as the Attach to Process dialog.
    pub(super) fn show_attach_dialog(
        &mut self,
        view: Entity<crate::AttachView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._attach_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::AttachEvent, window, cx| {
                this.attach_dialog = None;
                this.focus_active(window, cx);
                match event {
                    crate::AttachEvent::Attach(runtime, target, label) => {
                        this.attach(*runtime, target.clone(), label, window, cx);
                    }
                    crate::AttachEvent::AttachHost(runtime, attach, folder, label) => {
                        this.remote_attach(
                            *runtime,
                            attach.clone(),
                            folder.clone(),
                            label,
                            window,
                            cx,
                        );
                    }
                    crate::AttachEvent::Close => {}
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.attach_dialog = Some(view);
        cx.notify();
    }

    /// The Attach to Process dialog, if open.
    pub fn attach_dialog(&self) -> Option<Entity<crate::AttachView>> {
        self.attach_dialog.clone()
    }

    /// Attaches `runtime`'s debugger to `target` with the workspace's breakpoints and shows the
    /// session in the Debug window as `label` (`SPEC-0147` behaviour 3).
    pub fn attach(
        &mut self,
        runtime: ferris_idea_debugger::Runtime,
        target: ferris_idea_debugger::Target,
        label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files_elsewhere() {
            let attach = crate::debug_remote::host_attach(&target);
            self.remote_attach(runtime, attach, None, label, window, cx);
            return;
        }
        let kind = crate::debug_model::Kind::of_runtime(runtime);
        // `debugpy --listen` and a Delve server are the adapter themselves; nothing has to be
        // installed here.
        let listening = matches!(
            runtime,
            ferris_idea_debugger::Runtime::Python | ferris_idea_debugger::Runtime::Go
        ) && matches!(target, ferris_idea_debugger::Target::Address { .. });
        let adapter = if listening {
            Ok(Vec::new())
        } else {
            debug_adapter(kind, &self.root)
        };
        let adapter = match adapter {
            Ok(a) => a,
            Err(e) => {
                self.say_failure(e.said(true));
                cx.notify();
                return;
            }
        };
        let mut launch = crate::debug_model::Launch {
            kind,
            adapter,
            interpreter: None,
            program: PathBuf::from(label),
            args: Vec::new(),
            cwd: self.root.clone(),
            env: Default::default(),
            breakpoints: self.all_source_breakpoints(),
            prepare: String::new(),
            special: self.special_breakpoints(),
            attach: Some(target),
            browser: None,
            remote: None,
        };
        self.debug_in_room(&mut launch);
        let view = self.ensure_debug_view(window, cx);
        view.update(cx, |v, cx| v.start(label, launch, cx));
        self.show_debug = true;
        cx.notify();
    }

    pub(super) fn ensure_debug_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<DebugView> {
        if let Some(v) = &self.debug_view {
            return v.clone();
        }
        let root = self.root.clone();
        let remote = self.files_elsewhere();
        let view = cx.new(|cx| {
            let mut v = DebugView::new(cx);
            v.set_workspace(root);
            v.set_files_on_host(remote);
            v
        });
        self._debug_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &DebugViewEvent, window, cx| match event {
                DebugViewEvent::Hide => {
                    this.show_debug = false;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                DebugViewEvent::ShowLine(path, line) => {
                    this.show_execution_point(path, *line, window, cx)
                }
                DebugViewEvent::Ended => {
                    for e in this.editors.values() {
                        e.update(cx, |e, cx| e.set_execution_line(None, cx));
                    }
                    this.remote_forget_execution_point();
                    // Without a session every breakpoint is filled (SPEC-0127 v5 behaviour 14).
                    let files: Vec<PathBuf> = std::mem::take(&mut this.breakpoints_unbound)
                        .into_keys()
                        .collect();
                    for path in files {
                        this.show_breakpoint_marks(&path, cx);
                    }
                }
                DebugViewEvent::Placed(path, list) => {
                    let unbound = crate::debug_model::unbound_lines(path, list);
                    if unbound.is_empty() {
                        this.breakpoints_unbound.remove(path);
                    } else {
                        this.breakpoints_unbound.insert(path.clone(), unbound);
                    }
                    this.show_breakpoint_marks(path, cx);
                }
                // The toolbar's buttons for workbench actions (SPEC-0194 v3 behaviour 6).
                DebugViewEvent::Action("Rerun") // not-shown: the action's name
                    => {
                    this.rerun_debug(cx);
                }
                DebugViewEvent::Action(id) => {
                    this.run_action(id, window, cx);
                }
                // The ⋮ menu, a frame's and a variable's menu (SPEC-0091 v11).
                DebugViewEvent::Menu(which, at) => {
                    this.open_context_menu(MenuPlace::Debug(*which), None, *at, cx);
                }
                // Smart Step Into's choice under the execution line (v11 behaviour 18).
                DebugViewEvent::StepTargets(_) => {
                    let at = this
                        .editors
                        .values()
                        .find_map(|e| e.read(cx).execution_anchor())
                        .unwrap_or_else(|| gpui::point(px(400.), px(200.)));
                    this.open_context_menu(MenuPlace::SmartStep, None, at, cx);
                    this.context_menu_cursor_first(cx);
                }
                // A breakpoint removed after its hit (SPEC-0127 v3 behaviour 9).
                DebugViewEvent::RemoveBreakpoint(path, line) => {
                    this.remove_breakpoint(path, *line, cx);
                }
                // A field watchpoint from the variables' menu (SPEC-0146 v3).
                DebugViewEvent::AddFieldWatch(id) => {
                    let mut special =
                        ferris_idea_debugger::saved::load_special_breakpoints(&this.root);
                    if !special.fields.iter().any(|f| f.field == *id) {
                        special.fields.push(ferris_idea_debugger::FieldWatchpoint {
                            field: id.clone(),
                            ..Default::default()
                        });
                    }
                    ferris_idea_debugger::saved::save_special_breakpoints(&this.root, &special);
                    let sent = this.special_breakpoints();
                    this.debug_command(crate::debug_model::Command::Special(sent), cx);
                    this.set_answer(
                        StatusAnswer::outcome(t!(
                            "debug-field-watchpoint-on",
                            field = id.to_string()
                        )),
                        cx,
                    );
                }
                // Up/Down the Stack Trace in the console (SPEC-0091 v12 behaviour 38).
                DebugViewEvent::OpenLocation(file, line) => {
                    this.open_console_location(file, *line, window, cx);
                }
                // Values after the lines of the paused function (SPEC-0091 v5 behaviour 13).
                // SPEC-0091 v19 behaviour 44.
                DebugViewEvent::Quick(text) => this.show_hint(text.clone(), cx),
                // Debugging together in a room (SPEC-0323 v21).
                DebugViewEvent::Share(session, mode) => {
                    this.room_debug_share(session.clone(), mode, cx);
                }
                DebugViewEvent::WatchShared(shared) => {
                    this.room_debug_watch(shared.clone(), window, cx);
                }
                DebugViewEvent::Values(values) => {
                    for e in this.editors.values() {
                        e.update(cx, |e, cx| {
                            let Some(line) = e.execution_line() else {
                                return;
                            };
                            let text = e.state.buffer.text();
                            let lines: Vec<&str> = text.lines().collect();
                            let shown = crate::debug_model::inline_values(&lines, line, values);
                            e.set_inline_values(shown, cx);
                        });
                    }
                }
            },
        ));
        self.debug_view = Some(view.clone());
        self.room_debug_show(cx);
        view
    }

    /// Opens the file a console stack line names at 1-based `line` (`SPEC-0091` v12 behaviour
    /// 38): an existing path as it is, else a file of that name among the open editors, the
    /// shown call stack and the workspace (searched at most 6 folders deep).
    pub(super) fn open_console_location(
        &mut self,
        file: &str,
        line: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = Path::new(file)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let direct = PathBuf::from(file);
        let found = if direct.is_absolute() && direct.is_file() {
            Some(direct)
        } else {
            self.editors
                .keys()
                .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == name))
                .cloned()
                .or_else(|| crate::debug_model::find_file_named(&self.root, &name, 6))
        };
        let Some(path) = found else {
            self.set_answer(
                StatusAnswer::outcome(t!("debug-not-in-workspace", file = file.to_string())),
                cx,
            );
            return;
        };
        self.open(&path, window, cx);
        if let Some(editor) = self.editors.get(&path) {
            let at = usize::try_from(line.saturating_sub(1)).unwrap_or(0);
            editor.update(cx, |e, cx| e.go_to_line(at, cx));
        }
        cx.notify();
    }

    /// Opens `path` at `line` (0-based) and marks it as where the program stopped (behaviour 4).
    pub(super) fn show_execution_point(
        &mut self,
        path: &Path,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for e in self.editors.values() {
            e.update(cx, |e, cx| e.set_execution_line(None, cx));
        }
        // The files of a project on another machine are on the host: its stand-in folder holds
        // none of them.
        if self.files_elsewhere() {
            self.remote_show_execution_point(path, line, window, cx);
            cx.notify();
            return;
        }
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if !path.is_file() {
            return;
        }
        self.open(&path, window, cx);
        if let Some(editor) = self.editors.get(&path) {
            editor.update(cx, |e, cx| {
                e.go_to_line(line, cx);
                e.set_execution_line(Some(line), cx);
            });
        }
        cx.notify();
    }

    /// Sends `command` to the running debug session; false when none runs or it does not apply now.
    pub fn debug_command(
        &mut self,
        command: crate::debug_model::Command,
        cx: &mut Context<Self>,
    ) -> bool {
        match &self.debug_view {
            Some(v) if v.read(cx).active() => v.update(cx, |v, cx| v.command(command, cx)),
            _ => false,
        }
    }

    /// Runs the paused program to the caret line of the active editor (`RunToCursor`, ⌥F9;
    /// `SPEC-0194` behaviour 2).
    pub(super) fn run_to_cursor(&mut self, cx: &mut Context<Self>) -> bool {
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return false;
        };
        let line = editor.read(cx).status().line as u64;
        self.debug_command(crate::debug_model::Command::RunToLine(path, line), cx)
    }

    /// Runs the paused program to the caret line without stopping at breakpoints on the way
    /// (`ForceRunToCursor`, `SPEC-0091` v11 behaviour 20).
    pub(super) fn force_run_to_cursor(&mut self, cx: &mut Context<Self>) -> bool {
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return false;
        };
        let line = editor.read(cx).status().line as u64;
        self.debug_command(crate::debug_model::Command::ForceRunToLine(path, line), cx)
    }

    /// Sets or removes the breakpoint on the caret line (`ToggleLineBreakpoint`, behaviour 1); on
    /// the header line of a Java method a method breakpoint (`SPEC-0146` v6 behaviour 12).
    pub(super) fn toggle_breakpoint(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let line = editor.read(cx).status().line - 1;
        if let Some(path) = self.active_path()
            && path.extension().is_some_and(|e| e == "java")
            && !editor.read(cx).breakpoints().contains(&line)
        {
            let mut special = ferris_idea_debugger::saved::load_special_breakpoints(&self.root);
            if let Some(i) = special.method_at(&path, line) {
                special.functions.remove(i);
                self.special_changed(&special, cx);
                return;
            }
            let text = editor.read(cx).state.buffer.text();
            if let Some(name) =
                ferris_idea_languages::java_structure::method_named_on_line(&text, line)
            {
                special
                    .functions
                    .push(ferris_idea_debugger::FunctionBreakpoint {
                        name,
                        file: Some(path),
                        line: Some(line),
                        ..ferris_idea_debugger::FunctionBreakpoint::default()
                    });
                self.special_changed(&special, cx);
                return;
            }
        }
        editor.update(cx, |e, cx| e.toggle_breakpoint(line, cx));
    }

    /// Saves the exception, method and field breakpoints, hands them to a running session and
    /// shows the method breakpoints in the gutters (`SPEC-0146`).
    pub(super) fn special_changed(
        &mut self,
        special: &ferris_idea_debugger::SpecialBreakpoints,
        cx: &mut Context<Self>,
    ) {
        ferris_idea_debugger::saved::save_special_breakpoints(&self.root, special);
        let sent = self.special_breakpoints();
        self.debug_command(crate::debug_model::Command::Special(sent), cx);
        self.show_method_marks(special, cx);
    }

    /// The method breakpoints of `path`: header line (0-based) and whether each is on.
    pub(super) fn method_marks(
        special: &ferris_idea_debugger::SpecialBreakpoints,
        path: &Path,
    ) -> BTreeMap<usize, bool> {
        special
            .functions
            .iter()
            .filter(|f| f.file.as_deref() == Some(path))
            .filter_map(|f| Some((f.line?, !f.disabled)))
            .collect()
    }

    /// Shows the method breakpoints in every open editor (`SPEC-0146` v6 behaviour 12).
    pub(super) fn show_method_marks(
        &mut self,
        special: &ferris_idea_debugger::SpecialBreakpoints,
        cx: &mut Context<Self>,
    ) {
        for (path, e) in &self.editors {
            let marks = Self::method_marks(special, path);
            e.update(cx, |e, cx| e.set_method_breakpoints(marks, cx));
        }
    }

    /// Saves changed breakpoints of `path` and hands them to a running session (behaviours 1, 9).
    pub(super) fn breakpoints_changed(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(editor) = self.editors.get(path) else {
            return;
        };
        let now = editor.read(cx).breakpoints().to_vec();
        let before = self.breakpoints.get(path).cloned().unwrap_or_default();
        // Conditions and the like follow their breakpoints (SPEC-0127 behaviour 1).
        if let Some(props) = self.breakpoint_props.get(path) {
            let carried = crate::debug_model::carry_props(&before, &now, props);
            if carried.is_empty() {
                self.breakpoint_props.remove(path);
            } else {
                self.breakpoint_props.insert(path.to_path_buf(), carried);
            }
        }
        if now.is_empty() {
            self.breakpoints.remove(path);
        } else {
            self.breakpoints.insert(path.to_path_buf(), now);
        }
        // Lines and properties in one file (SPEC-0303 behaviour 14).
        crate::debug_model::save_all(&self.root, &self.breakpoints, &self.breakpoint_props);
        self.breakpoint_settings_changed(path, cx);
    }

    /// Shows the breakpoints of `path` in its editor: looks, tooltips and which ones the running
    /// session did not bind (`SPEC-0127` behaviour 1, v5 behaviour 14).
    pub(super) fn show_breakpoint_marks(&mut self, path: &Path, cx: &mut Context<Self>) {
        let props = self.breakpoint_props.get(path);
        let looks: BTreeMap<usize, crate::debug_model::BreakpointLook> = props
            .map(|m| m.iter().map(|(l, p)| (*l, p.look())).collect())
            .unwrap_or_default();
        let unbound = self.breakpoints_unbound.get(path);
        let tips = crate::tips::breakpoint_tips(props, unbound);
        let hollow: std::collections::BTreeSet<usize> = unbound
            .map(|m| m.keys().copied().collect())
            .unwrap_or_default();
        if let Some(editor) = self.editors.get(path) {
            editor.update(cx, |e, cx| {
                e.set_breakpoint_tips(tips);
                e.set_breakpoints_unbound(hollow, cx);
                e.set_breakpoint_looks(looks, cx)
            });
        }
    }

    /// Shows the breakpoints of `path` with their looks and sends them to a running session.
    pub(super) fn breakpoint_settings_changed(&mut self, path: &Path, cx: &mut Context<Self>) {
        let lines = self.breakpoints.get(path).cloned().unwrap_or_default();
        self.show_breakpoint_marks(path, cx);
        let props = self.breakpoint_props.get(path);
        let sent = crate::debug_model::unless_muted(
            self.breakpoints_muted,
            crate::debug_model::source_breakpoints(&lines, props),
        );
        self.debug_command(
            crate::debug_model::Command::Breakpoints(path.to_path_buf(), sent),
            cx,
        );
        if let Some(d) = &self.breakpoint_dialog {
            let list = self.breakpoint_list();
            d.update(cx, |d, cx| d.set_list(list, cx));
        }
    }

    /// Every breakpoint of the workspace with its properties, by file and line.
    pub(super) fn breakpoint_list(&self) -> Vec<crate::breakpoint_dialog::Entry> {
        self.breakpoints
            .iter()
            .flat_map(|(path, lines)| {
                lines.iter().map(move |l| crate::breakpoint_dialog::Entry {
                    path: path.clone(),
                    label: format!(
                        "{}:{}",
                        path.strip_prefix(&self.root).unwrap_or(path).display(),
                        l + 1
                    ),
                    line: *l,
                    props: self
                        .breakpoint_props
                        .get(path)
                        .and_then(|m| m.get(l))
                        .cloned()
                        .unwrap_or_default(),
                })
            })
            .collect()
    }

    /// Opens the Breakpoints dialog (`ViewBreakpoints`, `EditBreakpoint`, a right click on a
    /// breakpoint; `SPEC-0127` behaviour 2), with the breakpoint on the caret line selected.
    pub fn open_breakpoints(
        &mut self,
        at: Option<(PathBuf, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = at.or_else(|| {
            let here = self.here(cx)?;
            let editor = self.active_editor()?;
            let e = editor.read(cx);
            let line = e
                .state
                .buffer
                .offset_to_position(e.state.carets.primary().head)
                .ok()?
                .line;
            Some((here.path, line))
        });
        let list = self.breakpoint_list();
        let special = ferris_idea_debugger::saved::load_special_breakpoints(&self.root);
        let view =
            cx.new(|cx| crate::breakpoint_dialog::BreakpointDialog::new(list, special, at, cx));
        self._breakpoint_dialog_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::breakpoint_dialog::BreakpointDialogEvent, window, cx| {
                use crate::breakpoint_dialog::BreakpointDialogEvent as E;
                match event {
                    E::Set(path, line, props) => {
                        this.set_breakpoint_props(path, *line, props.clone(), cx)
                    }
                    E::Remove(path, line) => {
                        this.remove_breakpoint(path, *line, cx);
                    }
                    E::Special(special) => this.special_changed(special, cx),
                    E::Show(path, line) => {
                        let (path, line) = (path.clone(), *line);
                        this.breakpoint_dialog = None;
                        this.open(&path, window, cx);
                        if let Some(e) = this.active_editor() {
                            e.update(cx, |e, cx| {
                                let at = e
                                    .state
                                    .buffer
                                    .position_to_offset(ferris_idea_editor::Position::new(line, 0));
                                if let Ok(at) = at {
                                    e.select_range(at..at, cx);
                                }
                            });
                        }
                        this.focus_active(window, cx);
                    }
                    E::Close => {
                        this.breakpoint_dialog = None;
                        this.focus_active(window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.breakpoint_dialog = Some(view);
        cx.notify();
    }

    /// Edits the breakpoint at `at` (file, 0-based line; the caret line without it) in the small
    /// popup beside its line (`EditBreakpoint`, ⇧⌘F8, a right click on a mark; `SPEC-0127` v10
    /// behaviour 19); without a line or method breakpoint there, opens the Breakpoints dialog.
    pub fn edit_breakpoint(
        &mut self,
        at: Option<(PathBuf, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = at.or_else(|| {
            let path = self.active_path()?;
            let line = self.active_editor()?.read(cx).status().line - 1;
            Some((path, line))
        });
        let target = at.as_ref().and_then(|(path, line)| {
            use crate::breakpoint_popup::Target;
            if self
                .breakpoints
                .get(path)
                .is_some_and(|lines| lines.contains(line))
            {
                let props = self
                    .breakpoint_props
                    .get(path)
                    .and_then(|m| m.get(line))
                    .cloned()
                    .unwrap_or_default();
                return Some(Target::Line(path.clone(), *line, props));
            }
            let special = ferris_idea_debugger::saved::load_special_breakpoints(&self.root);
            let i = special.method_at(path, *line)?;
            Some(Target::Method(i, special.functions[i].clone()))
        });
        let Some(target) = target else {
            self.open_breakpoints(at, window, cx);
            return;
        };
        let view = cx.new(|cx| crate::breakpoint_popup::BreakpointPopup::new(target, cx));
        self._breakpoint_popup_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::breakpoint_popup::BreakpointPopupEvent, window, cx| {
                use crate::breakpoint_popup::BreakpointPopupEvent as E;
                match event {
                    E::SetLine(path, line, props) => {
                        this.set_breakpoint_props(path, *line, props.clone(), cx)
                    }
                    E::SetMethod(i, f) => {
                        let mut special =
                            ferris_idea_debugger::saved::load_special_breakpoints(&this.root);
                        if let Some(old) = special.functions.get_mut(*i) {
                            *old = f.clone();
                            this.special_changed(&special, cx);
                        }
                    }
                    E::More(at) => {
                        this.breakpoint_popup = None;
                        this.open_breakpoints(at.clone(), window, cx);
                    }
                    E::Close => {
                        this.breakpoint_popup = None;
                        this.focus_active(window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.breakpoint_popup = Some(view);
        cx.notify();
    }

    /// The breakpoint popup, if it is open.
    pub fn breakpoint_popup(&self) -> Option<Entity<crate::breakpoint_popup::BreakpointPopup>> {
        self.breakpoint_popup.clone()
    }

    /// Where the breakpoint popup goes: under its line, at the editor's left edge, in window
    /// coordinates; `None` when the line was not painted.
    pub(super) fn breakpoint_popup_spot(
        &self,
        cx: &gpui::App,
    ) -> Option<gpui::Point<gpui::Pixels>> {
        let (path, line) = self.breakpoint_popup.as_ref()?.read(cx).place()?;
        let e = self.editors.get(&path)?.read(cx);
        let offset = e
            .state
            .buffer
            .position_to_offset(ferris_idea_editor::Position::new(line, 0))
            .ok()?;
        let below = e.point_below(offset)?;
        Some(gpui::point(e.painted_bounds().origin.x, below.y))
    }
}

#[cfg(all(test, unix))]
#[path = "../../debugger/tests/planted/mod.rs"]
mod planted;

#[cfg(all(test, unix))]
mod tests {
    use super::{debug_adapter, planted};

    /// SPEC-0039 v11 AK-19: Attach to Process, which asks for no trust, looks for its adapter
    /// without running anything of the project.
    #[test]
    fn looking_for_the_adapter_runs_nothing_of_the_project() {
        if let Some(project) = planted::project() {
            ferris_idea_core::trust::enforce();
            let _ = debug_adapter(crate::debug_model::Kind::Python, &project);
            assert_eq!(planted::ran(&project), Vec::<String>::new());
            return;
        }
        if !planted::has_python() {
            assert!(
                ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
                "required tool missing: python3"
            );
            eprintln!("skipped: python3 is missing");
            return;
        }
        let name = concat!(
            module_path!(),
            "::looking_for_the_adapter_runs_nothing_of_the_project"
        );
        let name = name.split_once("::").unwrap().1;
        for own in [false, true] {
            let project = planted::folder("window-adapters");
            planted::plant(&project);
            planted::run_in(&project, name, own);
            std::fs::remove_dir_all(project).unwrap();
        }
    }
}
