//! The console of a MongoDB or Redis store in the workbench (`SPEC-0310` behaviours 11 to 13): its
//! file and store, running the command at the caret on a session of its own, the question before a
//! command that asks, and stopping.

use ferris_idea_i18n::{protected, t};
use std::collections::VecDeque;

use ferris_idea_nosql::{
    ConsoleCommand, ConsoleReply, Stop, StoreError, StoreProfile, StoreWorker, System,
};

use super::*;
use crate::semantics::{AxAction, Reserved, Role, Semantics};
use crate::services_view::StorePage;

/// Documents per page (`SPEC-0311` behaviour 5).
pub(super) const PAGE: usize = 50;

/// The session of one console file.
pub(super) struct StoreConsole {
    pub(super) worker: StoreWorker,
    /// Ends the wait for the running command.
    pub(super) stop: Option<Stop>,
}

impl StoreConsole {
    /// A session of `store` that connects in the background with the first work.
    pub(super) fn of(store: StoreProfile) -> Self {
        Self {
            worker: StoreWorker::open(store, Box::new(ferris_idea_database::SystemStore)),
            stop: None,
        }
    }
}

/// The store shown above a console, and when it was read.
pub(super) type StoreToolbarCache =
    std::cell::RefCell<Option<(PathBuf, std::time::Instant, Option<StoreProfile>)>>;

/// A run under way: what is left to send and what came back so far.
struct StoreRun {
    path: PathBuf,
    store: StoreProfile,
    editor: Entity<EditorView>,
    left: VecDeque<ConsoleCommand>,
    done: ConsoleRun,
}

impl WorkbenchView {
    /// The active file when it is a store's console, with the system of its ending.
    fn active_store_console(&self) -> Option<(PathBuf, System)> {
        let path = self.active_path()?;
        let system = System::of_console(&path)?;
        Some((path, system))
    }

    pub(super) fn is_store_console(&self) -> bool {
        self.active_store_console().is_some()
    }

    /// The store the active console runs on.
    pub(super) fn active_console_store(&self) -> Option<StoreProfile> {
        let (path, _) = self.active_store_console()?;
        self.store_of_console(&path)
    }

    fn store_of_console(&self, path: &Path) -> Option<StoreProfile> {
        let stores = ferris_idea_nosql::load_stores(&self.root).ok()?;
        ferris_idea_nosql::console_store(&self.root, path, &stores)
    }

    /// Creates the next console of `store` and opens it (behaviour 11).
    pub fn create_store_console(
        &mut self,
        store: &StoreProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ferris_idea_nosql::create_store_console(&self.root, store) {
            Ok(path) => self.open(&path, window, cx),
            Err(e) => {
                self.set_answer(
                    StatusAnswer::failure(t!("sql-no-console", error = e.to_string())),
                    cx,
                );
            }
        }
    }

    /// Runs the command at the caret, or the selection, in the background (behaviour 12).
    pub(super) fn run_store_console(
        &mut self,
        editor: Entity<EditorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((path, system)) = self.active_store_console() else {
            return;
        };
        if self.services.as_ref().is_some_and(|s| s.read(cx).running()) {
            return;
        }
        let Some(store) = self.store_of_console(&path) else {
            self.choose_console_store(true, window, cx);
            return;
        };
        let (text, selection, caret) = {
            let e = editor.read(cx);
            let c = e.state.carets.primary();
            (e.state.buffer.text(), c.range(), c.head)
        };
        let commands = ferris_idea_nosql::console_commands(system, &text, selection, caret);
        if commands.is_empty() {
            self.set_answer(StatusAnswer::outcome(t!("sql-no-command")), cx);
            return;
        }
        self.status = None;
        self.close_unused_store_sessions(cx);
        // A console that was given another store starts a new session there.
        if self
            .store_consoles
            .get(&path)
            .is_none_or(|c| *c.worker.profile() != store)
        {
            self.store_consoles
                .insert(path.clone(), StoreConsole::of(store.clone()));
        }
        let view = self.ensure_services(window, cx);
        view.update(cx, |v, cx| v.start(&store.name, cx));
        self.show_services = true;
        let run = StoreRun {
            path,
            store,
            editor,
            left: commands.into(),
            done: ConsoleRun::default(),
        };
        self.next_store_command(run, false, window, cx);
    }

    /// Closes the sessions of consoles and of tabs that are no longer open.
    pub(super) fn close_unused_store_sessions(&mut self, cx: &gpui::App) {
        let open = &self.editors;
        let views = self.services.as_ref().map(|v| v.read(cx).store_sessions());
        let views = views.unwrap_or_default();
        self.store_consoles
            .retain(|path, _| open.contains_key(path) || views.contains(path));
    }

    /// Sends the next command of `run`, `confirmed` when its question was answered, or shows the
    /// results when none is left.
    fn next_store_command(
        &mut self,
        mut run: StoreRun,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        let Some(command) = run.left.front().map(|c| c.text.clone()) else {
            self.finish_store_run(run, cx);
            return;
        };
        let Some(console) = self.store_consoles.get_mut(&run.path) else {
            self.finish_store_run(run, cx);
            return;
        };
        let started = std::time::Instant::now();
        let sent = command.clone();
        let running = console.worker.run(move |session| {
            Box::pin(async move { session.run(&sent, 0, PAGE, confirmed).await })
        });
        console.stop = Some(running.stop);
        cx.spawn_in(window, async move |this, cx| {
            let reply = running.reply.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(c) = this.store_consoles.get_mut(&run.path) {
                    c.stop = None;
                }
                let reply =
                    reply.unwrap_or_else(|_| Err(StoreError::File(t!("sql-session-ended"))));
                if let Err(StoreError::Confirm(question)) = reply {
                    this.ask_store_command(run, question, window, cx);
                    return;
                }
                run.left.pop_front();
                let echo = ferris_idea_nosql::command_echo(run.store.system, &command);
                run.done
                    .output
                    .push((format!("{}> {echo}", run.store.name), false));
                run.done.ran += 1;
                let time = started.elapsed();
                match reply {
                    Ok(ConsoleReply::Documents {
                        documents,
                        page,
                        more,
                        pages,
                        database,
                        editable,
                    }) => {
                        let (columns, rows) = ferris_idea_nosql::grid(&documents);
                        let (n, ms) = (documents.len(), time.as_millis().to_string());
                        let line = if more && pages {
                            t!("sql-first-documents", n = n, ms = ms)
                        } else {
                            t!("sql-documents", n = n, ms = ms)
                        };
                        run.done.output.push((line, false));
                        run.done
                            .documents
                            .resize_with(run.done.results.len(), || None);
                        run.done.documents.push(Some(StorePage {
                            id: 0,
                            store: run.store.id.clone(),
                            console: run.path.clone(),
                            command: command.clone(),
                            database,
                            documents,
                            page,
                            more: more && pages,
                            pages,
                            collection: editable,
                            reading: false,
                            tree: Default::default(),
                            view: None,
                        }));
                        run.done.results.push(ResultSet {
                            columns,
                            rows,
                            time,
                            sql: command,
                        });
                    }
                    Ok(ConsoleReply::Text(text)) => run
                        .done
                        .output
                        .extend(text.lines().map(|l| (l.to_owned(), false))),
                    Err(e) => {
                        run.done.failed = true;
                        run.done.output.push((e.to_string(), true));
                        if !run.left.is_empty() {
                            let n = run.left.len();
                            let line = t!("sql-more-not-run", n = n);
                            run.done.output.push((line, false));
                            run.left.clear();
                        }
                    }
                }
                this.next_store_command(run, false, window, cx);
            });
        })
        .detach();
    }

    /// Completion in a store's console (behaviour 14): names over the console's session when it has
    /// one and nothing runs, else what is known without the server.
    pub(super) fn start_store_completion(
        &mut self,
        auto: bool,
        editor: Entity<EditorView>,
        path: PathBuf,
        system: System,
        cx: &mut Context<Self>,
    ) {
        let caret = editor.read(cx).caret();
        let Ok(text) = editor.read(cx).state.buffer.slice(0..caret) else {
            return;
        };
        let store = self.store_of_console(&path);
        let asked = self
            .store_consoles
            .get(&path)
            .filter(|c| c.stop.is_none() && store.as_ref() == Some(c.worker.profile()))
            .map(|c| {
                let text = text.clone();
                c.worker
                    .run_if_open(move |s| Box::pin(async move { s.complete(&text).await }))
            });
        cx.spawn(async move |this, cx| {
            let named = match asked {
                Some(asked) => asked.reply.await.ok().and_then(Result::ok),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                // Typed on, or gone elsewhere, while the names were read.
                let now = editor.read(cx);
                if this.active_path().as_ref() != Some(&path)
                    || now.caret() != caret
                    || now.state.buffer.slice(0..caret).ok().as_ref() != Some(&text)
                {
                    return;
                }
                let (typed, found) =
                    named.unwrap_or_else(|| ferris_idea_nosql::complete_offline(system, &text));
                let items = found
                    .into_iter()
                    .filter_map(|c| {
                        let insert = c.insert()?;
                        Some(ferris_idea_languages::insight::CompletionItem {
                            // The list takes this text for a snippet's.
                            insert: insert.replace('\\', "\\\\").replace('$', "\\$"),
                            label: c.label,
                            kind: Some(c.kind.into()),
                            detail: (!c.detail.is_empty()).then_some(c.detail),
                            ..Default::default()
                        })
                    })
                    .collect();
                this.show_completion(auto, path, caret - typed, Some(items), cx);
            });
        })
        .detach();
    }

    /// Reads another page for the documents of result tab `id` (behaviour 13), with the command and
    /// in the database that gave the first one.
    pub(super) fn read_store_page(&mut self, id: u64, page: usize, cx: &mut Context<Self>) {
        let Some(view) = self.services.clone() else {
            return;
        };
        let Some(shown) = view.read(cx).store_page(id).cloned() else {
            return;
        };
        if let Some(opened) = shown.view.clone() {
            self.read_store_view(shown, opened, page, cx);
            return;
        }
        let console = self
            .store_consoles
            .get_mut(&shown.console)
            .filter(|c| c.worker.profile().id == shown.store);
        let Some(console) = console else {
            let why = t!("sql-console-closed");
            view.update(cx, |v, cx| v.store_page_read(id, Err(why), cx));
            return;
        };
        let path = shown.console.clone();
        let running = console.worker.run(move |session| {
            Box::pin(async move {
                session
                    .page(&shown.command, &shown.database, page, PAGE)
                    .await
            })
        });
        console.stop = Some(running.stop);
        cx.spawn(async move |this, cx| {
            let reply = running.reply.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(c) = this.store_consoles.get_mut(&path) {
                    c.stop = None;
                }
                let reply = match reply {
                    Ok(Ok(ConsoleReply::Documents {
                        documents, more, ..
                    })) => Ok((documents, page, more)),
                    Ok(Ok(_)) => Err(t!("sql-no-documents")),
                    Ok(Err(e)) => Err(e.to_string()),
                    Err(_) => Err(t!("sql-session-ended")),
                };
                view.update(cx, |v, cx| v.store_page_read(id, reply, cx));
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows the question of the next command; "Cancel" is chosen first. What ran before stays run.
    fn ask_store_command(
        &mut self,
        run: StoreRun,
        question: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = run.editor.clone();
        let run = std::cell::RefCell::new(Some(run));
        self.sql_choice(
            Some(editor),
            question,
            vec![
                String::from(protected!("sql-asks-run")),
                String::from(protected!("sql-asks-cancel")),
            ],
            1,
            window,
            cx,
            move |this, i, window, cx| {
                let Some(mut run) = run.borrow_mut().take() else {
                    return;
                };
                if i == Some(0) {
                    this.next_store_command(run, true, window, cx);
                    return;
                }
                let n = run.left.len();
                let line = t!("sql-commands-not-run", n = n);
                run.done.output.push((line.clone(), false));
                this.set_answer(StatusAnswer::outcome(line), cx);
                this.finish_store_run(run, cx);
            },
        );
    }

    fn finish_store_run(&mut self, run: StoreRun, cx: &mut Context<Self>) {
        if let Some(v) = &self.services {
            v.update(cx, |v, cx| v.finish(run.done, cx));
        }
        cx.notify();
    }

    /// Whether ■ can end the wait of the active store console.
    pub(super) fn store_console_stoppable(&self) -> bool {
        self.active_path()
            .and_then(|p| self.store_consoles.get(&p))
            .is_some_and(|c| c.stop.is_some())
    }

    /// Ends the wait of the active store console (behaviour 12); false when it runs nothing.
    pub(super) fn stop_store_console(&mut self) -> bool {
        let stop = self
            .active_path()
            .and_then(|p| self.store_consoles.get_mut(&p))
            .and_then(|c| c.stop.take());
        match stop {
            Some(stop) => {
                stop.stop();
                true
            }
            None => false,
        }
    }

    /// Chooses the store of the active console in a popup and binds the file to it; with `run` the
    /// command runs then (behaviour 11).
    pub(super) fn choose_console_store(
        &mut self,
        run: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((path, system)) = self.active_store_console() else {
            return;
        };
        let mut stores = ferris_idea_nosql::load_stores(&self.root).unwrap_or_default();
        stores.retain(|s| s.system == system);
        if stores.is_empty() {
            self.set_answer(
                StatusAnswer::outcome(t!("sql-no-store", system = system.label().to_string())),
                cx,
            );
            return;
        }
        let current = self.store_of_console(&path);
        let selected = stores
            .iter()
            .position(|s| Some(s) == current.as_ref())
            .unwrap_or(0);
        let items = stores
            .iter()
            .map(|s| format!("{} · {}", s.name, s.summary()))
            .collect();
        let editor = self.active_editor();
        self.sql_choice(
            editor.clone(),
            t!("sql-data-source"),
            items,
            selected,
            window,
            cx,
            move |this, i, window, cx| {
                let Some(store) = i.and_then(|i| stores.get(i)) else {
                    return;
                };
                if let Err(e) = ferris_idea_database::bind_file(&this.root, &path, Some(&store.id))
                {
                    this.set_answer(
                        StatusAnswer::failure(t!("sql-not-bound", error = e.to_string())),
                        cx,
                    );
                    return;
                }
                this.store_toolbar_cache.take();
                if run && let Some(editor) = &editor {
                    this.run_store_console(editor.clone(), window, cx);
                }
            },
        );
    }

    /// The bar above the active store console (behaviour 11).
    pub(super) fn store_toolbar(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let (path, _) = self.active_store_console()?;
        let p = Palette::current();
        // Drawing does not read `stores.toml` every time, like the SQL bar.
        let fresh = self
            .store_toolbar_cache
            .borrow()
            .as_ref()
            .filter(|(at, when, _)| *at == path && when.elapsed() < Duration::from_millis(500))
            .map(|(_, _, store)| store.clone());
        let store = fresh.unwrap_or_else(|| {
            let store = self.store_of_console(&path);
            *self.store_toolbar_cache.borrow_mut() =
                Some((path.clone(), std::time::Instant::now(), store.clone()));
            store
        });
        let label = match store {
            Some(store) => {
                let database = self
                    .store_consoles
                    .get(&path)
                    .filter(|c| *c.worker.profile() == store)
                    .and_then(|c| c.worker.database())
                    .or_else(|| store.default_database());
                crate::sql_editor_model::toolbar_label(&store.name, database.as_deref())
            }
            None => t!("sql-no-data-source"),
        };
        // Running, stopping and choosing the store are the person's, like the SQL console's
        // button in the Database window (SPEC-0319 v10 behaviour 56b).
        let button = |id: &'static str, name: String| {
            div()
                .id(id)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(name)
                        .test_id(id)
                        .action(AxAction::Click)
                        .reserved(Reserved::Database),
                )
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.toolbar_hover)))
        };
        let running = self.store_console_stoppable();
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
                    button("sql-run", t!("common-run"))
                        .text_color(c(p.success_text))
                        .child("▶")
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(e) = this.active_editor() {
                                window.focus(&e.read(cx).focus(), cx);
                                this.run_store_console(e, window, cx);
                            }
                        })),
                )
                .child(
                    button("sql-cancel", t!("sql-cancel"))
                        .tip(declared!(SQL_TOOLBAR, "sql-cancel"))
                        .text_color(c(if running { p.error_text } else { p.ui_dim }))
                        .child("■")
                        .when(running, |d| {
                            d.on_click(cx.listener(|this, _, _, cx| {
                                this.stop_store_console();
                                cx.notify();
                            }))
                        }),
                )
                .child(
                    button("sql-data-source", t!("sql-choose-data-source"))
                        .text_color(c(p.ui_dim))
                        .child(label)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.choose_console_store(false, window, cx)
                        })),
                ),
        )
    }

    /// The database the session of the active store console is in (tests).
    pub fn store_console_database(&self) -> Option<String> {
        self.store_consoles
            .get(&self.active_path()?)?
            .worker
            .database()
    }
}
