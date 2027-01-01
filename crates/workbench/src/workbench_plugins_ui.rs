//! Plugins in the workbench: file types, status, panels, actions, inspections and inline suggestions.
//! Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use crate::status_note_model::StatusAnswer;
use ferris_idea_i18n::protected;
use ferris_idea_i18n::t;

impl WorkbenchView {
    /// Reads the installed plugins again (SPEC-0104 behaviour 2) and returns their actions for
    /// Search Everywhere: id and "plugin: title".
    pub fn reload_plugins(&mut self, cx: &mut Context<Self>) -> Vec<(String, String)> {
        let (plugins, problems) = self
            .plugins_dir
            .as_deref()
            .map(ferris_idea_plugins::load_dir)
            .unwrap_or_default();
        if let Some(p) = problems.first() {
            self.status = Some(t!("e3-plugin-not-loaded", why = p.to_string()));
        }
        self.plugins = plugins;
        // Open editors follow the plugins' file types (SPEC-0210 behaviour 3).
        let editors: Vec<(PathBuf, Entity<EditorView>)> = self
            .editors
            .iter()
            .map(|(p, e)| (p.clone(), e.clone()))
            .collect();
        for (path, editor) in editors {
            self.apply_plugin_file_type(&path, &editor, cx);
        }
        if self.show_plugin_panels {
            self.refresh_plugin_panels(cx);
        }
        self.schedule_plugin_status(cx);
        ferris_idea_plugins::action_list(&self.plugins)
    }

    /// The plugin file type of `path`, unless Ferris IDEA has a language of its own for it.
    pub(super) fn plugin_file_type(&self, path: &Path) -> Option<ferris_idea_plugins::FileType> {
        let builtin = ferris_idea_languages::LanguageId::detect(path).is_some();
        ferris_idea_plugins::file_type_for(&self.plugins, path, builtin).map(|(_, t)| t.clone())
    }

    pub(super) fn apply_plugin_file_type(
        &mut self,
        path: &Path,
        editor: &Entity<EditorView>,
        cx: &mut Context<Self>,
    ) {
        let file_type = self.plugin_file_type(path);
        editor.update(cx, |e, cx| e.set_plugin_file_type(file_type, cx));
    }

    /// What `plugin` may read: the project, if the user granted it (SPEC-0156 behaviour 3).
    /// The log of file requests refused to plugins (SPEC-0156 v3 behaviour 10).
    pub(super) fn plugin_file_log(&self) -> Option<std::path::PathBuf> {
        self.plugins_dir
            .as_deref()
            .map(|d| d.join(ferris_idea_plugins::FILE_AUDIT))
    }

    pub(super) fn plugin_access(
        &self,
        plugin: &ferris_idea_plugins::Plugin,
    ) -> ferris_idea_plugins::Access {
        let project_read = plugin
            .manifest
            .permissions
            .contains(&ferris_idea_plugins::Permission::ProjectRead)
            && self.plugins_dir.as_deref().is_some_and(|d| {
                ferris_idea_plugins::granted(
                    d,
                    &plugin.file(),
                    ferris_idea_plugins::Permission::ProjectRead,
                )
            });
        ferris_idea_plugins::Access {
            root: Some(self.root.clone()),
            project_read,
            network: None,
            log: self.plugin_file_log(),
        }
    }

    /// The plugins' actions of `kind` that apply to `path`, with what each may read.
    pub(super) fn plugin_extensions(
        &self,
        kind: ferris_idea_plugins::ActionKind,
        path: &Path,
    ) -> Vec<(
        ferris_idea_plugins::Plugin,
        String,
        ferris_idea_plugins::Access,
    )> {
        self.plugins
            .iter()
            .flat_map(|p| {
                p.manifest
                    .actions
                    .iter()
                    .filter(|a| a.kind == kind && a.applies_to(path))
                    .map(|a| (p.clone(), a.id.clone(), self.plugin_access(p)))
            })
            .collect()
    }

    /// Runs the plugins' status widgets for the active editor after a pause (`SPEC-0210`
    /// behaviour 4); the newest request wins.
    pub(super) fn schedule_plugin_status(&mut self, cx: &mut Context<Self>) {
        let jobs = self
            .active_path()
            .map(|p| self.plugin_extensions(ferris_idea_plugins::ActionKind::Status, &p))
            .unwrap_or_default();
        let (Some(path), Some(editor), false) =
            (self.active_path(), self.active_editor(), jobs.is_empty())
        else {
            if self.plugin_status.take().is_some() {
                cx.notify();
            }
            return;
        };
        self.plugin_status_request += 1;
        let request = self.plugin_status_request;
        let context = self.plugin_editor_context(&path, &editor, cx);
        let (root, shown_path) = (self.root.clone(), path.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PLUGIN_STATUS_DELAY).await;
            let still = this
                .update(cx, |this, _| this.plugin_status_request == request)
                .unwrap_or(false);
            if !still {
                return;
            }
            let shown = cx
                .background_spawn(async move {
                    // No widget by itself for a file a plugin could not read (SPEC-0156 v4
                    // behaviour 12).
                    if ferris_idea_plugins::guarded(&root, &shown_path).is_some() {
                        return Vec::new();
                    }
                    jobs.into_iter()
                        .map(|(plugin, id, access)| {
                            match plugin.run_status(&id, &context, access) {
                                Ok(s) => (s.text, s.tooltip),
                                Err(e) => {
                                    (format!("⚠ {}", plugin.manifest.name), Some(e.to_string()))
                                }
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.plugin_status_request == request {
                    this.plugin_status = Some((path, shown));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Runs the status widgets again when the active editor's text or caret moved.
    /// Redraws the tabs and the tree when an editor's errors come or go, also for an editor that is
    /// not active (SPEC-0059 v4 behaviour 10).
    pub(super) fn problem_marks_changed(&mut self, cx: &mut Context<Self>) {
        let now = self.problem_files(cx);
        if self.problem_marks_shown != now {
            self.problem_marks_shown = now;
            cx.notify();
        }
    }

    /// Whether the status widgets were run for another file, text or caret than the active ones.
    pub(super) fn plugin_status_stale(&self, cx: &gpui::App) -> bool {
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return false;
        };
        let e = editor.read(cx);
        self.plugin_status_key.as_ref() != Some(&(path, e.revision(), e.caret()))
    }

    pub(super) fn plugin_status_changed(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return;
        };
        let e = editor.read(cx);
        let key = (path, e.revision(), e.caret());
        if self.plugin_status_key.as_ref() != Some(&key) {
            self.plugin_status_key = Some(key);
            self.schedule_plugin_status(cx);
        }
    }

    /// Shows or hides the Plugins tool window (`ActivatePluginsToolWindow`, `SPEC-0210`
    /// behaviour 5); showing it runs the panels.
    pub fn toggle_plugin_panels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_plugin_panels = !self.show_plugin_panels;
        if self.show_plugin_panels {
            self.refresh_plugin_panels(cx);
        } else {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Runs every enabled plugin's `panel` actions in the background (behaviour 5).
    pub fn refresh_plugin_panels(&mut self, cx: &mut Context<Self>) {
        // A file a plugin could not read is not named to the panels (SPEC-0156 v4 behaviour 12).
        let active = self
            .active_path()
            .filter(|p| ferris_idea_plugins::guarded(&self.root, p).is_none())
            .map(|p| {
                p.strip_prefix(&self.root)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .into_owned()
            });
        let context = ferris_idea_plugins::PanelContext {
            project: self
                .root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            active,
        };
        let jobs: Vec<(
            ferris_idea_plugins::Plugin,
            String,
            String,
            ferris_idea_plugins::Access,
        )> = self
            .plugins
            .iter()
            .flat_map(|p| {
                p.manifest
                    .actions
                    .iter()
                    .filter(|a| a.kind == ferris_idea_plugins::ActionKind::Panel)
                    .map(|a| {
                        (
                            p.clone(),
                            a.id.clone(),
                            format!("{}: {}", p.manifest.name, a.title),
                            self.plugin_access(p),
                        )
                    })
            })
            .collect();
        self.plugin_panels = jobs
            .iter()
            .map(|(_, _, title, _)| PluginPanel {
                title: title.clone(),
                rows: Err(t!("e3-loading")),
            })
            .collect();
        let task = cx.background_executor().spawn(async move {
            jobs.into_iter()
                .map(|(plugin, id, title, access)| PluginPanel {
                    title,
                    rows: plugin
                        .run_panel(&id, &context, access)
                        .map_err(|e| e.to_string()),
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let panels = task.await;
            let _ = this.update(cx, |this, cx| {
                this.plugin_panels = panels;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The Plugins tool window's sections (tests).
    pub fn plugin_panels(&self) -> &[PluginPanel] {
        &self.plugin_panels
    }

    /// Opens the file of row `row` of section `section`, if it names a project file.
    pub fn open_plugin_row(
        &mut self,
        section: usize,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(found) = self
            .plugin_panels
            .get(section)
            .and_then(|s| s.rows.as_ref().ok())
            .and_then(|rows| rows.get(row))
            .cloned()
        else {
            return;
        };
        let Some(rel) = found.path else {
            return;
        };
        let root = self
            .root
            .canonicalize()
            .unwrap_or_else(|_| self.root.clone());
        match root.join(&rel).canonicalize() {
            Ok(path) if path.starts_with(&root) && path.is_file() => {
                self.open_at_line(&path, found.line.unwrap_or(0), window, cx)
            }
            _ => {
                self.status = Some(t!("e3-not-project-file", file = rel.to_string()));
                cx.notify();
            }
        }
    }

    pub(super) fn plugin_panels_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let mut list = div()
            .id("plugin-panels-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .border_t_1()
            .border_color(c(p.separator))
            .px_1();
        if self.plugin_panels.is_empty() {
            list = list.child(
                div()
                    .px_3()
                    .py_2()
                    .text_color(c(p.ui_muted))
                    .child(t!("e3-no-plugin-section")),
            );
        }
        for (n, panel) in self.plugin_panels.iter().enumerate() {
            list = list.child(
                div()
                    .relative()
                    .px_2()
                    .pt_2()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .semantics(
                        crate::semantics::Semantics::new(crate::semantics::Role::Heading)
                            .name(panel.title.clone())
                            .test_id(format!("plugin-panel-{n}")),
                    )
                    .child(panel.title.clone()),
            );
            match &panel.rows {
                Err(e) => {
                    list = list.child(div().px_3().text_color(c(p.ui_muted)).child(e.clone()));
                }
                Ok(rows) => {
                    for (i, row) in rows.iter().enumerate() {
                        let link = row.path.is_some();
                        list = list.child(
                            div()
                                .id(("plugin-panel-row", n * ferris_idea_plugins::MAX_ROWS + i))
                                .relative()
                                .semantics(
                                    crate::semantics::Semantics::new(
                                        crate::semantics::Role::ListItem,
                                    )
                                    .name(row.text.clone())
                                    .test_id(format!("plugin-panel-row-{n}-{i}"))
                                    .action(crate::semantics::AxAction::Click)
                                    .effects(&[crate::semantics::Effect::None]),
                                )
                                .px_3()
                                .rounded(px(4.))
                                .whitespace_nowrap()
                                .hover(|s| s.bg(c(p.tree_hover)))
                                .when(!link, |d| d.text_color(c(p.ui_muted)))
                                .child(row.text.clone())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_plugin_row(n, i, window, cx)
                                })),
                        );
                    }
                }
            }
        }
        // The title row is the shared header (SPEC-0061 v5 behaviour 18).
        div()
            .id("plugin-panels")
            .size_full()
            .flex()
            .flex_col()
            .child(list)
    }

    /// Refresh in the Plugins tool window's header (SPEC-0061 v5 behaviour 18).
    pub(super) fn plugin_panels_refresh(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        crate::metrics::header_button("plugin-panels-refresh")
            .tip(crate::tips::declared!(
                OTHER_TOOL_WINDOWS,
                "plugin-panels-refresh"
            ))
            .child(icon("general/refresh"))
            .on_click(
                cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.refresh_plugin_panels(cx)),
            )
            .into_any_element()
    }

    /// The plugins' status widget texts shown for the active file.
    pub fn plugin_status_texts(&self) -> Vec<String> {
        self.plugin_status_shown()
            .into_iter()
            .map(|(t, _)| t)
            .collect()
    }

    pub(super) fn plugin_status_shown(&self) -> Vec<StatusWidget> {
        match (&self.plugin_status, self.active_path()) {
            (Some((path, shown)), Some(active)) if *path == active => shown.clone(),
            _ => Vec::new(),
        }
    }

    /// The editor context of SPEC-0156 behaviour 1 for `editor` showing `path`.
    pub(super) fn plugin_editor_context(
        &self,
        path: &Path,
        editor: &Entity<EditorView>,
        cx: &Context<Self>,
    ) -> ferris_idea_plugins::EditorContext {
        let e = editor.read(cx);
        let range = e.state.carets.primary().range();
        let s = e.status();
        ferris_idea_plugins::EditorContext {
            path: path
                .strip_prefix(&self.root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned(),
            language: ferris_idea_languages::LanguageId::detect(path)
                .map(|l| l.lsp_id().to_owned()),
            text: e.state.buffer.text(),
            selection_start: range.start,
            selection_end: range.end,
            line: s.line - 1,
            column: s.column - 1,
        }
    }

    /// How many plugins are loaded.
    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    /// Loads plugins from `dir` instead of the user's plugins folder (self-test); which of their
    /// commands always run is kept there too, never in the user's file.
    pub fn set_plugins_dir(&mut self, dir: PathBuf) {
        self.plugin_run_file = Some(dir.join("plugin-run-permissions.toml"));
        self.plugins_dir = Some(dir);
    }

    /// Runs plugin action `id` (`Plugin.<file>.<action>`) on the selection of the active editor, or
    /// its whole text without a selection, in the background (SPEC-0104 behaviour 3). On a file a
    /// plugin could not read it does not run and the status bar says so: that needs the user's
    /// answer to the question of [`Self::run_plugin_action_asking`] (SPEC-0156 v4 behaviour 12).
    pub fn run_plugin_action(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        self.run_plugin_action_on(id, false, cx)
    }

    /// The active file when plugin action `id` exists and the file is one a plugin could not read:
    /// the path relative to the project and why (SPEC-0156 v4 behaviour 12).
    pub(super) fn plugin_action_guard(
        &self,
        id: &str,
    ) -> Option<(String, ferris_idea_plugins::Refusal)> {
        ferris_idea_plugins::find_action(&self.plugins, id)?;
        self.active_editor()?;
        let path = self.active_path()?;
        let refusal = ferris_idea_plugins::guarded(&self.root, &path)?;
        let shown = path.strip_prefix(&self.root).unwrap_or(&path);
        Some((shown.to_string_lossy().into_owned(), refusal))
    }

    /// Runs plugin action `id` as the user picked it from a menu, Search Everywhere or by its
    /// shortcut. On a file a plugin could not read it asks first, naming the file and the plugin;
    /// the default answer is "Cancel" (SPEC-0156 v4 behaviour 12).
    pub(super) fn run_plugin_action_asking(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((shown, refusal)) = self.plugin_action_guard(id) else {
            return self.run_plugin_action_on(id, false, cx);
        };
        let Some((plugin, action)) = ferris_idea_plugins::find_action(&self.plugins, id) else {
            return false;
        };
        let question = ferris_idea_plugins::guard_question(
            &plugin.manifest.name,
            &action.title,
            &shown,
            refusal,
        );
        let title = action.title.clone();
        let buttons = guard_buttons(question.buttons);
        let detail = crate::language::asked(question.detail);
        let reply = window.prompt(
            gpui::PromptLevel::Warning,
            &question.message,
            Some(&detail),
            &buttons,
            cx,
        );
        let id = id.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let confirmed = reply.await == Ok(1);
            let _ = this.update(cx, |this, cx| {
                // Only for the file the question named.
                let same = this
                    .plugin_action_guard(&id)
                    .is_some_and(|(now, _)| now == shown);
                if confirmed && same {
                    this.run_plugin_action_on(&id, true, cx);
                } else {
                    this.set_answer(
                        StatusAnswer::failure(
                            protected!(
                                "e3-ask-plugin-not-run",
                                title = title.to_string(),
                                file = shown.to_string()
                            )
                            .to_string(),
                        ),
                        cx,
                    );
                }
            });
        })
        .detach();
        true
    }

    /// Runs plugin action `id`; on a file a plugin could not read only when `confirmed` says the
    /// user answered the question, which is then noted in the log of file requests.
    pub(super) fn run_plugin_action_on(
        &mut self,
        id: &str,
        confirmed: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let found = ferris_idea_plugins::find_action(&self.plugins, id)
            .map(|(p, a)| (p.clone(), a.clone()));
        let Some((plugin, action)) = found else {
            return false;
        };
        let Some(editor) = self.active_editor() else {
            self.status = Some(t!("e3-plugin-needs-editor"));
            cx.notify();
            return true;
        };
        if let Some((shown, refusal)) = self.plugin_action_guard(id) {
            if !confirmed {
                let said = protected!(
                    "e3-ask-plugin-not-handed",
                    title = action.title.clone(),
                    file = shown.to_string(),
                    why = refusal.reason().unwrap_or_default().to_string()
                )
                .to_string();
                self.set_answer(StatusAnswer::failure(said), cx);
                return true;
            }
            ferris_idea_plugins::note_passed_on(
                self.plugin_file_log().as_deref(),
                &plugin.file(),
                "action",
                &shown,
                refusal,
                "confirmed by the user", // not-shown: the log of file requests
            );
        }
        if action.kind == ferris_idea_plugins::ActionKind::Edit {
            return self.run_plugin_edit(plugin, action, editor, cx);
        }
        let (range, input) = {
            let e = editor.read(cx);
            let range = e.selection_range().unwrap_or(0..e.state.buffer.len_chars());
            let input = e.state.buffer.slice(range.clone()).unwrap_or_default();
            (range, input)
        };
        let action_id = action.id.clone();
        let task = cx
            .background_executor()
            .spawn(async move { plugin.run(&action_id, &input) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match (result, action.kind) {
                    (Ok(output), ferris_idea_plugins::ActionKind::Replace) => {
                        editor.update(cx, |e, cx| e.replace_ranges(&[(range, output)], cx));
                        this.status = Some(t!("e3-plugin-done", title = action.title.clone()));
                    }
                    (Ok(output), ferris_idea_plugins::ActionKind::Message) => {
                        this.status = Some(output);
                    }
                    // Handled by `run_plugin_edit`; inspections and other extension points run by
                    // themselves (SPEC-0166, SPEC-0210).
                    (
                        Ok(_),
                        ferris_idea_plugins::ActionKind::Edit
                        | ferris_idea_plugins::ActionKind::Inspect
                        | ferris_idea_plugins::ActionKind::Complete
                        | ferris_idea_plugins::ActionKind::Status
                        | ferris_idea_plugins::ActionKind::Panel
                        | ferris_idea_plugins::ActionKind::RunConfig
                        | ferris_idea_plugins::ActionKind::Connector,
                    ) => {}
                    (Err(e), _) => this.status = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        true
    }

    /// View › Appearance › Compact Mode (`SPEC-0165`): switches it for every window and saves it.
    pub fn toggle_compact_mode(&mut self, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.compact_mode = !s.appearance.compact_mode;
        let on = s.appearance.compact_mode;
        if let Err(e) = crate::appearance::set_ide_settings(s, cx) {
            let said = t!("e3-settings-not-saved", why = e.to_string());
            self.set_answer(StatusAnswer::failure(said), cx);
        } else {
            self.status = Some(if on {
                t!("e3-compact-on")
            } else {
                t!("e3-compact-off")
            });
        }
        cx.notify();
    }

    /// Saves `word` to the project dictionary of the active file and checks the open files again
    /// (`SPEC-0163` behaviour 1).
    pub fn learn_word(&mut self, word: &str, cx: &mut Context<Self>) {
        use ferris_idea_languages::project_dictionary as pd;
        // The project of the file, else this window's folder.
        let file = self
            .active_path()
            .and_then(|p| pd::dictionary_file(&p))
            .unwrap_or_else(|| self.root.join(".idea/dictionaries/project.xml"));
        self.status = Some(match pd::learn_at(&file, word).map(|()| file) {
            Ok(file) => t!(
                "e3-word-saved",
                word = word.to_string(),
                file = file
                    .strip_prefix(&self.root)
                    .unwrap_or(&file)
                    .display()
                    .to_string()
            ),
            Err(e) => t!(
                "e3-word-not-saved",
                word = word.to_string(),
                why = e.to_string()
            ),
        });
        for e in self.editors.values() {
            e.update(cx, |e, cx| e.reinspect(cx));
        }
        cx.notify();
    }

    /// "Add missing translation to …" of a key that other files of its resource bundle lack (`SPEC-0163` v3
    /// behaviour 3, IMP-0536): adds the key with an empty value to each of those files — open ones
    /// in their editors, the others on disk — as one undo group "Add Missing Key", and names the
    /// files in the status bar; when nothing can be added the status bar says why.
    pub fn add_missing_bundle_key(&mut self, path: &Path, key: &str, cx: &mut Context<Self>) {
        let texts: std::collections::HashMap<PathBuf, String> =
            ferris_idea_languages::properties::bundle_files(path)
                .into_iter()
                .filter_map(|(_, p)| self.text_of(&p, cx).map(|t| (p, t)))
                .collect();
        let changes = ferris_idea_languages::properties::add_missing_key(path, key, |p| {
            texts.get(p).cloned()
        });
        let message = match changes {
            Err(why) => t!(
                "e3-key-not-added",
                key = key.to_string(),
                why = why.to_string()
            ),
            Ok(changes) => {
                let files: Vec<ferris_idea_languages::rename::FileEdits> = changes
                    .iter()
                    .map(
                        |(p, before, after)| ferris_idea_languages::rename::FileEdits {
                            path: p.clone(),
                            edits: vec![ferris_idea_languages::rename::edit_between(before, after)],
                        },
                    )
                    .collect();
                let names: Vec<String> = changes
                    .iter()
                    .map(|(p, ..)| {
                        p.file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                    })
                    .collect();
                match self.apply_refactoring(&t!("e3-add-missing-key"), &files, &[], cx) {
                    Ok(()) => t!(
                        "e3-key-added",
                        key = key.to_string(),
                        files = names.join(", ")
                    ),
                    Err(e) => t!(
                        "e3-key-not-added",
                        key = key.to_string(),
                        why = e.to_string()
                    ),
                }
            }
        };
        for e in self.editors.values() {
            e.update(cx, |e, cx| e.reinspect(cx));
        }
        // Held in front of the caret's problem, which stays until the changed files are saved
        // (IMP-0536: the fix always says what it did).
        self.hold_status(message, cx);
    }

    /// "Ignore '…'" and "Disable rule '…'" of a grammar finding (`SPEC-0155` v3 behaviour 10):
    /// keeps the text in the project's ignore file (the one that applies to the active file, else
    /// the window folder's), or turns the rule off in the project's profile; the open files are
    /// checked again.
    pub fn keep_finding(
        &mut self,
        keep: ferris_idea_languages::inspections::Keep,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_languages::grammar_ignore as gi;
        use ferris_idea_languages::inspections::Keep;
        match keep {
            Keep::Ignore { rule, text } => {
                let file = self
                    .active_path()
                    .and_then(|p| gi::file_of(&p))
                    .unwrap_or_else(|| self.root.join(gi::FILE));
                let shown = file.strip_prefix(&self.root).unwrap_or(&file).display();
                self.status = Some(match gi::add(&file, rule, &text) {
                    Ok(_) => t!(
                        "e3-word-ignored",
                        text = text.to_string(),
                        file = shown.to_string()
                    ),
                    Err(e) => t!(
                        "e3-word-not-ignored",
                        text = text.to_string(),
                        why = e.to_string()
                    ),
                });
                self.reinspect_editors(cx);
            }
            Keep::Disable(id) => {
                self.set_inspection(id, Some(false), None, cx);
                self.status = Some(t!("e3-rule-off", name = crate::inspection_words::name(id)));
                cx.notify();
            }
        }
    }

    /// ⌥] / ⌥[ on a shown inline completion (`SPEC-0162` behaviour 2): shows the next suggestion,
    /// asking for a new one different from those shown when at the last, or the previous one.
    pub(super) fn inline_alternative(&mut self, path: &Path, next: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        let Some(alt) = self.inline_alternatives.as_mut().filter(|a| a.path == path) else {
            return;
        };
        let (at, revision) = (alt.at, alt.revision);
        if !next {
            if alt.index > 0 {
                alt.index -= 1;
                let text = alt.shown[alt.index].clone();
                editor.update(cx, |e, cx| e.set_ghost(at, revision, text, cx));
            }
            return;
        }
        if alt.index + 1 < alt.shown.len() {
            alt.index += 1;
            let text = alt.shown[alt.index].clone();
            editor.update(cx, |e, cx| e.set_ghost(at, revision, text, cx));
            return;
        }
        let settings = crate::appearance::ide_settings(cx).ai;
        let (language, before, after, shown) = (
            alt.language.clone(),
            alt.before.clone(),
            alt.after.clone(),
            alt.shown.clone(),
        );
        self.status = Some(t!("e3-another-asking"));
        cx.notify();
        let path = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_spawn(async move {
                    let key = ferris_idea_ai::completion_key(
                        &ferris_idea_database::SystemStore,
                        &settings,
                    );
                    ferris_idea_ai::inline_alternative(
                        &settings,
                        key.as_deref(),
                        &language,
                        &before,
                        &after,
                        &shown,
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let Some(alt) = this
                    .inline_alternatives
                    .as_mut()
                    .filter(|a| a.path == path && a.at == at && a.revision == revision)
                else {
                    return;
                };
                match answer {
                    Ok(text) if !text.is_empty() => {
                        alt.shown.push(text.clone());
                        alt.index = alt.shown.len() - 1;
                        let back = crate::keymaps::label("PrevInlineCompletionSuggestionAction");
                        this.status = Some(if back.is_empty() {
                            t!("e3-suggestion", n = alt.index + 1)
                        } else {
                            t!(
                                "e3-suggestion-back",
                                n = alt.index + 1,
                                keys = back.to_string()
                            )
                        });
                        editor.update(cx, |e, cx| e.set_ghost(at, revision, text, cx));
                    }
                    Ok(_) => this.status = Some(t!("e3-no-other")),
                    Err(e) => this.set_answer(
                        StatusAnswer::failure(t!("e3-no-other-why", why = e.to_string())),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs the plugins' inspections that check `path` after a pause (`SPEC-0166` behaviour 1–2):
    /// each in the background with the inspection budget; the findings go to the editor while its
    /// text is still the one checked. A plugin that fails is named in the status bar.
    pub(super) fn schedule_plugin_inspections(&mut self, path: &Path, cx: &mut Context<Self>) {
        let wanted: Vec<(ferris_idea_plugins::Plugin, String, bool)> = self
            .plugins
            .iter()
            .flat_map(|p| {
                let project_read = p
                    .manifest
                    .permissions
                    .contains(&ferris_idea_plugins::Permission::ProjectRead)
                    && self.plugins_dir.as_deref().is_some_and(|d| {
                        ferris_idea_plugins::granted(
                            d,
                            &p.file(),
                            ferris_idea_plugins::Permission::ProjectRead,
                        )
                    });
                p.manifest
                    .actions
                    .iter()
                    .filter(|a| a.inspects(path))
                    .map(move |a| (p.clone(), a.id.clone(), project_read))
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        self.plugin_inspect_request += 1;
        let request = self.plugin_inspect_request;
        let path = path.to_path_buf();
        let rel = path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        let language =
            ferris_idea_languages::LanguageId::detect(&path).map(|l| l.lsp_id().to_owned());
        let root = self.root.clone();
        let log = self.plugin_file_log();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(PLUGIN_INSPECT_PAUSE_MS))
                .await;
            let Ok(Some(text)) = this.update(cx, |this, cx| {
                (this.plugin_inspect_request == request)
                    .then(|| editor.read(cx).state.buffer.text())
            }) else {
                return;
            };
            let context = ferris_idea_plugins::InspectContext {
                path: rel,
                language,
                text: text.clone(),
            };
            let checked_path = path.clone();
            let results = cx
                .background_spawn(async move {
                    // Not by themselves on a file a plugin could not read (SPEC-0156 v4
                    // behaviour 12).
                    if ferris_idea_plugins::guarded(&root, &checked_path).is_some() {
                        return Vec::new();
                    }
                    wanted
                        .into_iter()
                        .map(|(plugin, id, project_read)| {
                            let access = ferris_idea_plugins::Access {
                                root: Some(root.clone()),
                                project_read,
                                network: None,
                                log: log.clone(),
                            };
                            (
                                plugin.manifest.name.clone(),
                                plugin.run_inspect(&id, &context, access),
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let mut all = Vec::new();
                for (name, result) in results {
                    match result {
                        Ok(found) => all.extend(found.into_iter().map(|f| (name.clone(), f))),
                        Err(e) => this.status = Some(e.to_string()),
                    }
                }
                use crate::diagnostics_model::Severity;
                let shown = all
                    .iter()
                    .map(|(name, f)| {
                        let severity = match f.level {
                            ferris_idea_plugins::FindingLevel::Error => Severity::Error,
                            ferris_idea_plugins::FindingLevel::Warning => Severity::Warning,
                            ferris_idea_plugins::FindingLevel::Weak => Severity::Weak,
                        };
                        (f.start..f.end, severity, format!("{name}: {}", f.message))
                    })
                    .collect();
                editor.update(cx, |e, cx| e.set_plugin_problems(&text, shown, cx));
                this.plugin_findings.insert(path.clone(), (text, all));
                cx.notify();
            });
        })
        .detach();
    }

    /// The quick fixes of plugins' findings at char offset `at` of `text` in `path`, as byte edits
    /// (`SPEC-0166` behaviour 3); none when the findings were made for another text.
    pub(super) fn plugin_fixes_at(
        &self,
        path: &Path,
        text: &str,
        at: usize,
    ) -> Vec<ferris_idea_languages::inspections::Fix> {
        let Some((checked, found)) = self.plugin_findings.get(path) else {
            return Vec::new();
        };
        if checked != text {
            return Vec::new();
        }
        found
            .iter()
            .filter(|(_, f)| f.start <= at && at <= f.end)
            .filter_map(|(_, f)| f.fix.as_ref())
            .map(|fix| ferris_idea_languages::inspections::Fix {
                title: fix.title.clone(),
                edits: fix
                    .edits
                    .iter()
                    .map(|e| ferris_idea_languages::jvm::TextEdit {
                        range: byte_of(text, e.start)..byte_of(text, e.end),
                        text: e.text.clone(),
                    })
                    .collect(),
                learn: None,
                keep: None,
                bundle_key: None,
                action: None,
            })
            .collect()
    }

    /// Plugins' findings of `path` (tests).
    pub fn plugin_findings(&self, path: &Path) -> Vec<String> {
        self.plugin_findings
            .get(path)
            .map(|(_, f)| {
                f.iter()
                    .map(|(n, f)| format!("{n}: {}", f.message))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The inline suggestions shown at the caret and the index of the one shown (tests).
    pub fn inline_suggestions(&self) -> Option<(&[String], usize)> {
        self.inline_alternatives
            .as_ref()
            .map(|a| (a.shown.as_slice(), a.index))
    }

    /// After a pause in typing, asks the AI endpoint for a completion at the caret of `path` and
    /// shows it as grey text, when Settings › Tools › AI Assistant has inline completion on, the
    /// caret ends its line's code and nothing changed meanwhile (`SPEC-0157` behaviour 3).
    pub(super) fn schedule_inline_completion(&mut self, path: &Path, cx: &mut Context<Self>) {
        let settings = crate::appearance::ide_settings(cx).ai;
        if !(settings.enabled && settings.inline_completion) {
            return;
        }
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        // The rest of a suggestion a part was taken from stays; nothing new is asked while it is
        // shown (SPEC-0162 v3 behaviour 3).
        if editor.read(cx).ghost().is_some() {
            self.inline_request += 1;
            self.inline_alternatives = None;
            return;
        }
        self.request_inline_completion(path, editor, settings, false, cx);
    }

    /// `CallInlineCompletionAction` (⇧⌥\, `SPEC-0162` v3 behaviour 4): asks for a suggestion at
    /// the caret now, at any place in the line, also while automatic inline completion is off; when
    /// nothing can be asked the status bar says why.
    pub(super) fn call_inline_completion(&mut self, path: &Path, cx: &mut Context<Self>) {
        let settings = crate::appearance::ide_settings(cx).ai;
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        let why = if !settings.enabled {
            Some(t!("e3-inline-off"))
        } else if ferris_idea_ai::subscription::Cli::from_id(&settings.subscription).is_none()
            && (ferris_idea_ai::completion_settings(&settings)
                .endpoint
                .trim()
                .is_empty()
                || ferris_idea_ai::completion_settings(&settings)
                    .model
                    .trim()
                    .is_empty())
        {
            Some(t!("e3-inline-no-endpoint"))
        } else {
            let e = editor.read(cx);
            (e.state.carets.carets().len() != 1 || !e.state.carets.primary().is_empty())
                .then(|| t!("e3-inline-caret"))
        };
        if let Some(why) = why {
            self.status = Some(why);
            cx.notify();
            return;
        }
        self.status = Some(t!("e3-inline-asking"));
        cx.notify();
        self.request_inline_completion(path, editor, settings, true, cx);
    }

    /// Asks for an inline suggestion at the caret of `path`, after the pause unless `now` (the
    /// person's key), and shows it (`SPEC-0157` behaviour 3, `SPEC-0162` v3 behaviour 4).
    fn request_inline_completion(
        &mut self,
        path: &Path,
        editor: Entity<EditorView>,
        settings: ferris_idea_core::AiSettings,
        now: bool,
        cx: &mut Context<Self>,
    ) {
        self.inline_request += 1;
        self.inline_alternatives = None;
        let request = self.inline_request;
        let path = path.to_path_buf();
        let language = ferris_idea_languages::LanguageId::detect(&path)
            .map_or("text", |l| l.lsp_id())
            .to_owned();
        cx.spawn(async move |this, cx| {
            if !now {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(INLINE_PAUSE_MS))
                    .await;
            }
            let Ok(Some((at, revision, before, after))) = this.update(cx, |this, cx| {
                if this.inline_request != request {
                    return None;
                }
                let e = editor.read(cx);
                let primary = e.state.carets.primary();
                if e.state.carets.carets().len() != 1 || !primary.is_empty() {
                    return None;
                }
                let text = e.state.buffer.text();
                let byte = byte_of(&text, primary.head);
                let rest = text[byte..].split('\n').next().unwrap_or_default();
                // Where the line's code ends at the caret, or only closing brackets, quotes and
                // separators follow it (SPEC-0162 behaviour 1); on the person's key anywhere.
                if !now && (!mid_line_ok(rest) || text[..byte].trim().is_empty()) {
                    return None;
                }
                Some((
                    primary.head,
                    e.revision(),
                    text[..byte].to_owned(),
                    text[byte..].to_owned(),
                ))
            }) else {
                return;
            };
            let (path_owned, language_owned, before_owned, after_owned) = (
                path.clone(),
                language.clone(),
                before.clone(),
                after.clone(),
            );
            let answer = cx
                .background_spawn(async move {
                    // The key stored for the completion endpoint's host (SPEC-0157 v3
                    // behaviour 6).
                    let key = ferris_idea_ai::completion_key(
                        &ferris_idea_database::SystemStore,
                        &settings,
                    );
                    ferris_idea_ai::inline_completion(
                        &settings,
                        key.as_deref(),
                        &language,
                        &before,
                        &after,
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.inline_request != request {
                    return;
                }
                match &answer {
                    // An error is named once while typing, every time on the person's key
                    // (SPEC-0157 v3 behaviour 7).
                    Err(e) => {
                        let e = t!("e3-inline-failed", why = e.to_string());
                        if now || this.inline_error.as_deref() != Some(e.as_str()) {
                            this.status = Some(e.clone());
                            this.inline_error = Some(e);
                            cx.notify();
                        }
                    }
                    Ok(text) if text.is_empty() && now => {
                        this.status = Some(t!("e3-inline-none"));
                        cx.notify();
                    }
                    Ok(_) if now => {
                        this.status = None;
                        cx.notify();
                    }
                    Ok(_) => {}
                }
                if let Ok(text) = answer
                    && !text.is_empty()
                {
                    this.inline_alternatives = Some(InlineAlternatives {
                        path: path_owned.clone(),
                        at,
                        revision,
                        language: language_owned.clone(),
                        before: before_owned.clone(),
                        after: after_owned.clone(),
                        shown: vec![text.clone()],
                        index: 0,
                    });
                    editor.update(cx, |e, cx| e.set_ghost(at, revision, text, cx));
                }
            });
        })
        .detach();
    }

    /// Runs an `edit` action with the active editor's context and the project access the user
    /// granted; applies its edits as one undo step, its selection, message and file to open
    /// (`SPEC-0156` behaviours 1–5).
    pub(super) fn run_plugin_edit(
        &mut self,
        plugin: ferris_idea_plugins::Plugin,
        action: ferris_idea_plugins::ActionInfo,
        editor: Entity<EditorView>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(path) = self.active_path() else {
            return true;
        };
        let context = {
            let e = editor.read(cx);
            let primary = e.state.carets.primary();
            let range = primary.range();
            let s = e.status();
            ferris_idea_plugins::EditorContext {
                path: path
                    .strip_prefix(&self.root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned(),
                language: ferris_idea_languages::LanguageId::detect(&path)
                    .map(|l| l.lsp_id().to_owned()),
                text: e.state.buffer.text(),
                selection_start: range.start,
                selection_end: range.end,
                line: s.line - 1,
                column: s.column - 1,
            }
        };
        let project_read = plugin
            .manifest
            .permissions
            .contains(&ferris_idea_plugins::Permission::ProjectRead)
            && self.plugins_dir.as_deref().is_some_and(|d| {
                ferris_idea_plugins::granted(
                    d,
                    &plugin.file(),
                    ferris_idea_plugins::Permission::ProjectRead,
                )
            });
        let log = self.plugin_file_log();
        let access = ferris_idea_plugins::Access {
            root: Some(self.root.clone()),
            project_read,
            network: None,
            log: log.clone(),
        };
        let plugin_file = plugin.file();
        let id = action.id.clone();
        let before = context.text.clone();
        let task = cx
            .background_executor()
            .spawn(async move { plugin.run_edit(&id, &context, access) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(r) => {
                        // A text changed while the plugin ran is left alone.
                        if editor.read(cx).state.buffer.text() != before {
                            this.status = Some(t!("e3-text-changed", title = action.title.clone()));
                            cx.notify();
                            return;
                        }
                        let ranges: Vec<(std::ops::Range<usize>, String)> = r
                            .edits
                            .iter()
                            .map(|e| (e.start..e.end, e.text.clone()))
                            .collect();
                        editor.update(cx, |e, cx| {
                            if !ranges.is_empty() {
                                e.replace_ranges(&ranges, cx);
                            }
                            if let Some([a, b]) = r.select {
                                let len = e.state.buffer.len_chars();
                                e.select_range(a.min(len)..b.min(len), cx);
                            }
                        });
                        this.status =
                            Some(r.message.clone().unwrap_or_else(|| {
                                t!("e3-plugin-done", title = action.title.clone())
                            }));
                        // Only a file the plugin could read: an own source that is no secret
                        // by its name (SPEC-0156 v3 behaviour 11); a refusal is logged.
                        if let Some(open) = r.open
                            && let Some(target) = ferris_idea_plugins::openable(
                                &this.root,
                                &open.path,
                                log.as_deref(),
                                &plugin_file,
                            )
                        {
                            this.pending_plugin_open = Some((target, open.line));
                        }
                    }
                    Err(e) => this.status = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        true
    }
}

/// The guarded action's buttons: Cancel first, so it is the default (Return), Escape's answer and
/// the focused one (Space); only a deliberate choice runs the action (`SPEC-0281` v3 behaviour 8).
fn guard_buttons([cancel, run]: [&'static str; 2]) -> [gpui::PromptButton; 2] {
    [
        gpui::PromptButton::cancel(cancel),
        gpui::PromptButton::new(run),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0281` v3 behaviour 8, AK-7: Space and Return cancel a plugin's guarded action.
    #[test]
    fn the_guard_question_focuses_cancel() {
        let buttons = guard_buttons(["Cancel", "Run on This File"]);
        assert_eq!(gpui::prompt_focused_answer(&buttons), Some(0));
        let cancels = |b: &gpui::PromptButton| matches!(b, gpui::PromptButton::Cancel(_));
        assert!(cancels(&buttons[0]) && !cancels(&buttons[1]));
        assert_eq!(buttons[1].label().as_ref(), "Run on This File");
    }
}
