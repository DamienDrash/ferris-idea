//! Database renames, SQL refactorings, table data and resource bundle editors in the workbench. Moved
//! out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::{protected, t};

impl WorkbenchView {
    /// Opens the rename dialog for a table or column of the Database tool window (`SPEC-0128`
    /// behaviour 1), with the workspace's SQL files (an open file's editor text). Files that are
    /// not the project's own are marked: the dialog lists them last and leaves them out (v3
    /// behaviour 6).
    pub fn open_db_rename(
        &mut self,
        target: crate::database_view::RenameTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target_profile = target.profile.clone();
        let sequence = matches!(
            target.what,
            ferris_idea_database::Refactoring::RenameSequence(_)
        );
        let own = ferris_idea_core::OwnSources::new(&self.root);
        // The connection each file is bound to (`SPEC-0164` v4 behaviour 15).
        let profiles = ferris_idea_database::load_profiles(&self.root).unwrap_or_default();
        let files = ferris_idea_core::Workspace::open(&self.root)
            .and_then(|w| w.files())
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("sql")))
            .filter_map(|rel| {
                let path = self.root.join(&rel);
                let text = match self.editors.get(&path) {
                    Some(e) => e.read(cx).state.buffer.text(),
                    None => std::fs::read_to_string(&path).ok()?,
                };
                let bound = ferris_idea_database::bound_connection(&self.root, &path, &profiles)
                    .and_then(|id| {
                        let p = profiles.iter().find(|p| p.id == id)?;
                        Some((id, p.name.clone(), p.dialect))
                    });
                Some(crate::db_rename_dialog::SqlFile {
                    label: rel.display().to_string(),
                    outside: own.not_own(&rel),
                    bound,
                    path,
                    text,
                })
            })
            .collect();
        let view = cx.new(|cx| crate::db_rename_dialog::DbRenameDialog::new(target, files, cx));
        self._db_rename_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, view, event: &crate::db_rename_dialog::DbRenameEvent, window, cx| {
                match event {
                    crate::db_rename_dialog::DbRenameEvent::Apply(what) => {
                        let (target, preview) = (**what).clone();
                        this.run_db_rename(view.clone(), target, preview, window, cx)
                    }
                    crate::db_rename_dialog::DbRenameEvent::Close => {
                        this.db_rename = None;
                        this.focus_after_db_rename(window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.db_rename = Some(view.clone());
        cx.notify();
        // Constraint names for the derived renames (SPEC-0019 v2 behaviour 9), read in the
        // background; SQLite has none. For a sequence also the schema it lives in, so its name in
        // `nextval('…')` can change (SPEC-0164 v5 behaviour 8).
        let profile = target_profile;
        if profile.dialect != ferris_idea_database::Dialect::Sqlite {
            let task = cx.background_executor().spawn(async move {
                let mut p = profile;
                p.read_only = true;
                connect(&p).map(|(rt, session)| {
                    let home = sequence
                        .then(|| {
                            rt.block_on(ferris_idea_database::current_schema(&session))
                                .ok()
                        })
                        .flatten();
                    let constraints = rt.block_on(ferris_idea_database::constraint_names(&session));
                    (constraints.ok(), home)
                })
            });
            cx.spawn(async move |_, cx| {
                if let Ok((constraints, home)) = task.await {
                    view.update(cx, |d, cx| {
                        if let Some(home) = home {
                            d.set_home_schema(home, cx);
                        }
                        if let Some(constraints) = constraints {
                            d.set_constraints(constraints, cx);
                        }
                    });
                }
            })
            .detach();
        }
    }

    /// Opens the data editor of `table` in the Services tool window (`SPEC-0190` behaviour 2).
    pub fn open_table_data(
        &mut self,
        profile: ferris_idea_database::ConnectionProfile,
        table: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.ensure_services(window, cx);
        self.show_services = true;
        view.update(cx, |v, cx| v.open_table(profile, table, cx));
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// The text of `path`: its open editor's, else the file's.
    pub(super) fn text_of(&self, path: &Path, cx: &gpui::App) -> Option<String> {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        match self.editors.get(&path) {
            Some(e) => Some(e.read(cx).state.buffer.text()),
            None => std::fs::read_to_string(&path).ok(),
        }
    }

    /// The bundle of `path` as the open editors and the files hold it.
    pub(super) fn read_bundle(
        &self,
        path: &Path,
        cx: &gpui::App,
    ) -> Option<ferris_idea_languages::properties::Bundle> {
        ferris_idea_languages::properties::Bundle::read(path, |p| self.text_of(p, cx))
    }

    /// Writes `text` into `path`: into its open editor as one undo step (only the changed part),
    /// else onto the disk (`SPEC-0212` behaviour 4).
    pub(super) fn write_text(
        &mut self,
        path: &Path,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if let Some(editor) = self.editors.get(&key).cloned() {
            editor.update(cx, |e, cx| {
                let old: Vec<char> = e.state.buffer.text().chars().collect();
                let new: Vec<char> = text.chars().collect();
                let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
                let tail = old[head..]
                    .iter()
                    .rev()
                    .zip(new[head..].iter().rev())
                    .take_while(|(a, b)| a == b)
                    .count();
                let replaced: String = new[head..new.len() - tail].iter().collect();
                if head + tail < old.len() || !replaced.is_empty() {
                    e.replace_ranges(&[(head..old.len() - tail, replaced)], cx);
                }
            });
            Ok(())
        } else {
            std::fs::write(path, text).map_err(|e| e.to_string())
        }
    }

    /// Opens `path`, a file the Project tree opened: in an editor, or — for a resource bundle's
    /// node — its bundle editor (`SPEC-0212` v3 behaviour 7). True when an editor opened.
    pub(super) fn open_tree_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.tree.kind(self.tree.selected) == crate::project_tree::NodeKind::Bundle {
            self.open_bundle_editor_for(path, window, cx);
            return false;
        }
        self.open_as_jump(path, window, cx);
        true
    }

    /// Opens `path` from the Project tree or Recent Files as a jump: the caret's place in another
    /// active file is recorded for Back and Forward (`SPEC-0071` v13 behaviour 4a).
    pub(super) fn open_as_jump(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if crate::nav_model::opening_is_a_jump(self.active_path().as_deref(), path) {
            self.remember_place(cx);
        }
        self.open(path, window, cx);
    }

    /// Opens the resource bundle editor for the active `.properties` file (`SPEC-0212`
    /// behaviour 1), or for the bundle node selected in the focused Project tree (v3 behaviour 7).
    pub fn open_bundle_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let node = self.tree.selected;
        let from_tree = self.tree_focus.is_focused(window)
            && self.tree.kind(node) == crate::project_tree::NodeKind::Bundle;
        let path = if from_tree {
            Some(self.tree.path(node).to_path_buf())
        } else {
            self.active_path()
        };
        let Some(path) = path else {
            self.set_answer(StatusAnswer::outcome(t!("refactor-open-bundle")), cx);
            return true;
        };
        self.open_bundle_editor_for(&path, window, cx)
    }

    /// Opens the resource bundle editor for the bundle of the `.properties` file `path`
    /// (`SPEC-0212` behaviour 1).
    pub fn open_bundle_editor_for(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use crate::bundle_editor::{BundleEditor, BundleEditorEvent};
        let Some(bundle) = self.read_bundle(path, cx) else {
            self.set_answer(StatusAnswer::outcome(t!("refactor-not-bundle")), cx);
            return true;
        };
        let view = cx.new(|cx| BundleEditor::new(bundle, cx));
        self._bundle_editor_events = Some(cx.subscribe_in(
            &view,
            window,
            move |this, view, event: &BundleEditorEvent, window, cx| {
                use ferris_idea_languages::properties::{remove_property, set_property};
                let files = view.read(cx).bundle().files.clone();
                let writes: Vec<(PathBuf, String)> = match event {
                    BundleEditorEvent::Close => {
                        this.bundle_editor = None;
                        this.focus_active(window, cx);
                        cx.notify();
                        return;
                    }
                    BundleEditorEvent::Set { locale, key, value } => files
                        .get(*locale)
                        .map(|f| {
                            let text = this.text_of(f, cx).unwrap_or_default();
                            (f.clone(), set_property(&text, key, value))
                        })
                        .into_iter()
                        .collect(),
                    BundleEditorEvent::Remove(key) => files
                        .iter()
                        .map(|f| {
                            let text = this.text_of(f, cx).unwrap_or_default();
                            (f.clone(), remove_property(&text, key))
                        })
                        .collect(),
                };
                for (file, text) in writes {
                    if this.text_of(&file, cx).as_deref() == Some(text.as_str()) {
                        continue;
                    }
                    if let Err(e) = this.write_text(&file, &text, cx) {
                        this.status = Some(format!("{}: {e}", file.display()));
                    }
                }
                if let Some(bundle) = files.first().and_then(|f| this.read_bundle(f, cx)) {
                    view.update(cx, |v, cx| v.reload(bundle, cx));
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.bundle_editor = Some(view);
        cx.notify();
        true
    }

    /// The open resource bundle editor (tests).
    pub fn bundle_editor(&self) -> Option<Entity<crate::bundle_editor::BundleEditor>> {
        self.bundle_editor.clone()
    }

    /// Opens the copy-table dialog for a table of the Database tool window (`SPEC-0191`
    /// behaviour 1).
    pub fn open_copy_table(
        &mut self,
        target: crate::database_view::RenameTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::copy_table_dialog::{CopyTableDialog, CopyTableEvent};
        let view = cx.new(|cx| CopyTableDialog::new(target, cx));
        self._copy_table_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, view, event: &CopyTableEvent, window, cx| {
                match event {
                    CopyTableEvent::Done(done) => {
                        let (profile, report) = &**done;
                        let lines = copy_report_lines(report);
                        let failed = report.error.is_some();
                        // SPEC-0191 behaviour 6: the result is shown in the Services Output too
                        // (hand test 114: it was logged into a hidden window), under the name of
                        // the connection it ran on (v2, B2: not the last console's).
                        let services = this.ensure_services(window, cx);
                        services.update(cx, |s, cx| s.report(&profile.name, &lines, failed, cx));
                        this.show_services = true;
                        let summary = lines.first().cloned().unwrap_or_default();
                        if failed {
                            view.update(cx, |d, cx| d.set_note(lines.join("\n"), true, cx));
                        } else {
                            this.copy_table = None;
                            if let Some(db) = &this.database {
                                let id = profile.id.clone();
                                db.update(cx, |d, cx| d.refresh_connection(&id, cx));
                            }
                            this.focus_database(window, cx);
                        }
                        this.status = Some(summary);
                    }
                    CopyTableEvent::Close => {
                        this.copy_table = None;
                        this.focus_database(window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.copy_table = Some(view);
        cx.notify();
    }

    /// The copy-table dialog, if open.
    pub fn copy_table_dialog(&self) -> Option<Entity<crate::copy_table_dialog::CopyTableDialog>> {
        self.copy_table.clone()
    }

    /// The rename dialog of the Database tool window, if open.
    pub fn db_rename_dialog(&self) -> Option<Entity<crate::db_rename_dialog::DbRenameDialog>> {
        self.db_rename.clone()
    }

    pub(super) fn focus_after_db_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.db_rename_from_editor) {
            self.focus_active(window, cx);
        } else {
            self.focus_database(window, cx);
        }
    }

    /// The schema of `profile` for the SQL editor: from the cache, or read in the background and
    /// then handed to `then` (`None` when it cannot be read).
    pub(super) fn with_sql_schema(
        &mut self,
        profile: ferris_idea_database::ConnectionProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(
            &mut Self,
            Option<Vec<ferris_idea_database::Table>>,
            &mut Window,
            &mut Context<Self>,
        ) + 'static,
    ) {
        if let Some(tables) = self.sql_schemas.get(&profile.id).cloned() {
            then(self, Some(tables), window, cx);
            return;
        }
        let read_at = self.sql_schema_generations.of(&profile.id);
        cx.spawn_in(window, async move |this, cx| {
            let id = profile.id.clone();
            let tables = cx
                .background_spawn(async move { read_tables(&profile) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Kept only when no refresh came in between (SPEC-0192 v3 behaviour 11).
                if let Some(t) = &tables
                    && this.sql_schema_generations.is_current(&id, read_at)
                {
                    this.sql_schemas.insert(id, t.clone());
                }
                then(this, tables, window, cx);
            });
        })
        .detach();
    }

    /// ⇧F6 in a `.sql` editor: the table or column at the caret of the console's connection opens
    /// the rename dialog of `SPEC-0128` (`SPEC-0152` behaviours 1–3).
    pub(super) fn open_sql_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_sql_refactoring(false, window, cx);
    }

    /// ⇧F6 (rename) or ⌘F6 (`change_type`: change the column's type, `SPEC-0164`) on the object at
    /// the caret of a `.sql` editor.
    pub(super) fn open_sql_refactoring(
        &mut self,
        change_type: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(profile) = self.console_connection(cx) else {
            self.set_answer(StatusAnswer::outcome(t!("refactor-choose-connection")), cx);
            return;
        };
        let (text, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.state.carets.primary().head)
        };
        let offset = byte_of(&text, caret);
        let dialect = profile.dialect;
        self.with_sql_schema(
            profile.clone(),
            window,
            cx,
            move |this, tables, window, cx| {
                let Some(tables) = tables else {
                    this.set_answer(
                        StatusAnswer::failure(t!("refactor-schema-failed", name = &profile.name)),
                        cx,
                    );
                    return;
                };
                match ferris_idea_database::object_at(&text, dialect, &tables, offset) {
                    Ok(object) => {
                        if change_type && object.column.is_none() {
                            this.set_answer(
                                StatusAnswer::outcome(t!("refactor-caret-on-column")),
                                cx,
                            );
                            return;
                        }
                        let target = crate::database_view::RenameTarget {
                            profile,
                            tables,
                            table: object.table,
                            column: object.column,
                            what: if change_type {
                                ferris_idea_database::Refactoring::ChangeType
                            } else {
                                ferris_idea_database::Refactoring::Rename
                            },
                            constraints: Vec::new(),
                            home_schema: None,
                        };
                        this.open_db_rename(target, window, cx);
                        this.db_rename_from_editor = true;
                    }
                    // An index or a routine (SPEC-0164 behaviour 5).
                    Err(reason) => match (
                        change_type,
                        ferris_idea_database::named_object_at(&text, dialect, &tables, offset),
                    ) {
                        (false, Some((what, table))) => {
                            let target = crate::database_view::RenameTarget {
                                profile,
                                tables,
                                table,
                                column: None,
                                what,
                                constraints: Vec::new(),
                                home_schema: None,
                            };
                            this.open_db_rename(target, window, cx);
                            this.db_rename_from_editor = true;
                        }
                        _ => {
                            this.status = Some(reason);
                            cx.notify();
                        }
                    },
                }
            },
        );
    }

    /// Ferris IDEA's own context actions of a `.sql` editor: "Expand column list" on a `*` of a select
    /// list (`SPEC-0152` behaviour 4). `None` while the schema is being read; the actions are shown
    /// again then.
    pub(super) fn sql_own_fixes(
        &mut self,
        text: &str,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<ferris_idea_languages::inspections::Fix>> {
        // Inline of a WITH query needs no connection (SPEC-0152 v2 behaviour 6).
        let dialect = self
            .console_connection(cx)
            .map_or(ferris_idea_database::Dialect::PostgreSql, |p| p.dialect);
        let inline: Option<ferris_idea_languages::inspections::Fix> =
            crate::sql_editor_model::inline_fix(text, dialect, offset).map(|(title, edits)| {
                ferris_idea_languages::inspections::Fix {
                    learn: None,
                    keep: None,
                    bundle_key: None,
                    action: None,
                    title,
                    edits: edits
                        .into_iter()
                        .map(|(range, text)| ferris_idea_languages::jvm::TextEdit { range, text })
                        .collect(),
                }
            });
        let Some(profile) = self.console_connection(cx) else {
            return Some(inline.into_iter().collect());
        };
        let Some(tables) = self.sql_schemas.get(&profile.id) else {
            self.with_sql_schema(profile, window, cx, |this, tables, window, cx| {
                if tables.is_some() {
                    this.show_intentions(window, cx);
                }
            });
            return None;
        };
        // "Replace with" the closest names first (SPEC-0015 v2 behaviour 9, IMP-0060).
        let mut fixes: Vec<_> = ferris_idea_database::inspect(text, profile.dialect, tables)
            .into_iter()
            .filter(|p| p.start <= offset && offset <= p.end)
            .flat_map(|p| p.fixes)
            .map(|f| ferris_idea_languages::inspections::Fix {
                learn: None,
                keep: None,
                bundle_key: None,
                action: None,
                title: f.label,
                edits: vec![ferris_idea_languages::jvm::TextEdit {
                    range: f.start..f.end,
                    text: f.replacement,
                }],
            })
            .collect();
        let fix =
            ferris_idea_database::expand_wildcard(text, profile.dialect, tables, offset).map(|e| {
                ferris_idea_languages::inspections::Fix {
                    learn: None,
                    keep: None,
                    bundle_key: None,
                    action: None,
                    title: t!("refactor-expand-columns"),
                    edits: vec![ferris_idea_languages::jvm::TextEdit {
                        range: e.start..e.end,
                        text: e.replacement,
                    }],
                }
            });
        fixes.extend(fix);
        fixes.extend(inline);
        Some(fixes)
    }

    /// Inline (⌥⌘N) in a `.sql` editor: the `WITH` query at the caret is inlined as one undo step,
    /// or the status bar says why not (`SPEC-0152` v2 behaviours 6–7).
    pub(super) fn inline_sql(
        &mut self,
        path: &Path,
        editor: &Entity<EditorView>,
        cx: &mut Context<Self>,
    ) {
        let (text, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.state.carets.primary().head)
        };
        let dialect = self
            .sql_file_connection(path)
            .or_else(|| self.console_connection(cx))
            .map(|p| p.dialect)
            .or_else(|| ferris_idea_database::file_dialect(path))
            .unwrap_or(ferris_idea_database::Dialect::PostgreSql);
        match ferris_idea_database::inline_cte(&text, dialect, byte_of(&text, caret)) {
            Ok(Some((name, edits))) => {
                let edits: Vec<_> = edits
                    .into_iter()
                    .map(|e| ferris_idea_languages::jvm::TextEdit {
                        range: e.start..e.end,
                        text: e.replacement,
                    })
                    .collect();
                self.apply_text_edits(path, &text, &edits, cx);
                self.hold_status(t!("refactor-inlined", name = name.to_string()), cx);
            }
            Ok(None) => self.hold_status(t!("refactor-inline-caret"), cx),
            Err(why) => self.hold_status(t!("refactor-inline-why", why = why.to_string()), cx),
        }
    }

    pub(super) fn focus_database(&self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.database {
            Some(d) if self.show_database => window.focus(&d.read(cx).focus(), cx),
            _ => self.focus_active(window, cx),
        }
    }

    /// Runs the `ALTER TABLE` statement in the background; only when it succeeded the files change,
    /// each open one in its editor as one undo step (`SPEC-0128` behaviour 3).
    pub(super) fn run_db_rename(
        &mut self,
        dialog: Entity<crate::db_rename_dialog::DbRenameDialog>,
        target: crate::database_view::RenameTarget,
        preview: crate::db_rename_dialog::Preview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let profile = target.profile.clone();
        let ddl = preview.ddl.clone();
        let derived: Vec<String> = preview.chosen_derived().cloned().collect();
        cx.spawn_in(window, async move |this, cx| {
            let ran = cx
                .background_spawn(async move {
                    let credentials = ferris_idea_database::resolve_credentials(
                        &profile,
                        &ferris_idea_database::SystemStore,
                    )
                    .map_err(|e| e.to_string())?;
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(async {
                        let session =
                            ferris_idea_database::Session::connect(&profile, &credentials)
                                .await
                                .map_err(|e| e.to_string())?;
                        // SPEC-0164 v3 behaviour 11: one transaction where the database rolls DDL
                        // back; elsewhere a refused derived statement is reported and the main
                        // rename stays (SPEC-0128 v2 behaviour 5). D32: a refusal, or a run in
                        // which nothing ran, is no change.
                        let run =
                            ferris_idea_database::run_refactoring(&session, &ddl, &derived).await;
                        if let Some((statement, e)) = run.failed {
                            return Err(if run.transaction && statement != ddl {
                                String::from(protected!(
                                    "refactor-asks-rolled-back",
                                    error = e.to_string(),
                                    statement = statement.to_string()
                                ))
                            } else {
                                e
                            });
                        }
                        Ok(run
                            .refused
                            .into_iter()
                            .map(|(d, e)| format!("{d}: {e}"))
                            .collect::<Vec<_>>())
                    })
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let refused = match ran {
                    Ok(refused) => refused,
                    Err(e) => {
                        let text = String::from(protected!(
                            "refactor-asks-refused",
                            error = e.to_string()
                        ));
                        // D32: the refusal is never only inside the dialog.
                        this.status = Some(text.clone());
                        dialog.update(cx, |d, cx| d.set_note(text, true, cx));
                        cx.notify();
                        return;
                    }
                };
                let new = dialog.read(cx).new_name(cx);
                // SPEC-0164 v5 behaviour 16: ⌘Z on an open file's step says what the database
                // keeps and offers the way back.
                let undo = crate::db_rename_dialog::db_undo(&target, &new);
                let (changed, skipped) = this.apply_db_rename(&preview, undo.as_ref(), cx);
                if let Some(db) = &this.database {
                    db.update(cx, |d, cx| d.refresh_connection(&target.profile.id, cx));
                }
                let old = target.current();
                let mut msg = if target.what == ferris_idea_database::Refactoring::ChangeType {
                    t!(
                        "refactor-type-now",
                        column = format!(
                            "{}.{}",
                            target.table,
                            target.column.clone().unwrap_or_default()
                        ),
                        kind = new.to_string()
                    )
                } else {
                    t!(
                        "refactor-db-renamed",
                        old = old.to_string(),
                        new = new.to_string(),
                        n = changed
                    )
                };
                if preview.ambiguous_count() > 0 {
                    msg.push_str(&t!(
                        "refactor-ambiguous-left",
                        n = preview.ambiguous_count()
                    ));
                }
                if !skipped.is_empty() {
                    msg.push_str(&t!("refactor-skipped", files = skipped.join(", ")));
                }
                let renamed = preview.chosen_derived().count() - refused.len();
                if renamed > 0 {
                    msg.push_str(&t!("refactor-derived-renamed", n = renamed));
                }
                if !refused.is_empty() {
                    msg.push_str(&format!("; refused: {}", refused.join("; ")));
                }
                if changed > 0 {
                    // SPEC-0128 v4 behaviour 7: how to take the file changes back.
                    let undo = crate::keymaps::label("$Undo");
                    msg.push_str(&t!(
                        "refactor-undo-hint",
                        undo = if undo.is_empty() {
                            t!("refactor-undo-word")
                        } else {
                            undo
                        }
                    ));
                }
                this.status = Some(msg);
                this.db_rename = None;
                this.sql_schemas.remove(&target.profile.id);
                this.focus_after_db_rename(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Applies the file edits of `preview`: through the editor when the file is open, else on disk;
    /// a file whose text changed since the preview is left alone. Places changed and files skipped.
    /// An open file's undo step keeps `undo` (`SPEC-0164` v5 behaviour 16).
    pub(super) fn apply_db_rename(
        &mut self,
        preview: &crate::db_rename_dialog::Preview,
        undo: Option<&crate::db_rename_dialog::DbUndo>,
        cx: &mut Context<Self>,
    ) -> (usize, Vec<String>) {
        let mut changed = 0;
        let mut skipped = Vec::new();
        let mut history = ferris_idea_core::LocalHistory::open(&self.root).ok();
        for f in preview
            .files
            .iter()
            .filter(|f| f.included && !f.edits.is_empty())
        {
            let edits: Vec<ferris_idea_languages::jvm::TextEdit> = f
                .edits
                .iter()
                .map(|e| ferris_idea_languages::jvm::TextEdit {
                    range: e.start..e.end,
                    text: e.replacement.clone(),
                })
                .collect();
            if let Some(editor) = self.editors.get(&f.file.path).cloned() {
                if editor.read(cx).state.buffer.text() == f.file.text {
                    apply_byte_edits(&editor, &f.file.text, &edits, true, cx);
                    changed += edits.len();
                    if let (Some(undo), Some(step)) =
                        (undo, editor.read(cx).state.buffer.top_step())
                    {
                        self.db_undo_steps
                            .insert((f.file.path.clone(), step), undo.clone());
                    }
                } else {
                    skipped.push(f.file.label.clone());
                }
                continue;
            }
            // SPEC-0164 v3 behaviour 13: local history before and after.
            match crate::db_rename_dialog::write_closed_file(
                &self.root,
                &f.file.path,
                &f.file.text,
                &f.edits,
                history.as_mut(),
            ) {
                Ok(true) => changed += edits.len(),
                _ => skipped.push(f.file.label.clone()),
            }
        }
        (changed, skipped)
    }
}
