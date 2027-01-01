//! The Problems tool window and code inspection in the workbench: the inspect dialog, findings, fixes,
//! the preview and the panel. Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::t;

impl WorkbenchView {
    /// Problems of the active file, or of all open files (SPEC-0092 behaviour 2).
    pub fn problems_list(&self, cx: &gpui::App) -> Vec<crate::problems_model::Located> {
        match self.problems_scope {
            crate::problems_model::Scope::File => self
                .active_path()
                .as_ref()
                .and_then(|p| self.editors.get(p).map(|e| e.read(cx).located_problems(p)))
                .unwrap_or_default(),
            // Errors of the open files and those the servers published for other files
            // (SPEC-0092 v3 behaviour 7).
            crate::problems_model::Scope::Project => self
                .editors
                .iter()
                .flat_map(|(p, e)| e.read(cx).located_problems(p))
                .chain(
                    self.pool_pending
                        .iter()
                        .filter(|(path, _)| !self.editors.contains_key(*path))
                        .flat_map(|(path, found)| {
                            found
                                .iter()
                                .filter(|d| crate::problem_marks::lsp_error(&d.severity))
                                .map(|d| crate::problems_model::Located {
                                    path: path.clone(),
                                    line: d.start_line as usize,
                                    column: d.start_character as usize,
                                    offset: 0,
                                    severity: crate::diagnostics_model::Severity::Error,
                                    message: match &d.source {
                                        Some(s) => format!("{s}: {}", d.message),
                                        None => d.message.clone(),
                                    },
                                    inspection: None,
                                })
                        }),
                )
                .filter(|p| p.severity == crate::diagnostics_model::Severity::Error)
                .collect(),
            crate::problems_model::Scope::Inspection => self.inspection.clone(),
        }
    }

    /// Compares the clipboard with the selection, or the whole file without one, in the diff view
    /// (SPEC-0275 v6 behaviour 14b).
    pub fn compare_with_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let (text, selected) = {
            let e = editor.read(cx);
            match e.selection_range() {
                Some(r) => (e.state.buffer.slice(r).unwrap_or_default(), true),
                None => (e.state.buffer.text(), false),
            }
        };
        let clipboard = cx.read_from_clipboard().and_then(|c| c.text());
        let Some(rows) = crate::context_menu::clipboard_comparison(clipboard.as_deref(), &text)
        else {
            self.status = Some(t!("problems-clipboard-empty"));
            cx.notify();
            return;
        };
        let name = self
            .active_path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let right = if selected {
            ferris_idea_i18n::t!("diff-selection", name = &name)
        } else {
            name.clone()
        };
        let view = cx.new(|cx| {
            let clipboard = ferris_idea_i18n::t!("diff-clipboard");
            let title = ferris_idea_i18n::t!("diff-versus", left = &clipboard, right = &right);
            DiffView::new(title, rows, cx).with_sides(&clipboard, &right)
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

    /// Runs Ferris IDEA's inspections over every project file in the background and lists the results
    /// in the Problems tool window's Inspection tab (`InspectCode`, SPEC-0098 behaviour 4).
    pub fn inspect_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // First the scope dialog (SPEC-0098 v3 behaviour 7), for every inspection.
        self.inspect_only = None;
        self.copyright_dialog = false;
        let choices = crate::problems_model::InspectScope::choices(self.active_path().as_deref());
        self.inspect_dialog = Some((choices, 0));
        window.focus(&self.inspect_dialog_focus, cx);
        cx.notify();
    }

    /// The scope dialog of Inspect Code, if it is open: its choices as labels and the chosen one.
    pub fn inspect_dialog(&self) -> Option<(Vec<String>, usize)> {
        self.inspect_dialog
            .as_ref()
            .map(|(choices, at)| (choices.iter().map(|c| c.label(&self.root)).collect(), *at))
    }

    pub(super) fn on_inspect_dialog_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((choices, at)) = self.inspect_dialog.as_mut() else {
            return;
        };
        let n = choices.len().max(1);
        // The first and the last choice (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge(&event.keystroke, choices.len()) {
            *at = to;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => *at = (*at + 1) % n,
            "up" => *at = (*at + n - 1) % n,
            "enter" => self.confirm_inspect_dialog(window, cx),
            "escape" => {
                self.inspect_dialog = None;
                self.focus_active(window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Analyze in the scope dialog: runs Inspect Code over the chosen scope.
    pub fn confirm_inspect_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((choices, at)) = self.inspect_dialog.take() else {
            return;
        };
        let scope = choices
            .get(at)
            .cloned()
            .unwrap_or(crate::problems_model::InspectScope::Project);
        if std::mem::take(&mut self.copyright_dialog) {
            self.update_copyright_in(&scope, cx);
            self.focus_active(window, cx);
            return;
        }
        self.run_inspection(scope, window, cx);
    }

    pub(super) fn inspect_dialog_overlay(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let (choices, at) = self.inspect_dialog.as_ref()?;
        let p = Palette::current();
        let rows = choices.iter().enumerate().map(|(i, choice)| {
            div()
                .id(("inspect-scope", i))
                .h(px(26.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(4.))
                .when(i == *at, |d| d.bg(c(p.tree_selection)))
                .when(i != *at, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                .child(if i == *at { "◉" } else { "○" })
                .child(choice.label(&self.root))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    if let Some((_, at)) = this.inspect_dialog.as_mut() {
                        *at = i;
                    }
                    cx.notify();
                }))
        });
        let button = |id: &'static str, label: String, primary: bool| {
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded(px(4.))
                .border_1()
                .border_color(c(p.separator))
                .when(primary, |d| d.bg(c(p.tree_selection)))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(label)
        };
        Some(
            self.dialog_layer(
                super::dialog_keys::Dialog::Inspect,
                120.,
                div()
                    .id("inspect-dialog")
                    .track_focus(&self.inspect_dialog_focus)
                    .on_key_down(cx.listener(Self::on_inspect_dialog_key))
                    .occlude()
                    .w(px(460.))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .bg(c(p.island))
                    .border_1()
                    .border_color(c(p.separator))
                    .rounded(px(8.))
                    .shadow_lg()
                    .text_color(c(p.ui_text))
                    .child(div().font_weight(gpui::FontWeight::SEMIBOLD).pb_1().child(
                        match self.inspect_only {
                            _ if self.copyright_dialog => t!("problems-scope-copyright"),
                            Some(id) => t!(
                                "problems-scope-one",
                                name = crate::inspection_words::name(id)
                            ),
                            None => t!("problems-scope-inspect"),
                        },
                    ))
                    .children(rows)
                    .when(!self.copyright_dialog, |d| {
                        d.child(
                            div()
                                .pt_2()
                                .flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .text_color(c(p.ui_muted))
                                        .child(t!("problems-profile")),
                                )
                                .child(t!("problems-profile-default"))
                                .child(
                                    div()
                                        .id("inspect-dialog-profile")
                                        .text_color(c(p.link))
                                        .cursor_pointer()
                                        .child(t!("problems-configure"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.inspect_dialog = None;
                                            this.open_inspection_settings(None, window, cx);
                                        })),
                                ),
                        )
                    })
                    .child(
                        div()
                            .pt_2()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                crate::modal_layer::dialog_button(
                                    "inspect-dialog-cancel",
                                    ferris_idea_i18n::t!("common-cancel"),
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.inspect_dialog = None;
                                        this.focus_active(window, cx);
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                button(
                                    "inspect-dialog-analyze",
                                    if self.copyright_dialog {
                                        t!("problems-run")
                                    } else {
                                        t!("problems-analyze")
                                    },
                                    true,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.confirm_inspect_dialog(window, cx),
                                )),
                            ),
                    ),
                cx,
            ),
        )
    }

    /// Runs the inspections over `scope` in the background and shows the results tree in the
    /// Problems tool window (SPEC-0098 v3 behaviour 8).
    pub fn run_inspection(
        &mut self,
        scope: crate::problems_model::InspectScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_problems = true;
        self.problems_scope = crate::problems_model::Scope::Inspection;
        self.problems_selected = None;
        self.inspection_folded.clear();
        self.inspect_scope = scope.clone();
        window.focus(&self.problems_focus, cx);
        if self.inspecting {
            cx.notify();
            return;
        }
        self.inspecting = true;
        cx.notify();
        let root = self.root.clone();
        let only = self.inspect_only;
        let task = cx.background_executor().spawn(async move {
            // The whole project: its own sources. The current file or its folder: whatever it is,
            // because it was named (SPEC-0098 v8 behaviour 16).
            let chosen = ferris_idea_languages::inspections::inspection_files(&root, scope.place());
            let note = chosen.not_inspected;
            // One inspection only after "Run inspection on…" (SPEC-0098 v4 behaviour 10).
            let placed = ferris_idea_languages::inspections::inspect_project_only(
                &root,
                &chosen.files,
                only,
            );
            // Inspections with a fix get the Fix all button (SPEC-0098 v3 behaviour 8).
            let fixable: std::collections::BTreeSet<&'static str> = placed
                .iter()
                .filter(|f| f.fix.is_some())
                .map(|f| f.id)
                .collect();
            let found = placed
                .into_iter()
                .map(|f| crate::problems_model::Located {
                    path: root.join(&f.path),
                    line: f.line,
                    column: f.column,
                    offset: f.offset,
                    severity: match f.level {
                        ferris_idea_languages::inspections::Level::Error => {
                            crate::diagnostics_model::Severity::Error
                        }
                        ferris_idea_languages::inspections::Level::Warning => {
                            crate::diagnostics_model::Severity::Warning
                        }
                        ferris_idea_languages::inspections::Level::Weak
                        | ferris_idea_languages::inspections::Level::Info => {
                            crate::diagnostics_model::Severity::Weak
                        }
                    },
                    message: f.message,
                    inspection: Some(f.id),
                })
                .collect::<Vec<_>>();
            (found, fixable, note)
        });
        cx.spawn(async move |this, cx| {
            let (found, fixable, note) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.inspection = found;
                this.inspection_fixable = fixable;
                this.inspection_note = note;
                this.inspecting = false;
                // The run refreshed the reference index (SPEC-0098 v12 behaviour 26).
                this.recheck_unused_in_editors(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether an Inspect Code run is in progress.
    pub fn inspecting(&self) -> bool {
        self.inspecting
    }

    /// What the last Inspect Code run left out (libraries and ignored files), in one line, if
    /// anything (`SPEC-0098` v8 behaviour 16).
    pub fn inspection_note(&self) -> Option<&str> {
        self.inspection_note.as_deref()
    }

    /// The rows the Problems tool window shows, as text, if it is shown (for tests).
    pub fn problems_rows(&self, cx: &gpui::App) -> Option<Vec<String>> {
        use crate::problems_model::TreeRow;
        let name = |path: &Path| {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        self.show_problems.then(|| {
            if self.problems_scope == crate::problems_model::Scope::Inspection {
                return crate::problems_model::inspection_tree(
                    &self.inspection,
                    &self.inspection_folded,
                )
                .iter()
                .map(|r| match r {
                    TreeRow::Root { count } => t!("problems-results-count", n = *count),
                    TreeRow::Inspection { name, count, .. } => format!("{name} ({count})"),
                    TreeRow::File { path, count, .. } => format!("{} ({count})", name(path)),
                    TreeRow::Finding(p) => {
                        format!("{}:{} {}", p.line + 1, p.column + 1, p.message)
                    }
                })
                .collect();
            }
            self.problem_rows(cx)
                .iter()
                .map(|r| match r {
                    crate::problems_model::Row::File { path, .. } => name(path),
                    crate::problems_model::Row::Group { name, count } => {
                        format!("{name} ({count})")
                    }
                    crate::problems_model::Row::Problem(p) => {
                        format!("{}:{} {}", p.line + 1, p.column + 1, p.message)
                    }
                })
                .collect()
        })
    }

    /// The rows of the File and Project Errors tabs with the toolbar's choices.
    pub(super) fn problem_rows(&self, cx: &gpui::App) -> Vec<crate::problems_model::Row> {
        crate::problems_model::rows_with(
            &self.problems_list(cx),
            self.problems_scope,
            &self.problems_options,
        )
    }

    /// Changes a choice of the File tab's toolbar (SPEC-0092 v3 behaviour 8).
    pub fn set_problems_options(
        &mut self,
        options: crate::problems_model::ViewOptions,
        cx: &mut Context<Self>,
    ) {
        self.problems_options = options;
        self.problems_selected = None;
        cx.notify();
    }

    /// The text of a file: its editor's buffer, else the file on disk.
    pub(super) fn file_text(&self, path: &Path, cx: &gpui::App) -> Option<String> {
        match self.editors.get(path) {
            Some(e) => Some(e.read(cx).state.buffer.text()),
            None => std::fs::read_to_string(path).ok(),
        }
    }

    /// Applies byte edits of `text` to `path`: through its editor as one undo step, else on disk.
    pub(super) fn apply_text_edits(
        &mut self,
        path: &Path,
        text: &str,
        edits: &[ferris_idea_languages::jvm::TextEdit],
        cx: &mut Context<Self>,
    ) -> bool {
        if edits.is_empty() {
            return false;
        }
        if let Some(editor) = self.editors.get(path).cloned() {
            apply_byte_edits(&editor, text, edits, true, cx);
            return true;
        }
        let mut out = text.to_owned();
        let mut sorted = edits.to_vec();
        sorted.sort_by_key(|e| std::cmp::Reverse(e.range.start));
        for e in sorted {
            if e.range.end <= out.len() && out.is_char_boundary(e.range.start) {
                out.replace_range(e.range.clone(), &e.text);
            }
        }
        match std::fs::write(path, out) {
            Ok(()) => true,
            Err(e) => {
                self.say_failure(t!(
                    "problems-not-written",
                    path = path.display().to_string(),
                    why = e.to_string()
                ));
                false
            }
        }
    }

    /// Fixes one finding of the results, or suppresses it for its statement, and drops it from
    /// the tree (SPEC-0098 v3 behaviour 8).
    pub fn fix_inspection_finding(
        &mut self,
        found: &crate::problems_model::Located,
        suppress: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = found.inspection else {
            return;
        };
        let Some(text) = self.file_text(&found.path, cx) else {
            return;
        };
        let at = byte_of(&text, self.char_offset_of(&text, found));
        let edits = if suppress {
            ferris_idea_languages::inspections::suppress(
                &text,
                at,
                id,
                ferris_idea_languages::inspections::SuppressScope::Statement,
            )
            .unwrap_or_default()
        } else {
            ferris_idea_languages::inspections::findings_at(&found.path, &text, at)
                .into_iter()
                .filter(|f| f.id == id)
                .find_map(|f| f.fix)
                .map(|f| f.edits)
                .unwrap_or_default()
        };
        if self.apply_text_edits(&found.path, &text, &edits, cx) {
            self.inspection.retain(|p| p != found);
            self.status = Some(if suppress {
                t!("problems-suppressed")
            } else {
                t!("problems-fixed")
            });
        } else {
            self.status = Some(t!("problems-nothing-to-change"));
        }
        cx.notify();
    }

    /// Fixes every listed finding of inspection `id`, file by file (SPEC-0098 v3 behaviour 8).
    pub fn fix_inspection_all(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let mut paths: Vec<PathBuf> = self
            .inspection
            .iter()
            .filter(|p| p.inspection == Some(id))
            .map(|p| p.path.clone())
            .collect();
        paths.sort();
        paths.dedup();
        let mut fixed = 0;
        for path in paths {
            let Some(text) = self.file_text(&path, cx) else {
                continue;
            };
            let edits = ferris_idea_languages::inspections::fix_all(&path, &text, id);
            if self.apply_text_edits(&path, &text, &edits, cx) {
                fixed += 1;
                self.inspection
                    .retain(|p| !(p.inspection == Some(id) && p.path == path));
            }
        }
        self.status = Some(t!("problems-fixed-files", n = fixed));
        cx.notify();
    }

    /// The char offset of a result: its line and column in `text` (results of closed files carry
    /// no offset of the current text).
    pub(super) fn char_offset_of(
        &self,
        text: &str,
        found: &crate::problems_model::Located,
    ) -> usize {
        text.split('\n')
            .take(found.line)
            .map(|l| l.chars().count() + 1)
            .sum::<usize>()
            + found.column
    }

    /// Shows or hides the Problems tool window (`ActivateProblemsViewToolWindow`, behaviour 1).
    pub fn toggle_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_problems && self.problems_focus.is_focused(window) {
            self.show_problems = false;
            self.focus_active(window, cx);
        } else {
            self.show_problems = true;
            self.problems_selected = None;
            window.focus(&self.problems_focus, cx);
        }
        cx.notify();
    }

    /// Switches between the file and the project tab.
    pub fn set_problems_scope(
        &mut self,
        scope: crate::problems_model::Scope,
        cx: &mut Context<Self>,
    ) {
        self.problems_scope = scope;
        self.problems_selected = None;
        cx.notify();
    }

    /// Opens the problem in row `i` with the caret on it (behaviour 3).
    pub(super) fn open_problem(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let found = if self.problems_scope == crate::problems_model::Scope::Inspection {
            match crate::problems_model::inspection_tree(&self.inspection, &self.inspection_folded)
                .get(i)
                .cloned()
            {
                Some(crate::problems_model::TreeRow::Finding(p)) => p,
                _ => return,
            }
        } else {
            match self.problem_rows(cx).get(i).cloned() {
                Some(crate::problems_model::Row::Problem(p)) => p,
                _ => return,
            }
        };
        self.open_located(&found, window, cx);
    }

    /// Opens a listed problem's file with the caret at the problem.
    pub(super) fn open_located(
        &mut self,
        p: &crate::problems_model::Located,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_place(cx);
        self.open(&p.path, window, cx);
        if let Some(editor) = self.editors.get(&p.path).cloned() {
            // Results of other files and of Inspect Code carry their line and column.
            let offset = if p.offset == 0 && (p.line > 0 || p.column > 0) {
                let text = editor.read(cx).state.buffer.text();
                self.char_offset_of(&text, p)
            } else {
                p.offset
            };
            editor.update(cx, |e, cx| e.select_range(offset..offset, cx));
        }
        cx.notify();
    }

    pub(super) fn on_problems_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.problems_scope == crate::problems_model::Scope::Inspection {
            self.on_inspection_key(event, window, cx);
            return;
        }
        let rows = self.problem_rows(cx);
        // The first and the last problem (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge_among(
            &event.keystroke,
            rows.len(),
            crate::list_nav::Keys::ALL,
            |i| matches!(rows[i], crate::problems_model::Row::Problem(_)),
        ) {
            self.problems_selected = Some(to);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "up" | "down" => {
                self.problems_selected = crate::problems_model::step(
                    &rows,
                    self.problems_selected,
                    event.keystroke.key == "down",
                );
            }
            "enter" => {
                if let Some(i) = self.problems_selected {
                    self.open_problem(i, window, cx);
                }
            }
            "escape" => {
                self.focus_active(window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Keys of the results tree: Up/Down select, ←/→ fold and unfold, Enter opens a finding
    /// (SPEC-0098 v3 behaviour 8).
    pub(super) fn on_inspection_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree =
            crate::problems_model::inspection_tree(&self.inspection, &self.inspection_folded);
        let n = tree.len();
        // The first and the last row of the results (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge(&event.keystroke, n) {
            self.problems_selected = Some(to);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "down" if n > 0 => {
                self.problems_selected = Some(self.problems_selected.map_or(0, |i| (i + 1) % n))
            }
            "up" if n > 0 => {
                self.problems_selected =
                    Some(self.problems_selected.map_or(n - 1, |i| (i + n - 1) % n))
            }
            "left" | "right" => {
                let fold = event.keystroke.key == "left";
                if let Some(key) = self
                    .problems_selected
                    .and_then(|i| tree.get(i))
                    .and_then(|r| r.fold_key())
                {
                    if fold {
                        self.inspection_folded.insert(key);
                    } else {
                        self.inspection_folded.remove(&key);
                    }
                }
            }
            "enter" => {
                if let Some(i) = self.problems_selected {
                    self.open_problem(i, window, cx);
                }
            }
            "escape" => self.focus_active(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn problems_panel(&self, focused: bool, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::problems_model::{Row, Scope, TreeRow};
        let p = Palette::current();
        let list = self.problems_list(cx);
        let file_count = if self.problems_scope == Scope::File {
            list.len()
        } else {
            self.active_path()
                .and_then(|path| self.editors.get(&path).map(|e| e.read(cx).problems().len()))
                .unwrap_or(0)
        };
        let selected = self.problems_selected;
        // The scopes as content tabs of the shared header (SPEC-0061 v6 behaviour 23).
        let tab = |id: &'static str, label: String, scope: Scope, cx: &mut Context<Self>| {
            let on = self.problems_scope == scope;
            // Declared for the UI driver: switching the tab shows other problems, nothing else
            // (SPEC-0319 v7 behaviour 56).
            let node = crate::semantics::Semantics::new(crate::semantics::Role::Tab)
                .name(label.clone())
                .selected(on)
                .test_id(id)
                .action(crate::semantics::AxAction::Click)
                .effects(&[crate::semantics::Effect::None]);
            crate::metrics::header_tab(id, on, focused)
                .relative()
                .child(label)
                .semantics(node)
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.set_problems_scope(scope, cx)
                }))
                .into_any_element()
        };
        let severity_icon = |s: crate::diagnostics_model::Severity| match s {
            crate::diagnostics_model::Severity::Error => "status/error",
            crate::diagnostics_model::Severity::Warning => "status/warning",
            crate::diagnostics_model::Severity::Weak => "status/info",
        };
        let file_name = |path: &Path| {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let base = |id: (&'static str, usize)| {
            div()
                .id(id)
                .h(px(22.))
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .rounded(px(4.))
                .overflow_hidden()
                .whitespace_nowrap()
        };
        // The File tab's toolbar (SPEC-0092 v3 behaviour 8).
        let options = self.problems_options;
        let toggle = |id: &'static str, glyph: &'static str, on: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .w(px(24.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .when(on, |d| d.bg(c(p.tree_selection)))
                .hover(|s| s.bg(c(p.tree_hover)))
                .text_color(c(p.ui_muted))
                .relative()
                .child(glyph)
                .semantics(
                    crate::semantics::Semantics::new(crate::semantics::Role::Button)
                        .name(match id {
                            "problems-group" => "Group by Inspection",
                            "problems-sort-name" => "Sort by Name",
                            "problems-show-warnings" => "Show Warnings",
                            "problems-show-weak" => "Show Weak Warnings",
                            "problems-preview" => "Open Editor Preview",
                            _ => "Show Quick Fixes",
                        })
                        .checked(on)
                        .test_id(id)
                        .action(crate::semantics::AxAction::Click)
                        .effects(&[crate::semantics::Effect::None]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    let mut o = this.problems_options;
                    match id {
                        "problems-group" => o.group_by_inspection = !o.group_by_inspection,
                        "problems-sort-name" => o.sort_by_name = !o.sort_by_name,
                        "problems-show-warnings" => o.show_warnings = !o.show_warnings,
                        "problems-show-weak" => o.show_weak = !o.show_weak,
                        "problems-preview" => {
                            // The editor preview (SPEC-0092 v4 behaviour 9).
                            this.problems_preview = !this.problems_preview;
                            cx.notify();
                            return;
                        }
                        _ => {
                            // Show quick fixes: open the selected problem and ⌥↩ there.
                            if let Some(i) = this.problems_selected {
                                this.open_problem(i, window, cx);
                                this.focus_active(window, cx);
                                this.show_intentions(window, cx);
                            }
                            return;
                        }
                    }
                    this.set_problems_options(o, cx);
                }))
        };
        let toolbar = (self.problems_scope == Scope::File).then(|| {
            div()
                .flex_none()
                .w(px(30.))
                .pt_1()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .border_r_1()
                .border_color(c(p.separator))
                .child(
                    toggle("problems-group", "☰", options.group_by_inspection, cx)
                        .tip(declared!(PROBLEMS_TOOLBAR, "problems-group")),
                )
                .child(
                    // not-shown: a sign, read out by its tip
                    toggle("problems-sort-name", "Az", options.sort_by_name, cx)
                        .tip(declared!(PROBLEMS_TOOLBAR, "problems-sort-name")),
                )
                .child(
                    toggle("problems-show-warnings", "▲", options.show_warnings, cx)
                        .tip(declared!(PROBLEMS_TOOLBAR, "problems-show-warnings")),
                )
                .child(
                    toggle("problems-show-weak", "△", options.show_weak, cx)
                        .tip(declared!(PROBLEMS_TOOLBAR, "problems-show-weak")),
                )
                .child(
                    toggle("problems-quick-fixes", "💡", false, cx)
                        .tip(declared!(PROBLEMS_TOOLBAR, "problems-quick-fixes")),
                )
                .child(
                    toggle("problems-preview", "◧", self.problems_preview, cx)
                        .tip(declared!(PROBLEMS_TOOLBAR, "problems-preview")),
                )
        });
        let preview = (self.problems_scope == Scope::File && self.problems_preview)
            .then(|| self.problem_preview_pane(cx));
        let body: gpui::AnyElement = if self.problems_scope == Scope::Inspection {
            self.inspection_body(cx).into_any_element()
        } else {
            let rows = self.problem_rows(cx);
            let empty = rows.iter().all(|r| !matches!(r, Row::Problem(_)));
            div()
                .id("problems-list")
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_y_scroll()
                .px_1()
                .when(empty, |d| {
                    d.child(
                        div()
                            .px_3()
                            .py_2()
                            .flex()
                            .gap_2()
                            .text_color(c(p.ui_muted))
                            .child(match self.problems_scope {
                                Scope::File => t!("problems-none-in-file"),
                                _ => t!("problems-none-in-project"),
                            })
                            .when(self.problems_scope == Scope::Project, |d| {
                                d.child(
                                    div()
                                        .id("problems-run-inspect")
                                        .relative()
                                        .text_color(c(p.link))
                                        .cursor_pointer()
                                        .child(t!("menu-inspect-code"))
                                        .semantics(
                                            crate::semantics::Semantics::new(
                                                crate::semantics::Role::Link,
                                            )
                                            .name(t!("menu-inspect-code"))
                                            .test_id("problems-run-inspect")
                                            .action(crate::semantics::AxAction::Click)
                                            .effects(&[crate::semantics::Effect::None]),
                                        )
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.inspect_code(window, cx)
                                        })),
                                )
                            }),
                    )
                })
                .children(rows.into_iter().enumerate().filter_map(|(i, row)| {
                    let on = Some(i) == selected;
                    Some(match row {
                        Row::File {
                            path,
                            errors,
                            warnings,
                        } => {
                            if empty {
                                return None;
                            }
                            let name = file_name(&path);
                            let dir = path
                                .parent()
                                .and_then(|d| d.strip_prefix(&self.root).ok())
                                .map(|d| d.display().to_string())
                                .unwrap_or_default();
                            base(("problem", i))
                                .child(icon(ferris_idea_ui::icons::file_icon(&name)))
                                .child(div().flex_none().child(name))
                                .child(div().flex_none().text_color(c(p.ui_dim)).child(dir))
                                .child(div().text_color(c(p.ui_muted)).child(
                                    if self.problems_scope == Scope::File {
                                        crate::problems_model::problem_count(errors + warnings)
                                    } else {
                                        crate::problems_model::counts(errors, warnings)
                                    },
                                ))
                                .into_any_element()
                        }
                        Row::Group { name, count } => base(("problem", i))
                            .pl(px(20.))
                            .child(div().flex_none().child(name))
                            .child(div().text_color(c(p.ui_dim)).child(format!("{count}")))
                            .into_any_element(),
                        Row::Problem(q) => base(("problem", i))
                            .relative()
                            .semantics(
                                crate::semantics::Semantics::new(crate::semantics::Role::ListItem)
                                    .name(format!(
                                        "{} :{}",
                                        crate::finding_words::problem(&q.message, q.inspection),
                                        q.line + 1
                                    ))
                                    .selected(on)
                                    .test_id(format!("problem-{i}"))
                                    .action(crate::semantics::AxAction::Click)
                                    .effects(&[crate::semantics::Effect::None]),
                            )
                            .pl(px(28.))
                            .when(on, |d| d.bg(c(p.tree_selection)))
                            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(icon(severity_icon(q.severity)))
                            .child(
                                div()
                                    .flex_shrink_1()
                                    .min_w_0()
                                    .text_ellipsis()
                                    .child(crate::finding_words::problem(&q.message, q.inspection)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(c(if on { p.ui_muted } else { p.ui_dim }))
                                    .child(format!(":{}", q.line + 1)),
                            )
                            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                                this.problems_selected = Some(i);
                                if e.click_count() > 1 {
                                    this.open_problem(i, window, cx);
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                    })
                }))
                .into_any_element()
        };
        let _ = TreeRow::Root { count: 0 };
        div()
            .id("problems-panel")
            .track_focus(&self.problems_focus)
            .on_key_down(cx.listener(Self::on_problems_key))
            .size_full()
            .flex()
            .flex_col()
            .group(tool_window_group(ToolWindow::Problems))
            .child({
                let tabs = vec![
                    tab(
                        "problems-file",
                        crate::problems_model::file_tab_label(file_count),
                        Scope::File,
                        cx,
                    ),
                    tab(
                        "problems-project",
                        t!("problems-project-errors"),
                        Scope::Project,
                        cx,
                    ),
                    tab(
                        "problems-inspection",
                        self.inspect_scope.tab_for(self.inspect_only),
                        Scope::Inspection,
                        cx,
                    ),
                ];
                // `SPEC-0313` behaviour 3: the selected problem, else all listed.
                let attach = (crate::appearance::ide_settings(cx).ai.enabled && !list.is_empty())
                    .then(|| {
                        crate::metrics::button("problems-ai-attach", t!("problems-attach"), false)
                            .relative()
                            .semantics(
                                crate::semantics::Semantics::new(crate::semantics::Role::Button)
                                    .name(t!("problems-attach"))
                                    .test_id("problems-ai-attach")
                                    .action(crate::semantics::AxAction::Click)
                                    .effects(&[crate::semantics::Effect::None]),
                            )
                            .tip(declared!(PROBLEMS_TOOLBAR, "problems-ai-attach"))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.ai_attach_problems(window, cx)
                            }))
                            .into_any_element()
                    });
                self.tool_window_header(
                    ToolWindow::Problems,
                    crate::button_names::window_name(ToolWindow::Problems).into_any_element(),
                    tabs,
                    attach.into_iter().collect(),
                    focused,
                    cx,
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .children(toolbar)
                    .child(body)
                    .children(preview),
            )
    }

    /// The selected problem of the File tab with its end, for the preview.
    pub(super) fn previewed_problem(
        &self,
        cx: &gpui::App,
    ) -> Option<(crate::problems_model::Located, usize)> {
        let i = self.problems_selected?;
        let crate::problems_model::Row::Problem(q) = self.problem_rows(cx).get(i)?.clone() else {
            return None;
        };
        let end = self
            .editors
            .get(&q.path)
            .and_then(|e| {
                e.read(cx)
                    .problems()
                    .iter()
                    .find(|p| p.range.start == q.offset && p.message == q.message)
                    .map(|p| p.range.end)
            })
            .unwrap_or(q.offset + 1);
        Some((q, end))
    }

    /// The preview lines of the selected problem as text, if the preview shows one (for tests).
    pub fn problem_preview_lines(&self, cx: &gpui::App) -> Option<Vec<String>> {
        if !(self.show_problems && self.problems_preview) {
            return None;
        }
        let (q, _) = self.previewed_problem(cx)?;
        let text = self.file_text(&q.path, cx)?;
        let pv = crate::problems_model::preview(&text, q.line);
        Some(
            pv.lines
                .iter()
                .enumerate()
                .map(|(i, l)| format!("{} {l}", pv.first + i + 1))
                .collect(),
        )
    }

    /// Turns the File tab's editor preview on or off (SPEC-0092 v4 behaviour 9).
    pub fn set_problems_preview(&mut self, on: bool, cx: &mut Context<Self>) {
        self.problems_preview = on;
        cx.notify();
    }

    /// The editor preview of the File tab: the lines around the selected problem, its line marked
    /// and its text underlined; a click on a line opens it in the editor (SPEC-0092 v4
    /// behaviour 9).
    pub(super) fn problem_preview_pane(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let pane = div()
            .id("problems-preview-pane")
            .w(gpui::relative(0.5))
            .h_full()
            .flex_none()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(c(p.separator))
            .p_2();
        let Some((q, end)) = self.previewed_problem(cx) else {
            return pane
                .text_color(c(p.ui_muted))
                .child(t!("problems-select-preview"))
                .into_any_element();
        };
        let text = self.file_text(&q.path, cx).unwrap_or_default();
        let pv = crate::problems_model::preview(&text, q.line);
        let key = match q.severity {
            crate::diagnostics_model::Severity::Error => "ERRORS_ATTRIBUTES",
            crate::diagnostics_model::Severity::Warning => "WARNING_ATTRIBUTES",
            crate::diagnostics_model::Severity::Weak => "WEAK_WARNING_ATTRIBUTES",
        };
        let wave = p.problem_mark(key);
        let name = q
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // The problem's chars on its line.
        let span = q.column..q.column + end.saturating_sub(q.offset).max(1);
        let rows = pv.lines.iter().enumerate().map(|(i, l)| {
            let n = pv.first + i;
            let target = q.clone();
            let mut line = div().flex().whitespace_nowrap();
            if n == q.line {
                let chars: Vec<char> = l.chars().collect();
                let at = |r: usize| r.min(chars.len());
                let (a, b) = (at(span.start), at(span.end));
                line = line
                    .child(chars[..a].iter().collect::<String>())
                    .child(
                        div()
                            .border_b_2()
                            .border_color(rgb_color(wave))
                            .child(chars[a..b].iter().collect::<String>()),
                    )
                    .child(chars[b..].iter().collect::<String>());
            } else {
                line = line.child(l.clone());
            }
            div()
                .id(("problems-preview-line", i))
                .flex()
                .gap_2()
                .cursor_pointer()
                .when(n == q.line, |d| d.bg(c(p.tree_hover)))
                .child(
                    div()
                        .w(px(36.))
                        .flex_none()
                        .text_color(c(p.ui_dim))
                        .child(format!("{}", n + 1)),
                )
                .child(line)
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.open_preview_line(&target, n, window, cx)
                }))
        });
        pane.flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(format!("{name}:{}", q.line + 1)),
            )
            .child(
                div()
                    .font_family(crate::fonts::editor_family())
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .into_any_element()
    }

    /// A click on a preview line: the file with the caret at the line's start, or at the
    /// problem's start on its own line.
    pub(super) fn open_preview_line(
        &mut self,
        q: &crate::problems_model::Located,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = q.path.clone();
        self.open(&path, window, cx);
        if let Some(editor) = self.editors.get(&path).cloned() {
            editor.update(cx, |e, cx| {
                let at = if line == q.line {
                    q.offset
                } else {
                    e.state
                        .buffer
                        .position_to_offset(ferris_idea_editor::Position::new(line, 0))
                        .unwrap_or(q.offset)
                };
                e.select_range(at..at, cx);
            });
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// The Inspection tab: the results tree and the description pane (SPEC-0098 v3 behaviour 8).
    pub(super) fn inspection_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::problems_model::TreeRow;
        let p = Palette::current();
        let tree =
            crate::problems_model::inspection_tree(&self.inspection, &self.inspection_folded);
        let selected = self.problems_selected;
        let chosen = selected.and_then(|i| tree.get(i).cloned());
        let rows = tree
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                let on = Some(i) == selected;
                let key = row.fold_key();
                let chevron = |open: bool, key: Option<String>, cx: &mut Context<Self>| {
                    div()
                        .id(("inspection-chevron", i))
                        .w(px(14.))
                        .text_color(c(p.ui_muted))
                        .child(if open { "▾" } else { "▸" })
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            if let Some(k) = key.clone()
                                && !this.inspection_folded.remove(&k)
                            {
                                this.inspection_folded.insert(k);
                            }
                            cx.notify();
                        }))
                };
                let base = div()
                    .id(("inspection-row", i))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl(px(8. + 16. * row.depth() as f32))
                    .pr_2()
                    .rounded(px(4.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                        this.problems_selected = Some(i);
                        if e.click_count() > 1 {
                            this.open_problem(i, window, cx);
                        }
                        cx.notify();
                    }));
                match row {
                    TreeRow::Root { count } => base
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(t!("problems-results")),
                        )
                        .child(div().text_color(c(p.ui_dim)).child(t!(
                            "problems-results-profile",
                            count = t!("problems-count", n = count)
                        ))),
                    TreeRow::Inspection {
                        name, count, open, ..
                    } => base
                        .child(chevron(open, key, cx))
                        .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(name))
                        .child(div().text_color(c(p.ui_dim)).child(format!("{count}"))),
                    TreeRow::File {
                        path, count, open, ..
                    } => {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        base.child(chevron(open, key, cx))
                            .child(icon(ferris_idea_ui::icons::file_icon(&name)))
                            .child(name)
                            .child(div().text_color(c(p.ui_dim)).child(format!("{count}")))
                    }
                    TreeRow::Finding(q) => base
                        .child(
                            div()
                                .flex_shrink_1()
                                .min_w_0()
                                .text_ellipsis()
                                .child(crate::finding_words::problem(&q.message, q.inspection)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_color(c(p.ui_dim))
                                .child(format!(":{}", q.line + 1)),
                        ),
                }
            })
            .collect::<Vec<_>>();
        let button = |id: &'static str, label: String| {
            div()
                .id(id)
                .px_2()
                .py(px(2.))
                .rounded(px(4.))
                .border_1()
                .border_color(c(p.separator))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(label)
        };
        // The description pane.
        let pane: gpui::AnyElement = match chosen {
            Some(TreeRow::Inspection { id, name, .. }) => {
                let fixable = self.inspection.iter().any(|q| q.inspection == Some(id))
                    && self.inspection_fixable.contains(id);
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .when(fixable, |d| {
                        d.child(
                            div().flex().child(
                                button("inspection-fix-all", t!("problems-fix-all", name = name))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.fix_inspection_all(id, cx)
                                    })),
                            ),
                        )
                    })
                    .children(
                        crate::doc_model::description_blocks(&crate::inspection_words::about(id))
                            .into_iter()
                            .map(|b| match b {
                                crate::doc_model::DocBlock::Code(t) => div()
                                    .font_family(crate::fonts::editor_family())
                                    .text_color(c(p.ui_muted))
                                    .children(
                                        t.lines()
                                            .map(|l| div().child(l.to_owned()))
                                            .collect::<Vec<_>>(),
                                    ),
                                crate::doc_model::DocBlock::Text(t, _) => div().child(t),
                                _ => div(),
                            }),
                    )
                    .into_any_element()
            }
            Some(TreeRow::Finding(q)) => {
                let text = self.file_text(&q.path, cx).unwrap_or_default();
                let fix = q.inspection.and_then(|id| {
                    let at = byte_of(&text, self.char_offset_of(&text, &q));
                    ferris_idea_languages::inspections::findings_at(&q.path, &text, at)
                        .into_iter()
                        .filter(|f| f.id == id)
                        .find_map(|f| f.fix)
                        .map(|f| f.title)
                });
                let java = q.path.extension().is_some_and(|e| e == "java");
                let lines: Vec<(usize, String)> = text
                    .lines()
                    .enumerate()
                    .skip(q.line.saturating_sub(2))
                    .take(5)
                    .map(|(n, l)| (n, l.to_owned()))
                    .collect();
                let fix_target = q.clone();
                let suppress_target = q.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(crate::finding_words::problem(&q.message, q.inspection))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .when_some(fix, |d, title| {
                                let title = crate::finding_words::title(&title);
                                d.child(button("inspection-fix", title).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.fix_inspection_finding(&fix_target, false, cx)
                                    },
                                )))
                            })
                            .when(java, |d| {
                                d.child(
                                    button("inspection-suppress", t!("problems-suppress"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.fix_inspection_finding(&suppress_target, true, cx)
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .p_2()
                            .rounded(px(4.))
                            .bg(gpui::rgb(p.background))
                            .font_family(crate::fonts::editor_family())
                            .flex()
                            .flex_col()
                            .children(lines.into_iter().map(|(n, l)| {
                                div()
                                    .flex()
                                    .gap_2()
                                    .when(n == q.line, |d| d.bg(c(p.tree_hover)))
                                    .child(
                                        div()
                                            .w(px(32.))
                                            .text_color(c(p.ui_dim))
                                            .child(format!("{}", n + 1)),
                                    )
                                    .child(l)
                            })),
                    )
                    .into_any_element()
            }
            _ => div()
                .text_color(c(p.ui_muted))
                .child(t!("problems-select-inspection"))
                .into_any_element(),
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .child(
                div()
                    .id("inspection-tree")
                    .w(gpui::relative(0.5))
                    .h_full()
                    .overflow_y_scroll()
                    .px_1()
                    .when(self.inspecting, |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_color(c(p.ui_muted))
                                .child(t!("problems-inspecting")),
                        )
                    })
                    .when(!self.inspecting && self.inspection.is_empty(), |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_color(c(p.ui_muted))
                                .child(t!("problems-nothing-found")),
                        )
                    })
                    .when(!self.inspection.is_empty(), |d| d.children(rows))
                    // What the run left out, also when nothing was found (v8 behaviour 16).
                    .children(
                        self.inspection_note
                            .clone()
                            .filter(|_| !self.inspecting)
                            .map(|line| {
                                div()
                                    .id("inspection-not-inspected")
                                    .px_3()
                                    .py_1()
                                    .text_color(c(p.ui_muted))
                                    .child(line)
                            }),
                    )
                    .child(
                        div().px_2().pt_1().child(
                            div()
                                .id("inspection-rerun")
                                .text_color(c(p.link))
                                .cursor_pointer()
                                .child(t!("problems-rerun"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let scope = this.inspect_scope.clone();
                                    this.run_inspection(scope, window, cx)
                                })),
                        ),
                    ),
            )
            .child(
                div()
                    .id("inspection-description")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .p_3()
                    .border_l_1()
                    .border_color(c(p.separator))
                    .child(pane),
            )
    }
}
