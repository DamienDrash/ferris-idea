//! The SQL console in the workbench: data sources, statements, transactions, history, inspection,
//! explain plans, schema comparison and ER diagrams. Moved out of `workbench_view.rs` without a change
//! (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::{protected, t};

impl WorkbenchView {
    /// Tools › Database › Export Data…: the export dialog for the result shown in the Services
    /// window (`SPEC-0124` v2 behaviour 4, IMP-0013).
    pub fn export_data(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.services.clone().filter(|v| v.read(cx).shows_result()) else {
            self.set_answer(StatusAnswer::outcome(t!("sql-no-export")), cx);
            return;
        };
        self.show_services = true;
        view.update(cx, |v, cx| v.open_export(window, cx));
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// Shows or hides the Services tool window (`ActivateServicesToolWindow`, SPEC-0093 behaviour 4).
    pub fn toggle_services(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_services {
            self.show_services = false;
            self.focus_active(window, cx);
        } else {
            let view = self.ensure_services(window, cx);
            self.show_services = true;
            window.focus(&view.read(cx).focus(), cx);
        }
        cx.notify();
    }

    /// The Services tool window, if it is shown.
    pub fn services_view(&self) -> Option<Entity<ServicesView>> {
        self.services.clone().filter(|_| self.show_services)
    }

    /// The connection the SQL console uses: the one a `.sql` file is bound to or whose console it is
    /// (SPEC-0192 behaviour 1), else the one selected in the Database window, else the only profile
    /// of the workspace (SPEC-0093 behaviour 2).
    pub(super) fn console_connection(
        &self,
        cx: &gpui::App,
    ) -> Option<ferris_idea_database::ConnectionProfile> {
        if let Some(p) = self
            .active_path()
            .and_then(|path| self.sql_file_connection(&path))
        {
            return Some(p);
        }
        if let Some(p) = self
            .database
            .as_ref()
            .and_then(|d| d.read(cx).selected_profile())
        {
            return Some(p);
        }
        let mut profiles = ferris_idea_database::load_profiles(&self.root).ok()?;
        (profiles.len() == 1).then(|| profiles.remove(0))
    }

    /// Runs the selection or the statement at the caret of a `.sql` editor (`Console.Execute.Multiline`,
    /// SPEC-0093 behaviour 1); false in other files, so the key keeps its other bindings.
    pub fn execute_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self
            .active_editor()
            .filter(|e| e.read(cx).focus().is_focused(window))
        else {
            return false;
        };
        let path = self.active_path().as_ref().cloned();
        if path
            .as_deref()
            .is_some_and(crate::http_model::is_request_file)
        {
            return self.send_http(editor, window, cx);
        }
        // SPEC-0310 v6 behaviour 12: the console of a MongoDB or Redis store.
        if self.is_store_console() {
            self.run_store_console(editor, window, cx);
            return true;
        }
        let is_sql = path
            .as_deref()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"));
        if !is_sql {
            return false;
        }
        if self.services.as_ref().is_some_and(|s| s.read(cx).running()) {
            return true;
        }
        let Some(profile) = self.console_connection(cx) else {
            // SPEC-0192 v6 behaviour 3b (OBS-0070 V1, OBS-0068 N2): the data-source popup opens at
            // once, and the run goes on after the choice.
            use crate::sql_editor_model::{NoDataSource, no_data_source};
            let connections = ferris_idea_database::load_profiles(&self.root)
                .map(|p| p.len())
                .unwrap_or(0);
            match no_data_source(connections) {
                NoDataSource::Choose => self.choose_data_source_then(true, window, cx),
                NoDataSource::AddOne | NoDataSource::RunOnTheOnly => {
                    self.offer_connection(
                        crate::said::Said::new(|| t!("conn-first-then-run")),
                        window,
                        cx,
                    );
                }
            }
            return true;
        };
        // D31: a file run on the connection selected in the Database window keeps that data source,
        // also after a restart (SPEC-0192 v2 behaviour 1).
        let unbound = path
            .as_deref()
            .is_some_and(|path| self.sql_file_connection(path).is_none());
        if let Some(path) = path.as_deref()
            && unbound
        {
            let _ = ferris_idea_database::bind_file(&self.root, path, Some(&profile.id));
        }
        let (text, selection, caret) = {
            let e = editor.read(cx);
            let c = e.state.carets.primary();
            (e.state.buffer.text(), c.range(), c.head)
        };
        let unbound_hint = unbound
            .then(|| crate::sql_editor_model::dialect_hint(&text, profile.dialect))
            .flatten()
            .map(|(content, offered)| {
                t!(
                    "sql-running-on",
                    connection = &profile.name,
                    content = content.label(),
                    offered = offered.label()
                )
            });
        let byte = |chars: usize| {
            text.char_indices()
                .nth(chars)
                .map_or(text.len(), |(b, _)| b)
        };
        use crate::sql_editor_model::{RunPlan, choice_labels, run_plan};
        let plan = run_plan(
            &text,
            byte(selection.start)..byte(selection.end),
            byte(caret),
            profile.dialect,
        );
        match plan {
            RunPlan::Nothing => {
                self.set_answer(StatusAnswer::failure(t!("sql-no-statement")), cx);
            }
            RunPlan::Run(statements) => {
                // A run replaces an older note such as "No statement at the caret" (SPEC-0070 v13
                // behaviour 4d); an unbound file that reads like another dialect says so
                // (SPEC-0192 v5 behaviour 3a).
                self.status = None;
                if let Some(hint) = unbound_hint.clone() {
                    self.set_answer(StatusAnswer::outcome(hint), cx);
                }
                self.confirm_and_run_sql(profile, editor, statements, window, cx)
            }
            RunPlan::Ask { statement, all } => {
                let labels = choice_labels(&statement, all.len()).to_vec();
                self.sql_choice(
                    Some(editor.clone()),
                    t!("common-run"),
                    labels,
                    0,
                    window,
                    cx,
                    move |this, i, window, cx| {
                        let statements = match i {
                            Some(0) => vec![statement.clone()],
                            Some(_) => all.clone(),
                            None => return,
                        };
                        this.confirm_and_run_sql(
                            profile.clone(),
                            editor.clone(),
                            statements,
                            window,
                            cx,
                        );
                    },
                );
            }
        }
        true
    }

    /// The connection a `.sql` file is bound to, or whose console it is (SPEC-0192 behaviour 1).
    pub(super) fn sql_file_connection(
        &self,
        path: &Path,
    ) -> Option<ferris_idea_database::ConnectionProfile> {
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            return None;
        }
        let profiles = ferris_idea_database::load_profiles(&self.root).ok()?;
        let id = ferris_idea_database::bound_connection(&self.root, path, &profiles)?;
        profiles.into_iter().find(|p| p.id == id)
    }

    /// Shows a popup at the caret of `editor` (or at the top without one); `then` gets the chosen
    /// index, or `None` when it was closed (SPEC-0192 behaviours 3, 4 and 8).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sql_choice(
        &mut self,
        editor: Option<Entity<EditorView>>,
        title: String,
        items: Vec<String>,
        selected: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, Option<usize>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let view = cx.new(|cx| crate::ChoiceView::new(title, items, cx).with_selected(selected));
        self._sql_popup_events = Some(cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &crate::ChoiceEvent, window, cx| {
                this.sql_popup = None;
                this.focus_active(window, cx);
                let chosen = match *event {
                    crate::ChoiceEvent::Chosen(i) => Some(i),
                    _ => None,
                };
                then(this, chosen, window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.sql_popup = Some((view, editor));
        cx.notify();
    }

    /// The SQL editor's popup, if it is open (SPEC-0192).
    pub fn sql_popup(&self) -> Option<Entity<crate::ChoiceView>> {
        self.sql_popup.as_ref().map(|(v, _)| v.clone())
    }

    pub(super) fn sql_popup_overlay(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (view, editor) = self.sql_popup.as_ref()?;
        let point = editor.as_ref().and_then(|e| {
            let e = e.read(cx);
            e.point_near(e.caret())
        });
        let list = self.dialog(super::dialog_keys::Dialog::SqlChoice, view.clone(), cx);
        Some(match point {
            Some(point) => div()
                .absolute()
                .left(point.x)
                .top(point.y + px(2.))
                .child(list),
            None => div()
                .absolute()
                .top(px(toolbar_height() + 60.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(list),
        })
    }

    /// Asks before `UPDATE`/`DELETE` without `WHERE`, naming the table and its row count, unless
    /// the connection's unsafe changes were allowed for this session; then runs (SPEC-0192
    /// behaviour 8, IMP-0062).
    pub(super) fn confirm_and_run_sql(
        &mut self,
        profile: ferris_idea_database::ConnectionProfile,
        editor: Entity<EditorView>,
        statements: Vec<ferris_idea_database::Statement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let problem = (!self.unsafe_ok.contains(&profile.id))
            .then(|| {
                statements
                    .iter()
                    .flat_map(|s| ferris_idea_database::inspect(&s.text, profile.dialect, &[]))
                    .find(|p| p.table.is_some())
            })
            .flatten();
        let Some(problem) = problem else {
            self.run_sql_statements(profile, editor, statements, window, cx);
            return;
        };
        let table = problem.table.clone().unwrap_or_default();
        self.set_answer(
            StatusAnswer::outcome(t!("sql-counting", table = table.to_string())),
            cx,
        );
        let counted = profile.clone();
        let task = cx.background_executor().spawn(async move {
            connect(&counted).ok().and_then(|(rt, session)| {
                rt.block_on(ferris_idea_database::count_rows(&session, &table))
                    .ok()
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let rows = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.status = None;
                let question = crate::sql_editor_model::unsafe_question(&problem, rows);
                let items = crate::sql_editor_model::unsafe_choices(&profile.name).to_vec();
                this.sql_choice(
                    Some(editor.clone()),
                    question,
                    items,
                    2,
                    window,
                    cx,
                    move |this, i, window, cx| match i {
                        Some(0) | Some(1) => {
                            if i == Some(1) {
                                this.unsafe_ok.insert(profile.id.clone());
                            }
                            this.run_sql_statements(
                                profile.clone(),
                                editor.clone(),
                                statements.clone(),
                                window,
                                cx,
                            );
                        }
                        _ => this.set_answer(StatusAnswer::outcome(t!("sql-not-run")), cx),
                    },
                );
            });
        })
        .detach();
    }

    /// Runs statements of `editor`'s text in the background, shows the results in the Services
    /// window and the time after each statement (SPEC-0093 behaviours 3–6, SPEC-0192 behaviour 5).
    pub(super) fn run_sql_statements(
        &mut self,
        profile: ferris_idea_database::ConnectionProfile,
        editor: Entity<EditorView>,
        statements: Vec<ferris_idea_database::Statement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.services.as_ref().is_some_and(|s| s.read(cx).running()) {
            return;
        }
        let view = self.ensure_services(window, cx);
        view.update(cx, |v, cx| v.start(&profile.name, cx));
        self.show_services = true;
        cx.notify();
        let script = editor.read(cx).state.buffer.text();
        let texts: Vec<String> = statements.iter().map(|s| s.text.clone()).collect();
        // A run with DDL makes the connection's editors read the schema again (SPEC-0192 v5
        // behaviour 11a).
        let schema_changes = texts
            .iter()
            .any(|t| crate::console_session::changes_schema(t))
            .then(|| profile.id.clone());
        let console = self.active_path();
        // SPEC-0190 v7 behaviour 1: which file and statements ran, so only their tabs are replaced.
        let run_origin = console.clone().map(|path| {
            crate::sql_console_model::RunOrigin::of(path, &script, &statements, profile.dialect)
        });
        // SPEC-0093 v7 behaviour 12: a Manual session of another connection (the data source
        // changed) is left — its open transaction rolled back — so nothing runs on the old one.
        if let Some(path) = &console
            && self
                .console_sessions
                .get(path)
                .is_some_and(|cs| cs.profile_id != profile.id)
            && let Some(cs) = self.console_sessions.remove(path)
            && cs.begun
        {
            let line = t!(
                "sql-rolled-back-source",
                n = cs.applied,
                connection = &profile.name
            );
            drop(cs);
            view.update(cx, |v, cx| v.log(line, false, cx));
        }
        // SPEC-0093 v7 behaviour 10 (SPEC-0108 v4 behaviour 10): a connection with Auto-commit
        // off starts its consoles in Manual, unless the console was switched to Auto by hand.
        if let Some(path) = &console
            && self.starts_manual(path, &profile)
        {
            self.console_sessions.insert(
                path.clone(),
                crate::console_session::ConsoleSession::open(profile.clone()),
            );
        }
        // SPEC-0093 v3 behaviour 13: the history keeps what the connection's consoles ran.
        // v4 behaviour 14: also what a bound project `.sql` file ran.
        let history_id = console
            .as_deref()
            .is_some_and(crate::console_session::keeps_history)
            .then(|| profile.id.clone());
        let manual = console
            .as_ref()
            .and_then(|p| self.console_sessions.get_mut(p));
        let task = match manual {
            // SPEC-0093 v3 behaviour 11: Manual runs on the console's own session, inside one
            // transaction that only Commit or Rollback ends.
            Some(cs) => {
                let begin = !cs.begun;
                cs.begun = true;
                cs.applied += statements.len();
                self.console_cancel = Some(cs.cancel.clone());
                let (profile, text) = (profile.clone(), script.clone());
                let rx = cs.worker.run(move |rt, session| {
                    let script = text;
                    if begin {
                        for sql in ferris_idea_database::begin_statements(
                            session.dialect(),
                            ferris_idea_database::Isolation::default(),
                        )? {
                            crate::table_session::execute(rt, session, &sql)?;
                        }
                    }
                    let mut notes = Vec::new();
                    let mut timed = Vec::new();
                    // A COMMIT or ROLLBACK in the script ends the transaction; what follows goes
                    // into a new one, as Manual promises (SPEC-0093 v7 behaviour 11).
                    let reopen = ferris_idea_database::begin_statements(
                        session.dialect(),
                        ferris_idea_database::Isolation::default(),
                    )?;
                    let run = rt.block_on(run_statements_in(
                        &profile,
                        session,
                        statements,
                        &reopen,
                        |s, outcome, time| {
                            timed.push(timing(outcome, time));
                            notes.push(crate::sql_editor_model::timing_note(
                                &script,
                                s.range.clone(),
                                outcome,
                                time,
                            ));
                        },
                    ));
                    Ok((run, notes, timed))
                });
                // Awaited, not received on an executor thread: Cancel stays possible meanwhile.
                let done = crate::console_session::off_thread(move || rx.recv());
                cx.background_executor().spawn(async move {
                    match done.recv().await {
                        Ok(Ok(Ok((run, notes, timed)))) => (run, notes, script, timed),
                        Ok(Ok(Err(e))) => (failed_run(e), Vec::new(), script, Vec::new()),
                        Ok(Err(_)) | Err(_) => (
                            failed_run(t!("sql-session-ended")),
                            Vec::new(),
                            script,
                            Vec::new(),
                        ),
                    }
                })
            }
            None => {
                let slot = crate::console_session::CancelSlot::default();
                self.console_cancel = Some(slot.clone());
                let kept = script.clone();
                // On a thread of its own: Cancel stays possible while it runs (behaviour 12).
                let done = crate::console_session::off_thread(move || {
                    let mut notes = Vec::new();
                    let mut timed = Vec::new();
                    let run = run_console_cancellable(
                        &profile,
                        statements,
                        Some(slot),
                        |s, outcome, time| {
                            timed.push(timing(outcome, time));
                            notes.push(crate::sql_editor_model::timing_note(
                                &script,
                                s.range.clone(),
                                outcome,
                                time,
                            ));
                        },
                    );
                    (run, notes, script, timed)
                });
                cx.background_executor().spawn(async move {
                    done.recv().await.unwrap_or_else(|_| {
                        (
                            failed_run(t!("sql-thread-ended")),
                            Vec::new(),
                            kept,
                            Vec::new(),
                        )
                    })
                })
            }
        };
        cx.spawn(async move |this, cx| {
            let (run, notes, script, timed) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.console_cancel = None;
                if let Some(id) = &history_id {
                    this.record_history(id, &texts, &timed, !run.failed, cx);
                }
                if let Some(v) = &this.services {
                    v.update(cx, |v, cx| v.finish_from(run, run_origin, cx));
                }
                editor.update(cx, |e, cx| {
                    if e.state.buffer.text() == script {
                        e.set_line_notes("run", notes, cx);
                    }
                });
                if let Some(id) = &schema_changes {
                    this.schema_changed_by_run(id, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// After a run whose statements may have changed the schema of connection `id`: what the SQL
    /// editors know of it is read again, and its open files are inspected with the new schema, so
    /// a table the script created is known in the same file (`SPEC-0192` v5 behaviour 11a,
    /// OBS-0068 L2).
    pub(super) fn schema_changed_by_run(&mut self, id: &str, cx: &mut Context<Self>) {
        self.sql_schemas.remove(id);
        self.sql_catalogs.remove(id);
        self.sql_schema_generations.refreshed(Some(id));
        self.inspect_after_refresh(Some(id), cx);
        // SPEC-0089 v17 behaviour 29 (OBS-0120 X2): the Database window shows what the run
        // created, a procedure as much as a table.
        if let Some(db) = &self.database {
            db.update(cx, |d, cx| d.schema_changed(id, cx));
        }
    }

    /// Creates the next console of a connection and opens it (`Console.Open`, SPEC-0192
    /// behaviour 2): the one selected in the Database window, else the active `.sql` file's, else
    /// chosen in a popup.
    pub fn open_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // SPEC-0310 v6 behaviour 11: on a store a console in its own language.
        if let Some(store) = self
            .database
            .as_ref()
            .and_then(|d| d.read(cx).selected_store())
            .or_else(|| self.active_console_store())
        {
            self.create_store_console(&store, window, cx);
            return;
        }
        let selected = self
            .database
            .as_ref()
            .and_then(|d| d.read(cx).selected_profile())
            .or_else(|| {
                self.active_path()
                    .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sql")))
                    .and_then(|_| self.console_connection(cx))
            });
        if let Some(profile) = selected {
            self.create_console(profile, window, cx);
            return;
        }
        let profiles = ferris_idea_database::load_profiles(&self.root).unwrap_or_default();
        match profiles.len() {
            0 => {
                self.offer_connection(crate::said::Said::new(|| t!("conn-first")), window, cx);
            }
            1 => self.create_console(profiles[0].clone(), window, cx),
            _ => {
                let items = profiles
                    .iter()
                    .map(|p| format!("{} · {}", p.name, p.dialect.label()))
                    .collect();
                self.sql_choice(
                    None,
                    t!("sql-new-console-for"),
                    items,
                    0,
                    window,
                    cx,
                    move |this, i, window, cx| {
                        if let Some(p) = i.and_then(|i| profiles.get(i)) {
                            this.create_console(p.clone(), window, cx);
                        }
                    },
                );
            }
        }
    }

    pub(super) fn create_console(
        &mut self,
        profile: ferris_idea_database::ConnectionProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sql_toolbar_cache.take();
        match ferris_idea_database::create_console(&self.root, &profile.id) {
            Ok(path) => {
                self.open(&path, window, cx);
                self.load_sql_catalog(profile, cx);
            }
            Err(e) => {
                self.set_answer(
                    StatusAnswer::failure(t!("sql-no-console", error = e.to_string())),
                    cx,
                );
            }
        }
    }

    /// Binds the active `.sql` file to a connection chosen in a popup (`Sql.ChooseDataSource`,
    /// SPEC-0192 behaviour 3).
    pub fn choose_data_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_store_console() {
            self.choose_console_store(false, window, cx);
            return;
        }
        self.choose_data_source_then(false, window, cx);
    }

    /// [`Self::choose_data_source`]; with `run`, the file runs once bound, as ⌘⏎ would run it
    /// (SPEC-0192 v6 behaviour 3b).
    pub(super) fn choose_data_source_then(
        &mut self,
        run: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let profiles = ferris_idea_database::load_profiles(&self.root).unwrap_or_default();
        if profiles.is_empty() {
            self.offer_connection(crate::said::Said::new(|| t!("conn-first")), window, cx);
            return;
        }
        let Some(path) = self
            .active_path()
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sql")))
        else {
            self.set_answer(StatusAnswer::outcome(t!("sql-open-to-choose")), cx);
            return;
        };
        let current = self.console_connection(cx);
        // An unbound file whose text reads like one dialect gets a connection of that dialect
        // offered first, and the title says why (SPEC-0192 v5 behaviour 3a, OBS-0068 L12).
        let content = (self.sql_file_connection(&path).is_none())
            .then(|| self.active_editor())
            .flatten()
            .and_then(|e| {
                crate::sql_editor_model::content_dialect(&e.read(cx).state.buffer.text())
            });
        let fits = |p: &ferris_idea_database::ConnectionProfile| {
            content.is_none_or(|d| crate::sql_editor_model::dialect_fits(d, p.dialect))
        };
        let selected = profiles
            .iter()
            .position(|p| current.as_ref().is_some_and(|c| c.id == p.id) && fits(p))
            .or_else(|| profiles.iter().position(fits))
            .or_else(|| {
                profiles
                    .iter()
                    .position(|p| current.as_ref().is_some_and(|c| c.id == p.id))
            })
            .unwrap_or(0);
        let title = match content {
            Some(d) => t!("sql-data-source-reads", content = d.label().to_string()),
            None => t!("sql-data-source"),
        };
        let items = profiles
            .iter()
            .map(|p| format!("{} · {}", p.name, p.dialect.label()))
            .collect();
        let editor = self.active_editor();
        self.sql_choice(
            editor,
            title,
            items,
            selected,
            window,
            cx,
            move |this, i, window, cx| {
                let Some(profile) = i.and_then(|i| profiles.get(i)).cloned() else {
                    return;
                };
                this.sql_toolbar_cache.take();
                if let Err(e) =
                    ferris_idea_database::bind_file(&this.root, &path, Some(&profile.id))
                {
                    this.set_answer(
                        StatusAnswer::failure(t!("sql-not-bound", error = e.to_string())),
                        cx,
                    );
                    return;
                }
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                this.set_answer(
                    StatusAnswer::outcome(t!(
                        "sql-runs-against",
                        file = name.to_string(),
                        connection = &profile.name
                    )),
                    cx,
                );
                this.load_sql_catalog(profile, cx);
                this.inspect_sql_file(&path, false, cx);
                // SPEC-0192 v6 behaviour 3b: the run that asked for the data source goes on.
                if run {
                    this.execute_sql(window, cx);
                }
            },
        );
    }

    /// Reads the default schema of `profile` once, for the toolbar (SPEC-0192 behaviours 2–3).
    pub(super) fn load_sql_catalog(
        &mut self,
        profile: ferris_idea_database::ConnectionProfile,
        cx: &mut Context<Self>,
    ) {
        if self
            .sql_catalogs
            .get(&profile.id)
            .is_some_and(|c| c.schema.is_some())
        {
            return;
        }
        let id = profile.id.clone();
        let task = cx.background_executor().spawn(async move {
            let mut p = profile;
            p.read_only = true;
            connect(&p).ok().and_then(|(rt, session)| {
                rt.block_on(ferris_idea_database::current_schema(&session))
                    .ok()
            })
        });
        cx.spawn(async move |this, cx| {
            let schema = task.await;
            let _ = this.update(cx, |this, cx| {
                this.sql_catalogs.entry(id).or_default().schema = schema;
                cx.notify();
            });
        })
        .detach();
    }

    /// The bar above a `.sql` editor: run button and data source with its schema (SPEC-0192
    /// behaviour 3).
    pub(super) fn sql_toolbar(&self, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        if self.is_store_console() {
            return self.store_toolbar(cx);
        }
        let path = self.active_path()?;
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            return None;
        }
        let p = Palette::current();
        let fresh = self
            .sql_toolbar_cache
            .borrow()
            .as_ref()
            .and_then(|(at, when, profile)| {
                (*at == path && when.elapsed() < Duration::from_millis(500))
                    .then(|| profile.clone())
            });
        let connection = match fresh {
            Some(profile) => profile,
            None => {
                let profile = self.console_connection(cx);
                *self.sql_toolbar_cache.borrow_mut() =
                    Some((path, std::time::Instant::now(), profile.clone()));
                profile
            }
        };
        let label = match connection {
            Some(profile) => {
                let schema = self
                    .sql_catalogs
                    .get(&profile.id)
                    .and_then(|c| c.schema.clone());
                crate::sql_editor_model::toolbar_label(&profile.name, schema.as_deref())
            }
            None => t!("sql-no-data-source"),
        };
        let button = |id: &'static str| {
            div()
                .id(id)
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.toolbar_hover)))
        };
        Some(
            div()
                .id("sql-toolbar")
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(px(28.))
                .px_2()
                .border_b_1()
                .border_color(c(p.separator))
                .text_sm()
                .child(
                    button("sql-run")
                        .text_color(c(p.success_text))
                        .child("▶")
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(e) = this.active_editor() {
                                window.focus(&e.read(cx).focus(), cx);
                                this.execute_sql(window, cx);
                            }
                        })),
                )
                // SPEC-0093 v3 behaviour 12: ■ cancels the running statement.
                .child({
                    // SPEC-0110 v5 behaviour 12: also a running comparison.
                    let reading = self.db_read.is_some();
                    let on = self.console_cancellable() || reading;
                    button("sql-cancel")
                        .tip(declared!(SQL_TOOLBAR, "sql-cancel"))
                        .text_color(c(if on { p.error_text } else { p.ui_dim }))
                        .child("■")
                        .when(on, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                if reading {
                                    this.cancel_comparison(cx);
                                } else {
                                    this.cancel_console(cx);
                                }
                            }))
                        })
                })
                .child(
                    button("sql-data-source")
                        .text_color(c(p.ui_dim))
                        .child(label)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.choose_data_source(window, cx)),
                        ),
                )
                // SPEC-0093 v3 behaviours 9–11: transaction mode, Commit and Rollback.
                .child({
                    let (manual, applied) = self.console_mode(cx);
                    button("sql-tx")
                        .tip(declared!(SQL_TOOLBAR, "sql-tx"))
                        .child(crate::console_session::tx_label(manual, applied))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_console_manual(!manual, window, cx)
                        }))
                })
                .when(self.console_transaction().1 > 0, |d| {
                    d.child(
                        button("sql-commit")
                            .tip(declared!(SQL_TOOLBAR, "sql-commit"))
                            .text_color(c(p.success_text))
                            .child(String::from(protected!("sql-asks-commit")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.finish_console_transaction(true, window, cx)
                            })),
                    )
                    .child(
                        button("sql-rollback")
                            .tip(declared!(SQL_TOOLBAR, "sql-rollback"))
                            .child(String::from(protected!("sql-asks-rollback")))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.finish_console_transaction(false, window, cx)
                            })),
                    )
                })
                // SPEC-0093 v3 behaviour 13: the connection's query history.
                .child(
                    button("sql-history")
                        .tip(declared!(SQL_TOOLBAR, "sql-history"))
                        .relative()
                        .child(t!("sql-history"))
                        .on_menu_click(
                            self.history_open(),
                            cx.listener(|this, _, _, cx| this.toggle_history(cx)),
                        )
                        .when(self.history_open(), |d| {
                            let entries = self.history_entries();
                            d.child(gpui::deferred(
                                div()
                                    .id("sql-history-popup")
                                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                        if this.close_popup(Popup::SqlHistory) {
                                            cx.notify();
                                        }
                                    }))
                                    .occlude()
                                    .semantics(
                                        Semantics::new(Role::Menu)
                                            .name(t!("sql-query-history"))
                                            .test_id("sql-history-menu"),
                                    )
                                    .absolute()
                                    .top(px(24.))
                                    .left_0()
                                    .w(px(520.))
                                    .max_h(px(320.))
                                    .overflow_y_scroll()
                                    .p_1()
                                    .bg(c(p.popup))
                                    .border_1()
                                    .border_color(c(p.popup_border))
                                    .rounded(px(6.))
                                    .when(entries.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .px_2()
                                                .text_color(c(p.ui_muted))
                                                .child(t!("sql-history-empty")),
                                        )
                                    })
                                    .children(entries.into_iter().enumerate().map(|(i, e)| {
                                        div()
                                            .id(("sql-history-row", i))
                                            .px_2()
                                            .h(px(22.))
                                            .flex()
                                            .items_center()
                                            .rounded(px(4.))
                                            .hover(|s| s.bg(c(p.tree_hover)))
                                            .when(!e.ok, |d| d.text_color(c(p.error_text)))
                                            .child(crate::console_session::history_line(&e.sql))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.pick_history(i, window, cx)
                                            }))
                                    })),
                            ))
                        }),
                ),
        )
    }

    /// Whether the active console runs in Manual mode, and how many statements its open transaction
    /// holds (`SPEC-0093` v3 behaviour 9).
    pub fn console_transaction(&self) -> (bool, usize) {
        self.active_path()
            .and_then(|p| self.console_sessions.get(&p))
            .map_or((false, 0), |cs| (true, cs.applied))
    }

    /// Whether the console `path` of `profile` goes to Manual at its next run: its connection has
    /// Auto-commit off, it has no session yet and was not switched to Auto by hand (`SPEC-0093` v7
    /// behaviour 10).
    pub(super) fn starts_manual(
        &self,
        path: &Path,
        profile: &ferris_idea_database::ConnectionProfile,
    ) -> bool {
        !profile.options.auto_commit
            && !self.console_sessions.contains_key(path)
            && !self.console_auto.contains(path)
    }

    /// The mode the active console's Tx button shows: Manual also before the first run of a
    /// connection that starts its consoles in Manual (`SPEC-0093` v7 behaviour 10).
    pub fn console_mode(&self, cx: &gpui::App) -> (bool, usize) {
        let (manual, applied) = self.console_transaction();
        let pending = self.active_path().is_some_and(|path| {
            self.console_connection(cx)
                .is_some_and(|p| self.starts_manual(&path, &p))
        });
        (manual || pending, applied)
    }

    /// Switches the active console to Manual (its own session, one transaction until Commit or
    /// Rollback) or back to Auto; leaving Manual with an open transaction rolls it back and says
    /// so in Output (`SPEC-0093` v3 behaviours 9–11).
    pub fn set_console_manual(
        &mut self,
        manual: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.active_path() else {
            return;
        };
        if manual {
            self.console_auto.remove(&path);
            if !self.console_sessions.contains_key(&path)
                && let Some(profile) = self.console_connection(cx)
            {
                self.console_sessions
                    .insert(path, crate::console_session::ConsoleSession::open(profile));
            }
        } else {
            // Stays Auto although its connection starts consoles in Manual (v7 behaviour 10).
            self.console_auto.insert(path.clone());
            if let Some(cs) = self.console_sessions.remove(&path)
                && cs.begun
            {
                let line = t!("sql-rolled-back-auto", n = cs.applied);
                // Dropping the session closes the connection; the database rolls back.
                drop(cs);
                let view = self.ensure_services(window, cx);
                view.update(cx, |v, cx| v.log(line, false, cx));
            }
        }
        cx.notify();
    }

    /// Commit or Rollback of the active console's open transaction (`SPEC-0093` v3 behaviour 10);
    /// the console stays in Manual and the next run starts a new transaction.
    pub fn finish_console_transaction(
        &mut self,
        commit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(cs) = self.console_sessions.get_mut(&path) else {
            return;
        };
        if !cs.begun {
            return;
        }
        let n = cs.applied;
        cs.begun = false;
        cs.applied = 0;
        let sql = if commit { "COMMIT" } else { "ROLLBACK" };
        let rx = cs
            .worker
            .run(move |rt, s| crate::table_session::execute(rt, s, sql));
        let view = self.ensure_services(window, cx);
        let task = cx.background_executor().spawn(async move { rx.recv() });
        cx.spawn(async move |_, cx| {
            let line = match task.await {
                Ok(Ok(())) if commit => (t!("sql-committed", n = n), false),
                Ok(Ok(())) => (t!("sql-rolled-back", n = n), false),
                Ok(Err(e)) => (
                    t!("sql-failed", sql = sql.to_string(), error = e.to_string()),
                    true,
                ),
                Err(_) => (t!("sql-session-ended"), true),
            };
            view.update(cx, |v, cx| v.log(line.0, line.1, cx));
        })
        .detach();
        cx.notify();
    }

    /// Whether a console statement runs that can be cancelled (`SPEC-0093` v3 behaviour 12).
    pub fn console_cancellable(&self) -> bool {
        self.store_console_stoppable()
            || self
                .console_cancel
                .as_ref()
                .is_some_and(|s| s.lock().is_ok_and(|h| h.is_some()))
    }

    /// Cancels the running console statement (`SPEC-0093` v3 behaviour 12): the database ends it
    /// with its own error, which Output shows.
    pub fn cancel_console(&mut self, cx: &mut Context<Self>) {
        if self.stop_store_console() {
            cx.notify();
            return;
        }
        let handle = self
            .console_cancel
            .as_ref()
            .and_then(|s| s.lock().ok().and_then(|h| h.clone()));
        let Some(handle) = handle else {
            return;
        };
        self.set_answer(StatusAnswer::outcome(t!("sql-cancelling")), cx);
        let rx = crate::console_session::cancel_in_background(handle);
        let task = cx.background_executor().spawn(async move { rx.recv() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let answer = match result {
                    Ok(Ok(())) => StatusAnswer::outcome(t!("sql-cancel-sent")),
                    Ok(Err(e)) => {
                        let said = t!("sql-cancel-failed-why", error = e.to_string());
                        StatusAnswer::failure(said)
                    }
                    Err(_) => StatusAnswer::failure(t!("sql-cancel-failed")),
                };
                this.set_answer(answer, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Notes that `statements` of connection `id` ran (`SPEC-0093` v3 behaviour 13) and writes the
    /// history file off the UI thread. Statements with a password are never kept (IMP-0372).
    /// `timed` holds, in order, whether each statement that ran succeeded and its run time in
    /// milliseconds (`SPEC-0351` v5 behaviour 33); the others are noted with `ok` and no time.
    pub(super) fn record_history(
        &mut self,
        id: &str,
        statements: &[String],
        timed: &[(bool, u64)],
        ok: bool,
        cx: &mut Context<Self>,
    ) {
        let file = ferris_idea_database::history_file(&self.root, id);
        let history = self.sql_history.entry(id.to_owned()).or_insert_with(|| {
            file.as_deref()
                .map(ferris_idea_database::QueryHistory::load)
                .unwrap_or_default()
        });
        let at = crate::console_session::now_secs();
        let mut changed = false;
        for (i, s) in statements.iter().enumerate() {
            let (ok, ms) = timed.get(i).map_or((ok, None), |&(ok, ms)| (ok, Some(ms)));
            changed |= history.record_timed(s, ok, at, ms);
        }
        if let (true, Some(file)) = (changed, file) {
            let copy = history.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = copy.save(&file);
                })
                .detach();
        }
    }

    /// The history entries the popup shows, newest first (`SPEC-0093` v3 behaviour 13).
    pub fn history_entries(&self) -> Vec<ferris_idea_database::HistoryEntry> {
        let Some(popup) = &self.history_popup else {
            return Vec::new();
        };
        self.sql_history
            .get(&popup.connection)
            .map(|h| h.search(&popup.query).into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Whether the history popup is open.
    pub fn history_open(&self) -> bool {
        self.history_popup.is_some()
    }

    /// Closes the history popup (`SPEC-0093` v4 behaviour 15).
    pub(crate) fn close_history(&mut self) {
        self.history_popup = None;
    }

    /// Opens or closes the query history of the active console's connection (`SPEC-0093` v3
    /// behaviour 13).
    pub fn toggle_history(&mut self, cx: &mut Context<Self>) {
        if self.history_popup.take().is_some() {
            cx.notify();
            return;
        }
        let Some(profile) = self.console_connection(cx) else {
            return;
        };
        let root = self.root.clone();
        self.sql_history
            .entry(profile.id.clone())
            .or_insert_with(|| {
                ferris_idea_database::history_file(&root, &profile.id)
                    .map(|f| ferris_idea_database::QueryHistory::load(&f))
                    .unwrap_or_default()
            });
        self.history_popup = Some(crate::console_session::HistoryPopup {
            connection: profile.id,
            ..Default::default()
        });
        cx.notify();
    }

    /// Puts history entry `i` of the shown list at the caret of the active editor and closes the
    /// popup (`SPEC-0093` v3 behaviour 13).
    pub fn pick_history(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.history_entries().get(i).cloned() else {
            return;
        };
        self.history_popup = None;
        if let Some(e) = self.active_editor() {
            e.update(cx, |e, cx| {
                let c = e.state.carets.primary();
                let range = c.anchor.min(c.head)..c.anchor.max(c.head);
                e.replace_ranges(&[(range, entry.sql.clone())], cx);
            });
            window.focus(&e.read(cx).focus(), cx);
        }
        cx.notify();
    }

    /// The text of the toolbar of the active `.sql` editor, for the self-test.
    pub fn sql_toolbar_label(&self, cx: &gpui::App) -> Option<String> {
        let profile = self.console_connection(cx)?;
        let schema = self
            .sql_catalogs
            .get(&profile.id)
            .and_then(|c| c.schema.clone());
        Some(crate::sql_editor_model::toolbar_label(
            &profile.name,
            schema.as_deref(),
        ))
    }

    /// Inspects the active `.sql` file now (self-test: text set without typing).
    pub fn inspect_active_sql(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.active_path() {
            self.inspect_sql_file(&path, false, cx);
        }
    }

    /// Runs the SQL inspections on an open `.sql` file with its data source's schema and shows the
    /// problems and the unsafe-change warnings in the editor (SPEC-0192 behaviour 7); with `later`,
    /// 400 ms after the last edit.
    pub(super) fn inspect_sql_file(&mut self, path: &Path, later: bool, cx: &mut Context<Self>) {
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            return;
        }
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        let profile = self
            .sql_file_connection(path)
            .or_else(|| self.console_connection(cx));
        let generation = self
            .sql_inspect_generation
            .entry(path.to_path_buf())
            .or_default();
        *generation += 1;
        let mine = *generation;
        let path = path.to_path_buf();
        let cached = profile
            .as_ref()
            .and_then(|p| self.sql_schemas.get(&p.id).cloned());
        let read_at = profile
            .as_ref()
            .map(|p| self.sql_schema_generations.of(&p.id));
        cx.spawn(async move |this, cx| {
            if later {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
            }
            let tables = match (&profile, cached) {
                (_, Some(t)) => Some(t),
                (Some(p), None) => {
                    let p = p.clone();
                    cx.background_executor()
                        .spawn(async move { read_tables(&p) })
                        .await
                }
                (None, None) => None,
            };
            let _ = this.update(cx, |this, cx| {
                if this.sql_inspect_generation.get(&path) != Some(&mine) {
                    return;
                }
                // Read before a refresh of the connection (SPEC-0192 v3 behaviour 11): neither
                // shown nor kept; the refresh inspects the file again.
                if let (Some(p), Some(then)) = (&profile, read_at)
                    && !this.sql_schema_generations.is_current(&p.id, then)
                {
                    return;
                }
                let dialect = profile
                    .as_ref()
                    .map_or(ferris_idea_database::Dialect::PostgreSql, |p| p.dialect);
                // Comments are coloured in the file's dialect (SPEC-0005 v5 behaviour 19).
                let colours = profile
                    .as_ref()
                    .map(|p| p.dialect)
                    .or_else(|| ferris_idea_database::file_dialect(&path))
                    .unwrap_or(ferris_idea_database::Dialect::PostgreSql);
                editor.update(cx, |e, cx| e.set_sql_dialect(Some(colours), cx));
                if let (Some(p), Some(t)) = (&profile, &tables) {
                    this.sql_schemas
                        .entry(p.id.clone())
                        .or_insert_with(|| t.clone());
                }
                let tables = tables.unwrap_or_default();
                let text = editor.read(cx).state.buffer.text();
                let problems = ferris_idea_database::inspect(&text, dialect, &tables);
                let found: Vec<_> = problems
                    .iter()
                    .map(|p| {
                        let severity = match p.severity {
                            ferris_idea_database::Severity::Error => {
                                crate::diagnostics_model::Severity::Error
                            }
                            ferris_idea_database::Severity::Warning => {
                                crate::diagnostics_model::Severity::Warning
                            }
                        };
                        (p.start..p.end, severity, p.message.clone())
                    })
                    .collect();
                let notes = crate::sql_editor_model::warning_notes(&text, &problems, dialect);
                editor.update(cx, |e, cx| {
                    e.set_tool_problems("SQL", &text, &found, cx);
                    e.set_line_notes("inspection", notes, cx);
                });
            });
        })
        .detach();
    }

    /// Inspects the open `.sql` files of connection `id` (all with `None`) again after a refresh
    /// (`SPEC-0192` v3 behaviour 11).
    pub(super) fn inspect_after_refresh(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let open: Vec<(PathBuf, Option<String>)> = self
            .editors
            .keys()
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sql")))
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .map(|p| {
                let id = self
                    .sql_file_connection(&p)
                    .or_else(|| self.console_connection(cx))
                    .map(|c| c.id);
                (p, id)
            })
            .collect();
        for path in crate::sql_editor_model::files_to_inspect(&open, id) {
            self.inspect_sql_file(&path, false, cx);
        }
    }

    /// The statements of the active `.sql` editor that Explain takes, with the console's connection
    /// (SPEC-0093 behaviours 1–2, SPEC-0110 v6 behaviour 15) and why a selection was set aside;
    /// `None` with the reason in the status bar.
    pub(super) fn sql_at_caret(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<(
        ferris_idea_database::ConnectionProfile,
        Vec<ferris_idea_database::Statement>,
        Option<String>,
    )> {
        let is_sql = self
            .active_path()
            .as_ref()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"));
        let editor = self.active_editor().filter(|_| is_sql);
        let Some(editor) = editor else {
            self.set_answer(StatusAnswer::outcome(t!("sql-need-file")), cx);
            return None;
        };
        let Some(profile) = self.console_connection(cx) else {
            self.set_answer(StatusAnswer::outcome(t!("sql-need-connection")), cx);
            return None;
        };
        let (text, selection, caret) = {
            let e = editor.read(cx);
            let c = e.state.carets.primary();
            (e.state.buffer.text(), c.range(), c.head)
        };
        let byte = |chars: usize| {
            text.char_indices()
                .nth(chars)
                .map_or(text.len(), |(b, _)| b)
        };
        // SPEC-0110 v6 behaviour 15: a selection counts only when it is made of whole statements.
        let (statements, note) = crate::sql_console_model::statements_to_explain(
            &text,
            byte(selection.start)..byte(selection.end),
            byte(caret),
            profile.dialect,
        );
        Some((profile, statements, note))
    }

    /// Shows the plan of the statement at the caret in the Services window (`Sql.ExplainPlan`,
    /// `Sql.ExplainAnalyze`, SPEC-0110 behaviours 1–2).
    pub fn explain_plan(&mut self, analyze: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.services.as_ref().is_some_and(|s| s.read(cx).running()) {
            return;
        }
        let Some((profile, statements, note)) = self.sql_at_caret(cx) else {
            return;
        };
        if statements.is_empty()
            && let Some(note) = note
        {
            self.status = Some(note);
            cx.notify();
            return;
        }
        let [statement] = statements.as_slice() else {
            self.set_answer(
                StatusAnswer::outcome(t!("sql-explain-one", n = statements.len())),
                cx,
            );
            return;
        };
        let sql = statement.text.clone();
        if note.is_some() {
            self.status = note;
        }
        let view = self.ensure_services(window, cx);
        view.update(cx, |v, cx| v.start(&profile.name, cx));
        self.show_services = true;
        cx.notify();
        // SPEC-0110 v5 behaviour 12: the SQL toolbar's Cancel ends the statement being explained.
        let slot = crate::console_session::CancelSlot::default();
        self.console_cancel = Some(slot.clone());
        let task = cx
            .background_executor()
            .spawn(async move { run_explain(&profile, &sql, analyze, Some(slot)) });
        cx.spawn(async move |this, cx| {
            let run = task.await;
            let _ = this.update(cx, |this, cx| {
                this.console_cancel = None;
                if let Some(v) = &this.services {
                    v.update(cx, |v, cx| v.finish(run, cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Compares the console's connection with another one of the same dialect (`Sql.CompareSchemas`,
    /// SPEC-0110 behaviour 3): always through a popup, also with one candidate (v3).
    pub fn compare_schemas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.console_connection(cx);
        self.compare_schemas_of(source, window, cx);
    }

    /// Compare Schemas with `source` as the source, e.g. the connection of the row selected in the
    /// Database window (`SPEC-0110` v5 behaviour 9).
    pub fn compare_schemas_of(
        &mut self,
        source: Option<ferris_idea_database::ConnectionProfile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = source else {
            self.set_answer(StatusAnswer::outcome(t!("sql-need-connection")), cx);
            return;
        };
        // SPEC-0110 v7 behaviour 16: where a connection's schemas can be compared, its schemas are
        // listed first, in the background; elsewhere the comparison stays between connections.
        if !crate::db_compare_model::schemas_comparable(source.dialect) {
            self.compare_choose_target(CompareSide::current(source), Vec::new(), window, cx);
            return;
        }
        self.set_answer(
            StatusAnswer::outcome(t!("compare-reading-schemas", connection = &source.name)),
            cx,
        );
        let p = source.clone();
        let task = cx
            .background_executor()
            .spawn(async move { schemas_of(&p) });
        cx.spawn_in(window, async move |this, cx| {
            let schemas = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let schemas = this.listed_schemas(&source, schemas, cx);
                if schemas.len() < 2 {
                    this.compare_choose_target(CompareSide::current(source), schemas, window, cx);
                    return;
                }
                // The source's schema, the current one first.
                let title = t!("compare-schema-of", connection = &source.name);
                let names = schemas.clone();
                this.revision_popup(
                    title,
                    names,
                    std::rc::Rc::new(move |this, i, window, cx| {
                        let side = side_in(&source, &schemas, i);
                        this.compare_choose_target(side, schemas.clone(), window, cx);
                    }),
                    window,
                    cx,
                );
            });
        })
        .detach();
    }

    /// The schemas a listing of `profile` found, the current one first; a failed listing offers the
    /// current schema alone and says why (`SPEC-0110` v7 behaviour 16).
    pub(super) fn listed_schemas(
        &mut self,
        profile: &ferris_idea_database::ConnectionProfile,
        listed: Result<Vec<ferris_idea_database::SchemaInfo>, String>,
        cx: &mut Context<Self>,
    ) -> Vec<String> {
        match listed {
            Ok(mut schemas) => {
                self.status = None;
                schemas.sort_by_key(|s| !s.current);
                schemas.into_iter().map(|s| s.name).collect()
            }
            Err(e) => {
                self.set_answer(
                    StatusAnswer::failure(t!(
                        "compare-not-listed",
                        connection = &profile.name,
                        error = e.to_string()
                    )),
                    cx,
                );
                Vec::new()
            }
        }
    }

    /// The second popup: the target connection, the source's own one first when it has another
    /// schema (`SPEC-0110` v3 behaviour 3, v7 behaviour 16). `schemas` are the source connection's,
    /// the current one first.
    pub(super) fn compare_choose_target(
        &mut self,
        source: CompareSide,
        schemas: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::db_compare_model::{CompareTarget, nothing_to_compare, target_choices};
        let profiles = ferris_idea_database::load_profiles(&self.root).unwrap_or_default();
        let choices = target_choices(&profiles, &source.profile, schemas.len() > 1);
        if choices.is_empty() {
            self.status = Some(nothing_to_compare(&source.profile));
            cx.notify();
            return;
        }
        // SPEC-0110 v3 behaviour 3 (D13): always ask, also for a single candidate, so the target
        // is never taken behind the user's back.
        let title = t!("compare-with", source = source.label().to_string());
        let names = choices.iter().map(|(l, _)| l.clone()).collect();
        self.revision_popup(
            title,
            names,
            std::rc::Rc::new(
                move |this, i, window, cx| match choices.get(i).map(|c| &c.1) {
                    Some(CompareTarget::OwnConnection) => {
                        // The other schemas of the same connection; the source's is left out.
                        let own = source.schema.clone().or_else(|| schemas.first().cloned());
                        let others: Vec<String> = schemas
                            .iter()
                            .filter(|s| Some(*s) != own.as_ref())
                            .cloned()
                            .collect();
                        this.compare_choose_schema(
                            source.clone(),
                            source.profile.clone(),
                            schemas.first().cloned(),
                            others,
                            window,
                            cx,
                        );
                    }
                    Some(CompareTarget::Connection(target)) => {
                        let target = (**target).clone();
                        let source = source.clone();
                        if !crate::db_compare_model::schemas_comparable(target.dialect) {
                            this.run_compare(source, CompareSide::current(target), window, cx);
                            return;
                        }
                        let p = target.clone();
                        let task = cx
                            .background_executor()
                            .spawn(async move { schemas_of(&p) });
                        cx.spawn_in(window, async move |this, cx| {
                            let listed = task.await;
                            let _ = this.update_in(cx, |this, window, cx| {
                                let schemas = this.listed_schemas(&target, listed, cx);
                                let current = schemas.first().cloned();
                                this.compare_choose_schema(
                                    source, target, current, schemas, window, cx,
                                );
                            });
                        })
                        .detach();
                    }
                    None => {}
                },
            ),
            window,
            cx,
        );
    }

    /// The third popup: the schema of `target` among `schemas` (`current` is the connection's
    /// current one), asked only when there is more than one (`SPEC-0110` v7 behaviour 16).
    pub(super) fn compare_choose_schema(
        &mut self,
        source: CompareSide,
        target: ferris_idea_database::ConnectionProfile,
        current: Option<String>,
        schemas: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let side = move |name: Option<&String>| CompareSide {
            profile: target.clone(),
            schema: name.filter(|n| Some(*n) != current.as_ref()).cloned(),
            object: None,
        };
        match schemas.len() {
            0 => self.run_compare(source, side(None), window, cx),
            1 => self.run_compare(source, side(schemas.first()), window, cx),
            _ => {
                let title = t!(
                    "compare-schema-with",
                    connection = side(None).profile.name.to_string()
                );
                let names = schemas.clone();
                self.revision_popup(
                    title,
                    names,
                    std::rc::Rc::new(move |this, i, window, cx| {
                        this.run_compare(source.clone(), side(schemas.get(i)), window, cx);
                    }),
                    window,
                    cx,
                );
            }
        }
    }

    /// Compares the table or view selected in the Database window with one other object
    /// (`Sql.CompareObjects`, Compare With…; `SPEC-0110` v12 behaviour 18): popups ask for the
    /// target connection, its schema and the object.
    pub fn compare_objects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.database.as_ref().and_then(|d| {
            let d = d.read(cx);
            d.selected_profile().zip(d.selected_table())
        });
        let Some((source, object)) = selected else {
            self.set_answer(StatusAnswer::outcome(t!("compare-select-object")), cx);
            return;
        };
        let profiles = ferris_idea_database::load_profiles(&self.root).unwrap_or_default();
        let targets: Vec<ferris_idea_database::ConnectionProfile> =
            crate::db_compare_model::object_targets(&profiles, &source)
                .into_iter()
                .cloned()
                .collect();
        let names = targets
            .iter()
            .map(|p| {
                if p.name == source.name {
                    t!("compare-this-connection", connection = &p.name)
                } else {
                    crate::db_compare_model::target_label(p)
                }
            })
            .collect();
        let side = CompareSide::current(source).with_object(object.clone());
        self.revision_popup(
            t!("compare-object-of", source = side.label().to_string()),
            names,
            std::rc::Rc::new(move |this, i, window, cx| {
                let Some(target) = targets.get(i).cloned() else {
                    return;
                };
                this.compare_object_schema(side.clone(), target, window, cx);
            }),
            window,
            cx,
        );
    }

    /// Compare With…: the target's schema, when it has more than one (`SPEC-0110` v12 behaviour
    /// 18; the source's schema is offered too).
    pub(super) fn compare_object_schema(
        &mut self,
        source: CompareSide,
        target: ferris_idea_database::ConnectionProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !crate::db_compare_model::schemas_comparable(target.dialect) {
            self.compare_object_choose(source, CompareSide::current(target), window, cx);
            return;
        }
        let p = target.clone();
        let task = cx
            .background_executor()
            .spawn(async move { schemas_of(&p) });
        cx.spawn_in(window, async move |this, cx| {
            let listed = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let schemas = this.listed_schemas(&target, listed, cx);
                if schemas.len() < 2 {
                    this.compare_object_choose(source, CompareSide::current(target), window, cx);
                    return;
                }
                let title = t!("compare-schema-with", connection = &target.name);
                let names = schemas.clone();
                this.revision_popup(
                    title,
                    names,
                    std::rc::Rc::new(move |this, i, window, cx| {
                        let side = side_in(&target, &schemas, i);
                        this.compare_object_choose(source.clone(), side, window, cx);
                    }),
                    window,
                    cx,
                );
            });
        })
        .detach();
    }

    /// Compare With…: the object of `target` of the source object's kind, one of the same name
    /// first (`SPEC-0110` v12 behaviour 18).
    pub(super) fn compare_object_choose(
        &mut self,
        source: CompareSide,
        target: CompareSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(object) = source.object.clone() else {
            return;
        };
        self.set_answer(
            StatusAnswer::outcome(t!(
                "compare-reading-tables",
                target = target.label().to_string()
            )),
            cx,
        );
        let (s, t) = (source.clone(), target.clone());
        let task = cx.background_executor().spawn(async move {
            let read = |side: &CompareSide| {
                let mut p = side.profile.clone();
                p.read_only = true;
                let schema = side.schema.clone();
                connect(&p).and_then(|(rt, session)| {
                    rt.block_on(ferris_idea_database::introspect_schema(
                        &session,
                        schema.as_deref(),
                    ))
                    .map_err(|e| format!("{}: {e}", side.label()))
                })
            };
            let kind = read(&s)?
                .into_iter()
                .find(|x| x.name == object)
                .map(|x| x.kind)
                .ok_or_else(|| {
                    t!(
                        "compare-object-gone",
                        object = object.to_string(),
                        source = s.label().to_string()
                    )
                })?;
            let same = s.profile.id == t.profile.id && s.schema == t.schema;
            let tables = read(&t)?;
            Ok::<_, String>(crate::db_compare_model::object_choices(
                &tables, &kind, &object, same,
            ))
        });
        cx.spawn_in(window, async move |this, cx| {
            let choices = task.await;
            let _ = this.update_in(cx, |this, window, cx| match choices {
                Err(e) => {
                    this.status = Some(e);
                    cx.notify();
                }
                Ok(names) if names.is_empty() => {
                    this.set_answer(
                        StatusAnswer::outcome(t!(
                            "compare-no-other",
                            target = target.label().to_string()
                        )),
                        cx,
                    );
                }
                Ok(names) => {
                    this.status = None;
                    let title = t!("compare-with", source = source.label().to_string());
                    let list = names.clone();
                    this.revision_popup(
                        title,
                        list,
                        std::rc::Rc::new(move |this, i, window, cx| {
                            if let Some(name) = names.get(i) {
                                let side = target.clone().with_object(name.clone());
                                this.run_compare(source.clone(), side, window, cx);
                            }
                        }),
                        window,
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    /// Draws the connection or the table selected in the Database window, with its neighbours, as an
    /// ER diagram over the editor area (`Sql.ShowErDiagram`, ⌥⇧⌘U; SPEC-0111 behaviour 1).
    pub fn show_er_diagram(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(profile) = self.console_connection(cx) else {
            self.set_answer(StatusAnswer::outcome(t!("sql-need-connection")), cx);
            return;
        };
        let table = self
            .database
            .as_ref()
            .and_then(|d| d.read(cx).selected_table());
        self.set_answer(
            StatusAnswer::outcome(t!("compare-reading-schema", connection = &profile.name)),
            cx,
        );
        let read = self.start_db_read(DbRead::Diagram);
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            let mut p = profile.clone();
            p.read_only = true;
            // Tables and view definitions (SPEC-0111 v2 behaviour 6).
            let (tables, views) = connect(&p).and_then(|(rt, session)| {
                rt.block_on(async {
                    let tables = ferris_idea_database::introspect(&session).await?;
                    let views = ferris_idea_database::view_definitions(&session).await?;
                    Ok::<_, ferris_idea_database::DbError>((tables, views))
                })
                .map_err(|e| format!("{}: {e}", p.name))
            })?;
            let names = table.map(|t| vec![t]);
            ferris_idea_database::er_model_with_views(&tables, &views, names.as_deref(), 1)
                .map(|m| (p.name, m))
                .map_err(|e| e.to_string())
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Given up meanwhile (SPEC-0111 v5 behaviour 14): nothing opens.
                if !this.finish_db_read(read) {
                    return;
                }
                match result {
                    Ok((name, model)) => {
                        this.status = None;
                        let root = this.root.clone();
                        let view = cx.new(|cx| crate::ErView::new(name, model, root, cx));
                        this.show_er_view(view, window, cx);
                    }
                    Err(e) => this.status = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks to include every destructive statement of the Schema Diff tab; the tab then shows the
    /// confirmation naming what is lost (`Sql.IncludeDestructiveChanges`, SPEC-0110 v2 behaviour 7).
    ///
    /// The Schema Diff tab is brought to the front and the Services window takes the keyboard, so
    /// the question is on screen and Enter and Escape answer it from wherever the action was
    /// called (v4 behaviour 7; hand test 121).
    pub fn include_destructive_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let has = self
            .services
            .as_ref()
            .is_some_and(|s| s.read(cx).schema_diff().is_some_and(|t| t.choice.is_some()));
        if !has {
            self.set_answer(StatusAnswer::outcome(t!("compare-first-action")), cx);
            return;
        }
        self.show_services = true;
        if let Some(s) = &self.services {
            let asks = s.update(cx, |s, cx| {
                s.change_migration(|c| c.include_all(), cx);
                s.show_schema_diff(cx);
                s.confirming_migration()
            });
            if asks {
                window.focus(&s.read(cx).focus(), cx);
            }
        }
        cx.notify();
    }

    /// Shows `view` (an ER or a dependency diagram) over the editor area, focused; Escape closes it.
    pub(super) fn show_er_view(
        &mut self,
        view: Entity<crate::ErView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._er_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::ErEvent, window, cx| {
                match event {
                    crate::ErEvent::Close => {
                        this.er = None;
                        this.focus_active(window, cx);
                    }
                    crate::ErEvent::Status(text) => {
                        this.status = Some(text.clone());
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.er = Some(view);
        cx.notify();
    }

    /// The ER diagram, if shown.
    pub fn er_view(&self) -> Option<Entity<crate::ErView>> {
        self.er.clone()
    }

    /// Whether the SQL editors have the schema of connection `id` cached (self-test of D31).
    pub fn sql_schema_cached(&self, id: &str) -> bool {
        self.sql_schemas.contains_key(id) || self.sql_catalogs.contains_key(id)
    }

    /// The target popup of Compare Schemas, if it is open.
    pub fn compare_popup(&self) -> Option<Entity<crate::ChoiceView>> {
        self.compare_targets.clone()
    }

    /// Reads both schemas in the background, shows the Schema Diff tab and writes the migration
    /// script (SPEC-0110 behaviours 4–5).
    pub(super) fn run_compare(
        &mut self,
        source: CompareSide,
        target: CompareSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.ensure_services(window, cx);
        view.update(cx, |v, cx| {
            v.start(&format!("{} ↔ {}", source.label(), target.label()), cx)
        });
        self.show_services = true;
        self.set_answer(
            StatusAnswer::outcome(t!(
                "compare-running",
                source = source.label().to_string(),
                target = target.label().to_string()
            )),
            cx,
        );
        self.last_compare = Some((source.clone(), target.clone()));
        let read = self.start_db_read(DbRead::Compare);
        cx.notify();
        let path =
            crate::db_compare_model::script_path(&self.root, &source.label(), &target.label());
        let file = path.clone();
        let target_id = target.profile.id.clone();
        let task = cx
            .background_executor()
            .spawn(async move { run_compare(&source, &target, &file) });
        cx.spawn(async move |this, cx| {
            let (run, written) = task.await;
            let _ = this.update(cx, |this, cx| {
                // Given up meanwhile (SPEC-0110 v5 behaviour 12): the result is thrown away.
                if !this.finish_db_read(read) {
                    return;
                }
                let written = written.and_then(|()| match &run.schema_diff {
                    Some(tab) => path
                        .parent()
                        .map_or(Ok(()), std::fs::create_dir_all)
                        .and_then(|()| std::fs::write(&path, &tab.script))
                        .map_err(|e| format!("{}: {e}", path.display())),
                    None => Ok(()),
                });
                let diffed = run.schema_diff.is_some();
                if let Some(v) = &this.services {
                    v.update(cx, |v, cx| v.finish(run, cx));
                }
                this.status = Some(match written {
                    Ok(()) => {
                        this.migration_script = Some(path.clone());
                        // The script runs on the target, whatever the Database window has selected
                        // (SPEC-0110 v8 behaviour 5, hand test 37 retest).
                        if diffed {
                            let _ = ferris_idea_database::bind_file(
                                &this.root,
                                &path,
                                Some(&target_id),
                            );
                        }
                        t!(
                            "compare-script",
                            path = path
                                .strip_prefix(&this.root)
                                .unwrap_or(&path)
                                .display()
                                .to_string()
                        )
                    }
                    Err(e) => e,
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Hands out the number of a schema read of `kind`; a running one is given up.
    pub(super) fn start_db_read(&mut self, kind: DbRead) -> u64 {
        self.db_reads += 1;
        self.db_read = Some((self.db_reads, kind));
        self.db_reads
    }

    /// Whether read `n` is still wanted; ends it.
    pub(super) fn finish_db_read(&mut self, n: u64) -> bool {
        if self.db_read.is_some_and(|(k, _)| k == n) {
            self.db_read = None;
            true
        } else {
            false
        }
    }

    /// Whether a comparison or a diagram's schema is being read (`SPEC-0110` v5 behaviour 12).
    pub fn reading_schemas(&self) -> bool {
        self.db_read.is_some()
    }

    /// Gives up the running comparison or diagram read (`Sql.CancelComparison`, `SPEC-0110` v5
    /// behaviour 12, `SPEC-0111` v5 behaviour 14): the Services window stops waiting and what the
    /// read still returns is thrown away. The scratch file of the comparison is not written.
    pub fn cancel_comparison(&mut self, cx: &mut Context<Self>) {
        match self.db_read.take() {
            None => {
                self.set_answer(StatusAnswer::outcome(t!("compare-none-running")), cx);
            }
            Some((_, DbRead::Diagram)) => {
                self.set_answer(StatusAnswer::outcome(t!("compare-diagram-cancelled")), cx);
            }
            Some((_, DbRead::Compare)) => {
                let mut run = ConsoleRun::default();
                run.output.push((t!("compare-cancelled"), true));
                run.failed = true;
                if let Some(v) = &self.services {
                    v.update(cx, |v, cx| v.finish(run, cx));
                }
                self.set_answer(StatusAnswer::outcome(t!("compare-cancelled")), cx);
            }
        }
        cx.notify();
    }

    /// Compares again with source and target exchanged (`Sql.SwapComparison`, `SPEC-0110` v5
    /// behaviour 13): both schemas are read again and the choice starts over.
    pub fn swap_comparison(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.last_compare.clone() {
            Some((source, target)) => self.run_compare(target, source, window, cx),
            None => {
                self.set_answer(StatusAnswer::outcome(t!("compare-first-action")), cx);
            }
        }
    }

    /// Opens the script of the last comparison (`Sql.OpenMigrationScript`, SPEC-0110 behaviour 5).
    pub fn open_migration_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.migration_script.clone() {
            Some(path) => self.open(&path, window, cx),
            None => {
                self.set_answer(StatusAnswer::outcome(t!("compare-first")), cx);
            }
        }
    }

    /// The migration script of the last comparison.
    pub fn migration_script(&self) -> Option<&Path> {
        self.migration_script.as_deref()
    }
}

/// Whether a statement succeeded and how long it ran in milliseconds (`SPEC-0351` v5 behaviour 33).
fn timing(outcome: &ferris_idea_database::Outcome, time: std::time::Duration) -> (bool, u64) {
    (
        !matches!(outcome, ferris_idea_database::Outcome::Error(_)),
        u64::try_from(time.as_millis()).unwrap_or(u64::MAX),
    )
}
