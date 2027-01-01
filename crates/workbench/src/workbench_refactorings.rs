//! Usages, rename, change signature, move, refactoring undo groups and intentions in the workbench.
//! Moved out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;

impl WorkbenchView {
    /// Shows a list of places (usages or a chooser of targets); Enter jumps, Escape closes.
    pub(super) fn show_usages(
        &mut self,
        view: Entity<UsagesView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.usages_at = self.caret_anchor(cx);
        self._usages_events =
            Some(
                cx.subscribe_in(&view, window, |this, _, event: &UsagesEvent, window, cx| {
                    this.usages = None;
                    match event {
                        UsagesEvent::Open(place) => {
                            this.remember_place(cx);
                            let place = place.clone();
                            this.show_place(&place, window, cx);
                        }
                        UsagesEvent::Close => this.focus_active(window, cx),
                    }
                    cx.notify();
                }),
            );
        window.focus(&view.read(cx).focus(), cx);
        self.usages = Some(view);
        cx.notify();
    }

    /// A list popup just below the caret it was opened from (file and caret offset), kept inside the
    /// window; at the top of the window when that line is not visible (SPEC-0073 v2, SPEC-0079 v2).
    pub(super) fn at_caret(
        &self,
        popup: gpui::AnyElement,
        at: &Option<(PathBuf, usize)>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let point = at
            .as_ref()
            .and_then(|(path, offset)| self.editors.get(path)?.read(cx).point_below(*offset));
        match point {
            Some(point) => gpui::anchored()
                .position(point)
                .snap_to_window_with_margin(px(8.))
                .child(div().mt_1().child(popup))
                .into_any_element(),
            None => div()
                .absolute()
                .top(px(toolbar_height() + 60.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(popup)
                .into_any_element(),
        }
    }

    /// File and caret offset of the active editor, where a popup opens.
    pub(super) fn caret_anchor(&self, cx: &gpui::App) -> Option<(PathBuf, usize)> {
        self.here(cx)
            .zip(self.active_editor())
            .map(|(here, e)| (here.path, e.read(cx).caret()))
    }

    /// The usages popup, if it is open.
    pub fn usages_popup(&self) -> Option<Entity<UsagesView>> {
        self.usages.clone()
    }

    /// The symbol the Find tool window's usages are of, if it shows any (for window tests of
    /// `SPEC-0292` v8 behaviour 15).
    pub fn find_usages_symbol(&self, cx: &gpui::App) -> Option<String> {
        self.find_usages
            .as_ref()
            .map(|v| v.read(cx).symbol().to_owned())
    }

    /// Opens the rename popup for the symbol at the caret (`RenameElement`, ⇧F6; SPEC-0074
    /// behaviour 1).
    pub(super) fn open_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.here(cx) else {
            return;
        };
        if here
            .path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            self.open_sql_rename(window, cx);
            return;
        }
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            return;
        }
        let Some(editor) = self.active_editor() else {
            return;
        };
        let line = editor
            .read(cx)
            .state
            .buffer
            .line(here.line)
            .unwrap_or_default();
        // A class or id starts the popup whole and without its mark, also on the mark and with a
        // `-` in it (SPEC-0042 v22 behaviour 38).
        let css_name = (ferris_idea_languages::html_css::is_html(&here.path)
            || ferris_idea_languages::html_css::is_stylesheet(&here.path))
        .then(|| {
            ferris_idea_languages::html_css::name_at(
                &here.path,
                &editor.read(cx).state.buffer.text(),
                here.line as u64,
                here.column as u64,
            )
        })
        .flatten();
        let checked_by_planner = css_name.is_some();
        let old = css_name.unwrap_or_else(|| {
            usages_model::word_at(line.trim_end_matches(['\n', '\r']), here.column)
        });
        if old.is_empty() {
            return;
        }
        // A keyword, literal or built-in type is no symbol: nothing is offered (SPEC-0074 v2
        // behaviour 5, window check A12 R1).
        let text = editor.read(cx).state.buffer.text();
        if !checked_by_planner
            && ferris_idea_languages::rename::keyword_at(&here.path, &text, here.line, here.column)
                .is_some()
        {
            self.status = Some(ferris_idea_languages::rename::NOT_RENAMEABLE.into());
            cx.notify();
            return;
        }
        self.rename_at = Some(here.clone());
        self.introduced_name = None;
        self.extract_name_prompt = None;
        let options = self.rename_options;
        // The name typed before a click elsewhere closed the popup (SPEC-0074 v3 behaviour 7).
        let typed = self
            .rename_typed
            .take()
            .filter(|(path, name, _)| *path == here.path && *name == old)
            .map(|(_, _, typed)| typed);
        let view = cx.new(|cx| {
            let mut popup = GotoView::rename(&old, options, cx);
            if let Some(typed) = typed {
                popup.set_typed_name(&typed, cx);
            }
            if checked_by_planner {
                popup.with_name_checked_by_planner()
            } else {
                popup
            }
        });
        self.show_goto(view, window, cx);
        // The language server's `prepareRename` decides the other places: when it says there is
        // nothing to rename, the popup closes with the same message (SPEC-0074 v2 behaviour 5).
        // A document on another machine and the stylesheet names are not asked.
        if checked_by_planner || self.host_ask(&here.path).is_some() {
            return;
        }
        let root = self.root.clone();
        let (path, line, column) = (here.path.clone(), here.line as u64, here.column as u64);
        cx.spawn_in(window, async move |this, cx| {
            let renameable = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    rt.block_on(ferris_idea_languages::rename::can_rename(
                        &root,
                        &path,
                        Some(&text),
                        line,
                        column,
                        std::time::Duration::from_secs(10),
                    ))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if renameable == Some(false) && this.rename_at.as_ref() == Some(&here) {
                    this.rename_at = None;
                    this.goto = None;
                    this.status = Some(ferris_idea_languages::rename::NOT_RENAMEABLE.into());
                    this.focus_active(window, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Plans the rename with the language server on the editor's text; with occurrences in
    /// comments, strings or text files it shows them for review first, else applies it at once
    /// (SPEC-0074 behaviours 2–4, SPEC-0148 behaviours 2–4).
    pub(super) fn rename_to(
        &mut self,
        new_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.rename_at.take() else {
            return;
        };
        // A document on another machine is renamed on its host (SPEC-0318 v2 detail 8); a file
        // of a `local://` folder here, as one undo group (SPEC-0317 v21 detail 22).
        if let Some(ask) = self.host_ask(&at.path) {
            self.remote_lsp_rename(ask, at.line, at.column, new_name, cx);
            return;
        }
        let introduced = self
            .introduced_name
            .take()
            .filter(|(p, _)| *p == at.path)
            .map(|(_, name)| name);
        let Some(text) = self
            .editors
            .get(&at.path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            return;
        };
        // Unsaved editor texts count when looking for further occurrences.
        let open: std::collections::BTreeMap<PathBuf, String> = self
            .editors
            .iter()
            .map(|(p, e)| (p.clone(), e.read(cx).state.buffer.text()))
            .collect();
        let options = self.rename_options;
        // A class or id is renamed by Ferris IDEA itself in the open pages and stylesheets as their
        // editors show them (SPEC-0042 v22 behaviour 38c, SPEC-0220 v4 behaviour 13).
        let css = |p: &Path| {
            ferris_idea_languages::html_css::is_html(p)
                || ferris_idea_languages::html_css::is_stylesheet(p)
        };
        let shown: Vec<(PathBuf, String)> = if css(&at.path) {
            open.iter()
                .filter(|(p, _)| css(p))
                .map(|(p, t)| (p.clone(), t.clone()))
                .collect()
        } else {
            Vec::new()
        };
        self.status = Some(t!("refactor-renaming", name = &new_name));
        cx.notify();
        let root = self.root.clone();
        let from = at.clone();
        let name = new_name.clone();
        cx.spawn_in(window, async move |this, cx| {
            let plan = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    let planning = ferris_idea_languages::rename::plan_rename_in(
                        &root,
                        &from.path,
                        Some(&text),
                        from.line as u64,
                        from.column as u64,
                        &name,
                        std::time::Duration::from_secs(30),
                    );
                    let plan = rt
                        .block_on(ferris_idea_languages::shown::scope(shown, planning))
                        .map_err(|e| e.to_string())?;
                    let mut plan = plan;
                    if introduced.as_deref() == Some(plan.old_name.as_str()) {
                        ferris_idea_languages::actions::complete_introduced_rename(
                            &mut plan, &from.path, &text,
                        );
                    }
                    let text_of = |p: &Path| {
                        open.get(p).cloned().or_else(|| {
                            let c = p.canonicalize().ok()?;
                            open.iter()
                                .find(|(k, _)| k.canonicalize().ok() == Some(c.clone()))
                                .map(|(_, t)| t.clone())
                        })
                    };
                    // Usages outside the project's own sources are offered apart and unticked
                    // (SPEC-0148 v3 behaviour 7, OBS-0034 L14).
                    let outside = ferris_idea_languages::rename_text::split_outside(
                        &root, &mut plan, &from.path,
                    );
                    let extra = ferris_idea_languages::rename_text::find_occurrences(
                        &root, &plan, options, &text_of,
                    );
                    Ok::<_, String>((plan, extra, outside))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match plan {
                Ok((p, extra, outside)) if !p.files.is_empty() || !outside.is_empty() => {
                    if extra.is_empty() && outside.is_empty() {
                        this.apply_rename(p, 0, window, cx);
                    } else {
                        this.status = None;
                        this.open_rename_preview(p, extra, outside, window, cx);
                    }
                }
                Ok(_) => {
                    this.status = Some(t!("refactor-rename-nothing"));
                    cx.notify();
                }
                Err(e) => {
                    this.say_failure(t!("refactor-rename-failed", why = e.to_string()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Shows the occurrences in comments, strings and text files for review (SPEC-0148
    /// behaviour 3).
    pub(super) fn open_rename_preview(
        &mut self,
        plan: ferris_idea_languages::rename::RenamePlan,
        extra: Vec<ferris_idea_languages::rename_text::Occurrence>,
        outside: Vec<ferris_idea_languages::rename_text::OutsideFile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.canonicalize().unwrap_or(self.root.clone());
        let view = cx.new(|cx| crate::RenamePreview::new(root, plan, extra, outside, cx));
        self._rename_preview_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::RenamePreviewEvent, window, cx| {
                this.rename_preview = None;
                match event {
                    crate::RenamePreviewEvent::Apply(plan, chosen, outside) => {
                        let mut plan = plan.clone();
                        ferris_idea_languages::rename_text::merge_outside(&mut plan, outside);
                        ferris_idea_languages::rename_text::merge(&mut plan, chosen);
                        if plan.files.is_empty() {
                            this.status = Some(t!("refactor-rename-nothing"));
                            this.focus_active(window, cx);
                        } else {
                            this.apply_rename(plan, chosen.len(), window, cx);
                        }
                    }
                    crate::RenamePreviewEvent::Close => {
                        this.status = Some(t!("refactor-rename-cancelled"));
                        this.focus_active(window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.rename_preview = Some(view);
        cx.notify();
    }

    /// Sets the options the next rename popup starts with, as ticking its boxes would (SPEC-0148
    /// behaviour 1; the self-test).
    pub fn set_rename_options(&mut self, options: ferris_idea_languages::rename_text::TextOptions) {
        self.rename_options = options;
    }

    /// The rename preview, if it is shown.
    pub fn rename_preview(&self) -> Option<Entity<crate::RenamePreview>> {
        self.rename_preview.clone()
    }

    /// Applies a rename: open files through their editors (one undo step each), other files on
    /// disk; `extra` of the edits are in comments, strings or text files.
    pub(super) fn apply_rename(
        &mut self,
        plan: ferris_idea_languages::rename::RenamePlan,
        extra: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = format!("Rename {} to {}", plan.old_name, plan.new_name); // not-shown: the name of a step in Undo and Local History, stored
        // A Java type takes its file along (SPEC-0148 v2 behaviour 6, D29); the open editor's text
        // counts.
        let moves: Vec<(PathBuf, PathBuf)> =
            ferris_idea_languages::rename::java_type_files(&plan, |p| {
                let c = p.canonicalize().unwrap_or(p.to_path_buf());
                match self.editors.get(&c) {
                    Some(e) => Some(e.read(cx).state.buffer.text()),
                    None => std::fs::read_to_string(p).ok(),
                }
            })
            .into_iter()
            .map(|(from, to)| {
                let from = from.canonicalize().unwrap_or(from);
                let to = from.with_file_name(to.file_name().unwrap_or_default());
                (from, to)
            })
            .collect();
        let written = self.apply_refactoring(&name, &plan.files, &moves, cx);
        if written.is_ok() && !moves.is_empty() {
            self.tree = self.tree.reloaded();
        }
        let moved = moves
            .iter()
            .filter_map(|(_, to)| to.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        match written {
            Ok(_) => {
                let mut said = vec![t!(
                    "refactor-renamed",
                    old = &plan.old_name,
                    new = &plan.new_name,
                    n = plan.files.len()
                )];
                if extra > 0 {
                    said.push(t!("refactor-renamed-extra", n = extra));
                }
                if !moved.is_empty() {
                    said.push(t!("refactor-renamed-file", file = moved.join(", ")));
                }
                self.status = Some(said.join(" "));
            }
            Err(e) => self.say_failure(t!("refactor-rename-failed", why = e.to_string())),
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Reads the parameters of the function at the caret and opens a field with them (`ChangeSignature`,
    /// ⌘F6 / Ctrl+F6; SPEC-0113 behaviour 1).
    pub(super) fn open_change_signature(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.here(cx) else {
            return;
        };
        // In SQL, ⌘F6 on a column changes its type (SPEC-0164 behaviour 4).
        if here
            .path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            self.open_sql_refactoring(true, window, cx);
            return;
        }
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            return;
        }
        let Some(text) = self.active_editor().map(|e| e.read(cx).state.buffer.text()) else {
            return;
        };
        self.status = Some(t!("refactor-signature-reading"));
        cx.notify();
        let root = self.root.clone();
        let at = here.clone();
        cx.spawn_in(window, async move |this, cx| {
            let plan = cx
                .background_spawn(async move { plan_signature(&root, &at, &text, None) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match plan {
                Ok(plan) => {
                    this.status = None;
                    this.signature_at = Some(here);
                    let view =
                        cx.new(|cx| GotoView::signature(&plan.function, &plan.old_parameters, cx));
                    this.show_goto(view, window, cx);
                }
                Err(e) => {
                    this.say_failure(t!("refactor-signature-refused", why = e.to_string()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Plans Change Signature with the parameter list `list` and applies it like a rename: open
    /// files through their editors (one undo step each), others on disk (SPEC-0113 behaviours 2–5).
    pub(super) fn change_signature_to(
        &mut self,
        list: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.signature_at.take() else {
            return;
        };
        let Some(text) = self
            .editors
            .get(&at.path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            return;
        };
        self.status = Some(t!("refactor-signature-changing"));
        cx.notify();
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let plan = cx
                .background_spawn(async move { plan_signature(&root, &at, &text, Some(&list)) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match plan {
                    Ok(plan) => {
                        let name = format!("Change Signature of {}", plan.function); // not-shown: the name of a step in Undo and Local History, stored
                        let written = this.apply_refactoring(&name, &plan.files, &[], cx);
                        this.say_answer(match written {
                            Ok(()) => crate::usages_model::signature_report(
                                &plan.function,
                                plan.files.len(),
                                &plan.skipped,
                            )
                            .into(),
                            Err(e) => crate::status_note_model::StatusAnswer::failure(t!(
                                "refactor-signature-failed",
                                why = e.to_string()
                            )),
                        });
                    }
                    Err(e) => {
                        this.say_failure(t!("refactor-signature-refused", why = e.to_string()))
                    }
                }
                this.focus_active(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks where to move the active file (`Move`, F6; SPEC-0114 behaviour 1).
    pub(super) fn open_move(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.active_path() else {
            return;
        };
        self.open_move_of(path, window, cx);
    }

    /// Asks where to move `path`, a file or (from the Project tree) a folder (SPEC-0114 v4
    /// behaviour 1, SPEC-0275 v22 behaviour 49).
    pub(super) fn open_move_of(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = path
            .parent()
            .and_then(|d| d.strip_prefix(&self.root).ok())
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.move_from = Some(path);
        let view = cx.new(|cx| GotoView::move_file(&name, &folder, cx));
        self.show_goto(view, window, cx);
    }

    /// Plans the move in the background, then applies it: open files through their editors, the
    /// moved file and closed files on disk, and the moved file's tab follows it (SPEC-0114
    /// behaviours 2–5).
    pub(super) fn move_to(&mut self, dir: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.move_from.take() else {
            return;
        };
        if self.doc_modified(&from, cx) || (from.is_dir() && self.open_and_modified(&from, cx)) {
            self.status = Some(t!("refactor-move-save-first"));
            cx.notify();
            return;
        }
        // A folder moves plainly, as a cut and pasted one does, and is a step of the tree's
        // history (SPEC-0275 v22 behaviour 49).
        if from.is_dir() {
            let note = self.move_folder(&from, &dir, window, cx);
            self.status = Some(match note {
                Ok(note) | Err(note) => note,
            });
            cx.notify();
            return;
        }
        self.status = Some(t!("refactor-moving", folder = dir.to_string()));
        cx.notify();
        let root = self.root.clone();
        let file = from.clone();
        cx.spawn_in(window, async move |this, cx| {
            let plan = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::move_file::plan_move(
                        &root,
                        &file,
                        &dir,
                        std::time::Duration::from_secs(30),
                    ))
                })
                .await;
            let _ = this.update_in(cx, |this, _, cx| {
                match plan.and_then(|plan| this.apply_move_group(plan, cx)) {
                    Ok(note) => this.status = Some(note),
                    Err(e) => this.say_failure(t!("refactor-move-failed", why = e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Applies a planned move as one undo group of the window, named "Move <file> to <folder>":
    /// the moved file and the files referring to it change (open ones through their editors), the
    /// file moves, its editor, tab, bookmarks and language servers follow. ⌘Z in one of its editors
    /// or in the Project tree takes all of it back (SPEC-0114 v5 behaviour 10, SPEC-0193 v7
    /// behaviour 12; window check A12 V2).
    pub(super) fn apply_move_group(
        &mut self,
        plan: ferris_idea_languages::move_file::MovePlan,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let root = self.root.canonicalize().unwrap_or(self.root.clone());
        let shown = |p: &Path| p.strip_prefix(&root).unwrap_or(p).display().to_string();
        let file = plan
            .from
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = plan.to.parent().map(shown).unwrap_or_default();
        let name = format!("Move {file} to {folder}"); // not-shown: the name of a step in Undo and Local History, stored
        let moves = [(plan.from.clone(), plan.to.clone())];
        // Files that are not the project's own stay as they are (SPEC-0114 v3 behaviour 8).
        self.apply_refactoring(&name, &plan.files, &moves, cx)?;
        self.tree = self.tree.reloaded();
        Ok(crate::usages_model::move_report(
            &shown(&plan.to),
            plan.files.len(),
            plan.server,
            plan.outside.len(),
        ))
    }

    /// Applies a planned move (SPEC-0114 behaviours 3–5).
    /// With `record` (Paste, SPEC-0275 v3 behaviour 26) the move itself goes through
    /// [`ferris_idea_core::file_ops::transfer`], so the Local History keeps the old path and a label.
    pub(super) fn apply_move(
        &mut self,
        mut plan: ferris_idea_languages::move_file::MovePlan,
        record: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let from = plan.from.clone();
        // Open files other than the moved one change in their editors; the rest on disk.
        let (open, rest): (Vec<_>, Vec<_>) = plan.files.drain(..).partition(|f| {
            let p = f.path.canonicalize().unwrap_or(f.path.clone());
            p != from && self.editors.contains_key(&p)
        });
        let changed = open.len() + rest.len();
        // Files that are not the project's own stay as they are (SPEC-0114 v3 behaviour 8).
        let outside = plan.outside.len();
        self.apply_file_edits(&open, cx)?;
        plan.files = rest;
        if record {
            ferris_idea_languages::rename::apply_files(&plan.files)?;
            let dir = plan
                .to
                .parent()
                .ok_or_else(|| t!("refactor-move-no-target"))?;
            let name = plan
                .to
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            ferris_idea_core::file_ops::transfer(
                &self.root,
                &plan.from,
                dir,
                Some(&name),
                ferris_idea_core::file_ops::Transfer::Move,
            )
            .map_err(|e| e.to_string())?;
        } else {
            // The move is a step of the tree's history; the moved file's own edits go in right
            // after it, so undo puts its old text back (SPEC-0275 v22 behaviour 49). Edits of
            // other files are not part of the step.
            let (own, others): (Vec<_>, Vec<_>) = plan
                .files
                .iter()
                .cloned()
                .partition(|f| f.path.canonicalize().unwrap_or(f.path.clone()) == from);
            ferris_idea_languages::rename::apply_files(&others)?;
            let dir = plan
                .to
                .parent()
                .ok_or_else(|| t!("refactor-move-no-target"))?
                .to_path_buf();
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let name = plan
                .to
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut own_failed = None;
            self.file_undo
                .transfer(
                    &plan.from,
                    &dir,
                    Some(&name),
                    ferris_idea_core::file_ops::Transfer::Move,
                    |moved| {
                        let at_new: Vec<_> = own
                            .iter()
                            .map(|f| ferris_idea_languages::rename::FileEdits {
                                path: moved.to.clone(),
                                edits: f.edits.clone(),
                            })
                            .collect();
                        if let Err(e) = ferris_idea_languages::rename::apply_files(&at_new) {
                            own_failed = Some(e);
                        }
                    },
                )
                .map_err(|e| e.to_string())?;
            if let Some(e) = own_failed {
                return Err(e);
            }
            // The moved file keeps its bookmarks (SPEC-0331 behaviour 9).
            ferris_idea_core::bookmarks::follow_move(&self.root, &plan.from, &plan.to);
        }
        let to = plan.to.canonicalize().unwrap_or(plan.to.clone());
        // The editor's language servers learn the new place (hand test 201).
        ferris_idea_languages::pool::files_moved(&self.root, &from, &to);
        // The file's tabs follow in every group (SPEC-0275 behaviour 21); a document kept
        // without a tab goes.
        if !self.tabs_follow(&from, &to, window, cx) {
            self.editors.remove(&from);
        }
        self.tree = self.tree.reloaded();
        let shown = to
            .strip_prefix(&self.root)
            .unwrap_or(&to)
            .display()
            .to_string();
        Ok(crate::usages_model::move_report(
            &shown,
            changed,
            plan.server,
            outside,
        ))
    }

    /// Moves the folder `from` into `dir` (relative to the project folder, made when missing) as
    /// one step of the tree's history; tabs of its files follow and the tree shows it at its new
    /// place (SPEC-0275 v22 behaviour 49). `Ok` and `Err` are the status line.
    pub(super) fn move_folder(
        &mut self,
        from: &Path,
        dir: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let root = self.root.canonicalize().unwrap_or(self.root.clone());
        let target = ferris_idea_languages::move_file::normalize(
            &root.join(dir.trim().trim_end_matches('/')),
        );
        if !target.starts_with(&root) {
            return Err(t!(
                "refactor-move-failed",
                why = t!("refactor-move-outside", folder = dir)
            ));
        }
        if !target.exists() {
            std::fs::create_dir_all(&target).map_err(|e| {
                let why = format!("{}: {e}", target.display());
                t!("refactor-move-failed", why = why)
            })?;
        }
        let name = from
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let plan = self
            .transfer_one(
                from,
                &target,
                &name,
                ferris_idea_core::file_ops::Transfer::Move,
                window,
                cx,
            )
            .map_err(|e| t!("refactor-move-failed", why = e.to_string()))?;
        self.tree = self.tree.reloaded();
        self.show_pasted(std::slice::from_ref(&plan.to), window, cx);
        let shown = plan
            .to
            .strip_prefix(&root)
            .unwrap_or(&plan.to)
            .display()
            .to_string();
        Ok(t!("refactor-moved", path = shown))
    }

    /// The file a Move popup is open for.
    pub fn moving(&self) -> Option<&Path> {
        self.move_from.as_deref()
    }

    /// Applies edits of several files: open ones through their editors, the others on disk.
    pub(super) fn apply_file_edits(
        &mut self,
        files: &[ferris_idea_languages::rename::FileEdits],
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut on_disk = Vec::new();
        for file in files {
            let path = file.path.canonicalize().unwrap_or(file.path.clone());
            match self.editors.get(&path) {
                Some(editor) => editor.update(cx, |e, cx| e.apply_text_edits(&file.edits, cx)),
                None => on_disk.push(file.clone()),
            }
        }
        ferris_idea_languages::rename::apply_files(&on_disk).map(|_| ())
    }

    /// Applies a refactoring's edits as one undo group named `name` (`SPEC-0193` behaviours 1, 2, 6):
    /// files on disk are checked first, then open files change through their editors (one step each)
    /// and the others are written and recorded in the local history, which gets the name as a label.
    pub(super) fn apply_refactoring(
        &mut self,
        name: &str,
        files: &[ferris_idea_languages::rename::FileEdits],
        moves: &[(PathBuf, PathBuf)],
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        use ferris_idea_languages::undo_group::{Group, Part, record_history, write};
        let mut open = Vec::new();
        let mut disk = Vec::new();
        for file in files {
            let path = file.path.canonicalize().unwrap_or(file.path.clone());
            match self.editors.get(&path) {
                Some(editor) => open.push((path, editor.clone(), &file.edits)),
                None => {
                    let before = std::fs::read_to_string(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    let after = ferris_idea_languages::rename::apply_edits(&before, &file.edits)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    disk.push(Part {
                        path,
                        before,
                        after,
                        step: None,
                    });
                }
            }
        }
        // Files changed only in their editors keep the saved state in their local history, labelled
        // "Before <name>" (SPEC-0193 v2 behaviour 8, D46).
        let open_paths: Vec<&Path> = open
            .iter()
            .filter(|(_, editor, _)| !editor.read(cx).is_modified())
            .map(|(p, _, _)| p.as_path())
            .collect();
        ferris_idea_languages::undo_group::record_history_before(&self.root, &open_paths, name);
        let mut parts = Vec::new();
        for (path, editor, edits) in open {
            let before = editor.read(cx).state.buffer.text();
            editor.update(cx, |e, cx| e.apply_text_edits(edits, cx));
            let e = editor.read(cx);
            parts.push(Part {
                path,
                before,
                after: e.state.buffer.text(),
                step: e.state.buffer.top_step(),
            });
        }
        let disk_paths: Vec<PathBuf> = disk.iter().map(|p| p.path.clone()).collect();
        let disk_refs: Vec<&Path> = disk_paths.iter().map(PathBuf::as_path).collect();
        record_history(&self.root, &disk_refs, None);
        let written = write(&disk.iter().collect::<Vec<_>>(), true);
        parts.extend(disk);
        // Files renamed with their Java type (SPEC-0148 v2 behaviour 6): on disk, and an open
        // editor follows; the parts name them after.
        let group = Group::new(name, Vec::new()).with_moves(moves.to_vec());
        let moved = written.clone().and_then(|()| group.move_files(true));
        if moved.is_ok() {
            for (from, to) in moves {
                self.follow_renamed_file(from, to, cx);
            }
            for part in &mut parts {
                if let Some((_, to)) = moves.iter().find(|(from, _)| *from == part.path) {
                    part.path = to.clone();
                }
            }
        }
        let located: Vec<PathBuf> = parts
            .iter()
            .filter(|p| p.step.is_none())
            .map(|p| p.path.clone())
            .collect();
        let located: Vec<&Path> = located.iter().map(PathBuf::as_path).collect();
        record_history(&self.root, &located, Some(name));
        let group = Group {
            parts,
            moves: if moved.is_ok() {
                moves.to_vec()
            } else {
                Vec::new()
            },
            ..group
        };
        let written = written.and(moved);
        self.keep_refactoring_group(group, cx);
        written
    }

    /// Keeps `group`, a refactoring just applied, for ⌘Z and ⇧⌘Z in its editors (`SPEC-0193`
    /// behaviours 3, 4, 6 and 9): its editor steps are marked as the group's, or, for one editor's
    /// own step, named. Also for an agent's refactoring (`SPEC-0193` v5 behaviour 10).
    pub(crate) fn keep_refactoring_group(
        &mut self,
        group: ferris_idea_languages::undo_group::Group,
        cx: &mut Context<Self>,
    ) {
        if !group.is_single_step() {
            // A refactoring that moved files is also undone from the Project tree, in its order
            // with the tree's file operations (`SPEC-0193` v7 behaviour 12).
            let mut group = group;
            if !group.moves.is_empty() {
                group.tree_depth = Some(self.file_undo.steps().0.len());
            }
            for part in &group.parts {
                if let (Some(step), Some(editor)) = (part.step, self.editors.get(&part.path)) {
                    editor.update(cx, |e, _| e.mark_group_step(step, true));
                }
            }
            self.undo_groups.push(group);
        } else {
            // One editor's own step: ⌘Z there names the refactoring it takes back (SPEC-0193 v4
            // behaviour 9).
            for part in &group.parts {
                if let Some(step) = part.step {
                    self.refactoring_steps
                        .insert((part.path.clone(), step), group.name.clone());
                }
            }
        }
    }

    /// The file `from` was renamed to `to` on disk: its editors and tabs in every group, its
    /// document in the store of a `local://` window (SPEC-0317 v20), breakpoints and language
    /// servers follow, keeping text, undo steps and unsaved changes (SPEC-0148 v2 behaviour 6).
    pub(super) fn follow_renamed_file(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        self.views_follow(from, to, cx);
        self.store_doc_follows(from, to, cx);
        self.room_changes_follow(from, to, cx);
        if let Some(lines) = self.breakpoints.remove(from) {
            self.breakpoints.insert(to.to_path_buf(), lines);
        }
        // Its bookmarks too (SPEC-0331 behaviour 9).
        ferris_idea_core::bookmarks::follow_move(&self.root, from, to);
        self.sync_bookmarks(cx);
        ferris_idea_languages::pool::files_moved(&self.root, from, to);
        // The backend brings its documents to the servers itself (SPEC-0317 v15.5 detail 8).
        if self.remote_doc_name(to).is_none()
            && let Some(text) = self.editors.get(to).map(|e| e.read(cx).state.buffer.text())
        {
            let (root, to) = (self.root.clone(), to.to_path_buf());
            cx.background_spawn(async move {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    let _ = rt.block_on(ferris_idea_languages::pool::sync_text(&root, &to, &text));
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// ⌘Z or ⇧⌘Z took back or re-applied step `step` of the editor of `path` alone: a step a
    /// refactoring made is named in the status line, so its message ("Renamed …") does not stay as
    /// if it still held (`SPEC-0193` v4 behaviour 9, hand test 210).
    pub(super) fn undid(
        &mut self,
        path: &Path,
        step: u64,
        redo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !redo && let Some(undo) = self.db_undo_steps.get(&(path.to_path_buf(), step)).cloned() {
            self.offer_db_way_back(path, undo, window, cx);
            return;
        }
        if let Some(name) = self.refactoring_steps.get(&(path.to_path_buf(), step)) {
            self.status = Some(ferris_idea_languages::actions::undo_message(name, redo));
            cx.notify();
        }
    }

    /// ⌘Z took back the file change of a database refactoring (`SPEC-0164` v5 behaviour 16,
    /// IMP-0419): the status bar says what the database keeps, and a popup at the caret offers to
    /// keep it (preselected, also Escape) or to open the dialog for the way back. Nothing runs here.
    pub(super) fn offer_db_way_back(
        &mut self,
        path: &Path,
        undo: crate::db_rename_dialog::DbUndo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.status = Some(undo.note(&file));
        let editor = self.editors.get(path).cloned();
        self.sql_choice(
            editor,
            ferris_idea_i18n::protected!("git-db-keeps-title").into(),
            undo.answers(),
            0,
            window,
            cx,
            move |this, i, window, cx| {
                if i == Some(1) {
                    this.open_db_way_back(undo.clone(), window, cx);
                }
            },
        );
    }

    /// Opens the refactoring dialog for the way back of `undo`, on the database's current state;
    /// the name field holds the old name or type, and nothing runs before Refactor there
    /// (`SPEC-0164` v5 behaviour 16).
    pub(super) fn open_db_way_back(
        &mut self,
        undo: crate::db_rename_dialog::DbUndo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let profile = undo.profile.clone();
        self.with_sql_schema(
            profile.clone(),
            window,
            cx,
            move |this, tables, window, cx| {
                let Some(tables) = tables else {
                    this.say_failure(t!("refactor-schema-not-read", name = &profile.name));
                    cx.notify();
                    return;
                };
                let back = undo.back;
                let target = crate::database_view::RenameTarget {
                    profile,
                    tables,
                    table: back.table,
                    column: back.column,
                    what: back.what,
                    constraints: Vec::new(),
                    home_schema: None,
                };
                this.open_db_rename(target, window, cx);
                if let Some(dialog) = &this.db_rename {
                    dialog.update(cx, |d, cx| d.set_new_name(&back.input, cx));
                }
            },
        );
    }

    /// ⌘Z or ⇧⌘Z on step `step` of `path`, which belongs to a refactoring across files: takes the
    /// whole refactoring back (or redoes it) after checking that none of its files changed since
    /// (`SPEC-0193` behaviours 3–5).
    pub(super) fn group_undo(
        &mut self,
        path: &Path,
        step: u64,
        redo: bool,
        cx: &mut Context<Self>,
    ) {
        let found = if redo {
            self.undo_groups.for_redo(path, step)
        } else {
            self.undo_groups.for_undo(path, step)
        };
        let Some(i) = found.filter(|i| self.undo_groups.get(*i).is_some()) else {
            // A group dropped meanwhile: plain undo of this file.
            if let Some(editor) = self.editors.get(path) {
                editor.update(cx, |e, cx| {
                    e.mark_group_step(step, false);
                    e.undo_plain(redo, cx);
                });
            }
            return;
        };
        self.undo_group_at(i, redo, cx);
    }

    /// Undoes (or redoes) group `i` of the window's refactorings in every file, after checking that
    /// none of its files changed since (`SPEC-0193` behaviours 3–5); from an editor's ⌘Z or, for a
    /// group that moved files, from the Project tree's (v7 behaviour 12).
    pub(super) fn undo_group_at(&mut self, i: usize, redo: bool, cx: &mut Context<Self>) {
        use ferris_idea_languages::undo_group::{Now, check, record_history, write};
        let Some(group) = self.undo_groups.get(i).cloned() else {
            return;
        };
        // A file renamed with the group is at its earlier name while the group is undone.
        let editor_of = |p: &ferris_idea_languages::undo_group::Part| {
            p.step
                .and(self.editors.get(&group.location(p, redo)))
                .cloned()
        };
        let checked = check(&group, redo, |p| match editor_of(p) {
            Some(editor) => {
                let b = &editor.read(cx).state.buffer;
                Now::Editor {
                    top: b.top_step(),
                    redo: b.redo_step(),
                }
            }
            None => {
                let at = group.location(p, redo);
                Now::Disk(match self.editors.get(&at) {
                    Some(editor) => Some(editor.read(cx).state.buffer.text()),
                    None => std::fs::read_to_string(&at).ok(),
                })
            }
        });
        if let Some(reason) = self.group_occupied(&group, redo) {
            self.status = Some(reason);
            cx.notify();
            return;
        }
        if let Err(changed) = checked {
            // The group stays: undoing it in this file alone would leave the other files with the
            // new name (`SPEC-0193` v3 behaviour 3, OBS-0030, IMP-0393).
            let shown = changed.strip_prefix(&self.root).unwrap_or(&changed);
            let file = shown.display().to_string();
            self.say_failure(if redo {
                t!(
                    "refactor-cannot-redo",
                    name = crate::step_words::change_step(&group.name).as_str(),
                    file = file
                )
            } else {
                t!(
                    "refactor-cannot-undo",
                    name = crate::step_words::change_step(&group.name).as_str(),
                    file = file
                )
            });
            cx.notify();
            return;
        }
        let mut on_disk = Vec::new();
        for part in &group.parts {
            match editor_of(part) {
                Some(editor) => editor.update(cx, |e, cx| e.undo_plain(redo, cx)),
                None => on_disk.push(part),
            }
        }
        // Renamed files: redo renames them before writing their later text, undo after writing
        // the earlier text under the later name (SPEC-0148 v2 behaviour 6).
        let mut written = Ok(());
        if redo {
            written = group.move_files(true);
        }
        let written = written.and_then(|()| write(&on_disk, redo)).and_then(|()| {
            if redo {
                Ok(())
            } else {
                group.move_files(false)
            }
        });
        if written.is_ok() && !group.moves.is_empty() {
            for (from, to) in &group.moves {
                let (a, b) = if redo { (from, to) } else { (to, from) };
                self.follow_renamed_file(a, b, cx);
            }
            self.tree = self.tree.reloaded();
        }
        let located: Vec<PathBuf> = on_disk.iter().map(|p| group.location(p, !redo)).collect();
        let paths: Vec<&Path> = located.iter().map(PathBuf::as_path).collect();
        // not-shown: the name of the step in Local History
        let verb = if redo { "Redo" } else { "Undo" };
        record_history(&self.root, &paths, Some(&format!("{verb} {}", group.name)));
        self.undo_groups.set_undone(i, !redo);
        let shown = crate::step_words::change_step(&group.name);
        let (name, n) = (&shown, group.parts.len());
        match (written, redo) {
            (Ok(()), true) => self.status = Some(t!("refactor-redone", name = name, n = n)),
            (Ok(()), false) => self.status = Some(t!("refactor-undone", name = name, n = n)),
            (Err(e), true) => {
                self.say_failure(t!("refactor-redo-failed", name = name, why = e.to_string()));
            }
            (Err(e), false) => {
                self.say_failure(t!("refactor-undo-failed", name = name, why = e.to_string()));
            }
        }
        cx.notify();
    }

    /// Asks the language server for the context actions at the caret, or for the selection, on the
    /// editor's text and lists them below the caret (`ShowIntentionActions`, ⌥↩; SPEC-0076
    /// behaviour 1).
    pub(super) fn show_intentions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.here(cx) else {
            return;
        };
        // Files without a language (properties, text) still have Ferris IDEA's own fixes (SPEC-0155).
        let detected = ferris_idea_languages::LanguageId::detect(&here.path).is_some();
        let Some(editor) = self.active_editor() else {
            return;
        };
        let (text, range, offset) = {
            let e = editor.read(cx);
            let buffer = &e.state.buffer;
            let selection = e.state.carets.primary().range();
            let a = buffer
                .offset_to_position(selection.start)
                .unwrap_or_default();
            let b = buffer.offset_to_position(selection.end).unwrap_or_default();
            let range = ferris_idea_languages::insight::Range {
                start_line: a.line as u64,
                start_character: a.column as u64,
                end_line: b.line as u64,
                end_character: b.column as u64,
            };
            (buffer.text(), range, e.state.carets.primary().head)
        };
        let project_findings = editor.read(cx).project_findings_at(byte_of(&text, offset));
        let root = self.root.clone();
        // Ferris IDEA's own quick fixes at the caret come first (SPEC-0125 behaviour 3).
        let is_sql = here
            .path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"));
        let own = if is_sql {
            match self.sql_own_fixes(&text, byte_of(&text, offset), window, cx) {
                Some(fixes) => fixes,
                None => return,
            }
        } else {
            let mut own = ferris_idea_languages::inspections::fixes_at(
                &here.path,
                &text,
                byte_of(&text, offset),
            );
            // The unused declarations of the project's index (SPEC-0098 v12 behaviour 26).
            own.extend(project_findings.iter().filter_map(|f| f.fix.clone()));
            // Fixes of plugins' findings (SPEC-0166).
            own.extend(self.plugin_fixes_at(&here.path, &text, offset));
            // ESLint's fixes of the findings at the caret (SPEC-0123 v2 behaviour 3a).
            if let Some((checked, problems)) = self.eslint_findings.get(&here.path)
                && checked == &text
            {
                own.extend(ferris_idea_languages::js_tools::fixes_at(
                    problems,
                    byte_of(&text, offset),
                ));
            }
            own
        };
        // Installing the package of an unresolved Python import (SPEC-0117 v4 behaviour 8).
        let installs = if crate::python_widget::is_python_path(&here.path) {
            if self.python_env.is_none() {
                self.refresh_python(cx);
            }
            let unsatisfied = self
                .python_env
                .as_ref()
                .map(|e| e.unsatisfied.as_slice())
                .unwrap_or_default();
            crate::python_fixes::install_entries(
                editor.read(cx).server_problems(),
                &text,
                offset,
                unsatisfied,
            )
        } else {
            Vec::new()
        };
        let install_rows: Vec<String> = installs.iter().map(|f| f.title.clone()).collect();
        self.install_fixes = installs;
        // Run, Debug and Profile at a ▶ marker on the caret's line (SPEC-0076 v11 behaviour 14).
        let run_rows = self.context_run_rows(&here.path, &text, range.start_line as usize);
        if !detected && own.is_empty() && run_rows.is_empty() {
            self.hold_status(crate::intentions_model::no_actions_message(None), cx);
            return;
        }
        let own_text = text.clone();
        // The options of the own findings at the caret (SPEC-0125 v2 behaviour 8).
        let (targets, options, option_rows) = if is_sql {
            (Vec::new(), Vec::new(), Vec::new())
        } else {
            crate::intentions_model::finding_options_with(
                &here.path,
                &text,
                byte_of(&text, offset),
                project_findings.clone(),
            )
        };
        self.own_targets = targets;
        self.intention_options = options;
        self.intentions_request += 1;
        let request = self.intentions_request;
        // With own fixes at hand the list does not wait long for a slow language server.
        let has_own = !own.is_empty() || !install_rows.is_empty() || !run_rows.is_empty();
        let wait = std::time::Duration::from_secs(if has_own { 3 } else { 30 });
        let at = IntentionsAt {
            path: here.path.clone(),
            range,
            offset,
        };
        let own_titles: Vec<String> = own.iter().map(|f| f.title.clone()).collect();
        // Ferris IDEA's own offers open the list at once; the language server's actions join it
        // when they come (SPEC-0076 v12 behaviour 18).
        let local =
            crate::intentions_model::local_actions(&install_rows, &own_titles, &option_rows);
        let opened_early = !local.is_empty();
        if opened_early {
            self.own_fixes = own.clone();
            self.own_fixes_text = text.clone();
            self.open_intentions(local.clone(), at.clone(), window, cx);
        }
        // A remote document's server actions come from the host (SPEC-0318 v2 detail 8).
        let remote = self.remote_ask(&here.path);
        // The status bar says what is asked until the list or a message takes its place
        // (SPEC-0095 v10 behaviour 11).
        let progress = crate::intentions_model::progress_message(
            &t!("git-context-actions"),
            ferris_idea_languages::pool::loading(&self.root, &here.path).as_deref(),
        );
        if !opened_early {
            self.hold_status(progress.clone(), cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            let ask = at.clone();
            let found = cx
                .background_spawn(async move {
                    if let Some(remote) = remote {
                        return remote.code_actions(&ask.range);
                    }
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::actions::code_actions_in(
                        &root,
                        &ask.path,
                        Some(&text),
                        &ask.range,
                        wait,
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.intentions_request != request {
                    return;
                }
                if opened_early {
                    // The list is open with the own offers: the server's actions join it while it
                    // is still open; a missing or failing server leaves it as it is.
                    let more = crate::intentions_model::server_additions(
                        &local,
                        found.unwrap_or_default(),
                    );
                    if let Some((view, _)) = this.intentions.as_ref()
                        && !more.is_empty()
                    {
                        view.update(cx, |v, cx| v.add_actions(more, cx));
                    }
                    return;
                }
                // Own fixes stand even when the language server has nothing or is missing.
                let found = match found {
                    Err(_) if has_own => Ok(Vec::new()),
                    other => other,
                }
                .map(|lsp| {
                    // The install entries fix the import's error, so they come first.
                    let mut all: Vec<ferris_idea_languages::actions::CodeAction> = install_rows
                        .iter()
                        .cloned()
                        .chain(own.iter().map(|f| f.title.clone()))
                        .chain(option_rows.iter().cloned())
                        .map(|title| ferris_idea_languages::actions::CodeAction {
                            title,
                            kind: Some("quickfix".into()),
                            preferred: true,
                            disabled: None,
                            fixes: Vec::new(),
                        })
                        .collect();
                    all.extend(
                        lsp.into_iter()
                            .filter(|a| own.iter().all(|f| f.title != a.title)),
                    );
                    all
                })
                // Disabled intentions are left out, the others get their submenu (v11
                // behaviour 15); the run rows join (behaviour 14).
                .map(|all| {
                    let mut all = this.with_intention_options(all, cx);
                    all.extend(run_rows.iter().cloned());
                    all
                });
                this.own_fixes = own.clone();
                this.own_fixes_text = own_text.clone();
                // A server that is still loading the project is not taken at its word (v10
                // behaviour 12).
                let loading = ferris_idea_languages::pool::loading(&this.root, &at.path);
                let actions = match found {
                    Ok(a) if !a.is_empty() => a,
                    Ok(_) => {
                        this.hold_status(
                            crate::intentions_model::no_actions_message(loading.as_deref()),
                            cx,
                        );
                        return;
                    }
                    Err(e) => {
                        let said = crate::intentions_model::failed_message(
                            &t!("git-context-actions"),
                            &e,
                            loading.as_deref(),
                        );
                        this.hold_failure(said, cx);
                        return;
                    }
                };
                if this.status.as_deref() == Some(progress.as_str()) {
                    this.status = None;
                }
                this.open_intentions(actions, at, window, cx);
            });
        })
        .detach();
    }

    /// Opens the context-actions popup with `actions` for `at` (SPEC-0076 behaviour 1); also the
    /// list of expressions a refactoring shortcut can act on (SPEC-0095 v2 behaviour 6).
    pub(super) fn open_intentions(
        &mut self,
        actions: Vec<ferris_idea_languages::actions::CodeAction>,
        at: IntentionsAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let options = std::mem::take(&mut self.intention_options);
        self.refactor_own.clear();
        let own = self.own_fixes.iter().map(|f| f.title.clone()).collect();
        let view = cx.new(|cx| {
            IntentionsView::new(actions, cx)
                .with_options(options)
                .with_own(own)
        });
        self._intentions_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &IntentionsEvent, window, cx| {
                if let IntentionsEvent::RunOption(title, label) = event {
                    this.intentions = None;
                    // An intention's own options (SPEC-0076 v11 behaviour 15).
                    if this.run_intention_option(title, label, window, cx) {
                        return;
                    }
                    this.run_inspection_option(title, label, window, cx);
                    return;
                }
                // A run row (SPEC-0076 v11 behaviour 14).
                if let IntentionsEvent::Apply(title) = event
                    && this.apply_context_run(title, window, cx)
                {
                    return;
                }
                if let IntentionsEvent::Preview(title) = event {
                    if let Some(own) = this.refactor_own.iter().find(|o| o.title == title) {
                        let note = own.preview.to_owned();
                        if let Some((view, _)) = this.intentions.as_ref() {
                            view.update(cx, |v, cx| v.set_preview(title, Err(note), cx));
                        }
                        return;
                    }
                    if this.refactor_targets.iter().any(|t| &t.label == title) {
                        if let Some((view, _)) = this.intentions.as_ref() {
                            view.update(cx, |v, cx| {
                                v.set_preview(title, Err(t!("git-choose-expression")), cx)
                            });
                        }
                        return;
                    }
                    this.preview_intention(title.clone(), window, cx);
                    return;
                }
                let at = this.intentions.take().map(|(_, at)| at);
                // Ferris IDEA's own entry of Refactor This runs its action (SPEC-0095 v5 behaviour 4a).
                let own = std::mem::take(&mut this.refactor_own);
                if let IntentionsEvent::Apply(title) = event
                    && let Some(own) = own.iter().find(|o| o.title == title)
                {
                    this.refactor_targets.clear();
                    this.focus_active(window, cx);
                    this.run_action(own.action, window, cx);
                    cx.notify();
                    return;
                }
                let target = std::mem::take(&mut this.refactor_targets)
                    .into_iter()
                    .find(|t| matches!(event, IntentionsEvent::Apply(title) if &t.label == title));
                if let (Some(target), Some(at)) = (target, at.clone()) {
                    this.apply_refactoring_target(at, target, window, cx);
                    cx.notify();
                    return;
                }
                let installs = std::mem::take(&mut this.install_fixes);
                if let IntentionsEvent::Apply(title) = event
                    && let Some(fix) = installs.into_iter().find(|f| &f.title == title)
                {
                    // Through the tool window's install path (SPEC-0117 v4 behaviour 8).
                    this.own_fixes.clear();
                    this.focus_active(window, cx);
                    this.install_python(fix.specs, window, cx);
                    cx.notify();
                    return;
                }
                match (event, at) {
                    (IntentionsEvent::Apply(title), Some(at)) => {
                        let own = this.own_fixes.iter().find(|f| &f.title == title).cloned();
                        match (own, this.active_editor()) {
                            (Some(fix), Some(_)) if fix.learn.is_some() => {
                                this.learn_word(fix.learn.as_deref().unwrap_or_default(), cx);
                                this.focus_active(window, cx);
                            }
                            // "Ignore '…'" and "Disable rule '…'" (SPEC-0155 v3 behaviour 10).
                            (Some(fix), Some(_)) if fix.keep.is_some() => {
                                if let Some(keep) = fix.keep {
                                    this.keep_finding(keep, cx);
                                }
                                this.focus_active(window, cx);
                            }
                            // A key added to the bundle's other files (SPEC-0163 v3
                            // behaviour 3).
                            (Some(fix), Some(_)) if fix.bundle_key.is_some() => {
                                this.focus_active(window, cx);
                                this.add_missing_bundle_key(
                                    &at.path,
                                    fix.bundle_key.as_deref().unwrap_or_default(),
                                    cx,
                                );
                            }
                            // A fix that runs an action (SPEC-0098 v9 behaviour 17).
                            (Some(fix), Some(_)) if fix.action.is_some() => {
                                this.own_fixes.clear();
                                this.focus_active(window, cx);
                                this.run_fix_action(fix.action.unwrap_or_default(), window, cx);
                            }
                            (Some(fix), Some(editor)) => {
                                let text = std::mem::take(&mut this.own_fixes_text);
                                if editor.read(cx).state.buffer.text() == text {
                                    apply_byte_edits(&editor, &text, &fix.edits, true, cx);
                                    this.status = Some(fix.title.clone());
                                } else {
                                    this.status = Some(t!("says-file-changed-meanwhile"));
                                }
                                this.focus_active(window, cx);
                            }
                            _ => this.apply_intention(at, title.clone(), window, cx),
                        }
                        this.own_fixes.clear();
                    }
                    _ => this.focus_active(window, cx),
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.intentions = Some((view, at));
        // The list takes the place under the caret: the problem's text and documentation shown
        // there go, so nothing covers the list (SPEC-0076 v5 behaviour 9, OBS-0027 L12).
        self.doc = None;
        self.doc_hover_ask = None;
        cx.notify();
        // The popup sits under the caret as the editor painted it; right after a jump (⌘L) the
        // editor paints the new place only in the next frame, so draw the popup again then
        // (hand test 81: the first ⌥↩ showed nothing).
        cx.on_next_frame(window, |_, _, cx| cx.notify());
    }

    /// A refactoring's own shortcut (SPEC-0095 v2): asks the language server where `refactoring`
    /// can act for the selection, or for a bare caret at the caret and the expressions around it, on
    /// the editor's unsaved text. One place with one action is applied at once (the place selected
    /// first), several places are offered as a list of expressions, several actions in the
    /// context-actions popup; none says why in the status bar.
    pub(super) fn refactor_shortcut(
        &mut self,
        refactoring: ferris_idea_languages::actions::Refactoring,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(here), Some(editor)) = (self.here(cx), self.active_editor()) else {
            self.hold_status(
                t!(
                    "git-needs-file",
                    name = crate::intentions_model::refactoring_name(refactoring)
                ),
                cx,
            );
            return;
        };
        // SQL files have Ferris IDEA's own refactorings and no language server (SPEC-0152 v3
        // behaviour 6a, OBS-0068 L4): Inline inlines the WITH query at the caret, Refactor This
        // lists what the caret offers (the ⌥↩ list), the others say they are not offered here.
        if here
            .path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
        {
            use ferris_idea_languages::actions::Refactoring;
            match refactoring {
                Refactoring::Inline => self.inline_sql(&here.path, &editor, cx),
                Refactoring::Any => self.show_intentions(window, cx),
                other => self.hold_status(
                    crate::sql_editor_model::not_offered(
                        &crate::intentions_model::refactoring_name(other),
                        crate::keymaps::label,
                    ),
                    cx,
                ),
            }
            return;
        }
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            self.hold_status(
                t!(
                    "git-needs-server",
                    name = crate::intentions_model::refactoring_name(refactoring)
                ),
                cx,
            );
            return;
        }
        let (text, range, offset, selected) = {
            let e = editor.read(cx);
            let buffer = &e.state.buffer;
            let selection = e.state.carets.primary().range();
            let a = buffer
                .offset_to_position(selection.start)
                .unwrap_or_default();
            let b = buffer.offset_to_position(selection.end).unwrap_or_default();
            let range = ferris_idea_languages::insight::Range {
                start_line: a.line as u64,
                start_character: a.column as u64,
                end_line: b.line as u64,
                end_character: b.column as u64,
            };
            let selected = (!selection.is_empty())
                .then(|| buffer.slice(selection.clone()).unwrap_or_default());
            (
                buffer.text(),
                range,
                e.state.carets.primary().head,
                selected,
            )
        };
        // Refactor This offers what can act at the place: Rename on a name (the caret's word, or a
        // selection that is exactly that word) and the rest (SPEC-0095 v5 behaviour 4a, v14
        // behaviour 4b).
        let project_file = !self.files_elsewhere() && here.path.starts_with(&self.root);
        let spot = crate::intentions_model::refactor_spot(
            &here.path,
            &text,
            here.line,
            here.column,
            selected.as_deref(),
            project_file,
        );
        self.intentions_request += 1;
        let request = self.intentions_request;
        // From the first moment the status bar says what is asked, in front of the problem at
        // the caret, and whether the server is still loading (SPEC-0095 v10 behaviour 11).
        let loading = ferris_idea_languages::pool::loading(&self.root, &here.path);
        self.hold_status(
            crate::intentions_model::progress_message(
                &crate::intentions_model::refactoring_name(refactoring),
                loading.as_deref(),
            ),
            cx,
        );
        let root = self.root.clone();
        let at = IntentionsAt {
            path: here.path.clone(),
            range,
            offset,
        };
        let asked = crate::intentions_model::Asked {
            refactoring,
            selected,
            spot,
        };
        cx.spawn_in(window, async move |this, cx| {
            use crate::intentions_model::{FileServer, Outcome, Step};
            let started = std::time::Instant::now();
            let (ask, question, file) = (at.clone(), asked.clone(), text.clone());
            let (step, server) = cx
                .background_spawn(async move {
                    match FileServer::new(&root, &ask.path, file, ask.range, refactoring) {
                        Ok(mut server) => {
                            let step = crate::intentions_model::ask(&mut server, &question);
                            // Only a request that waits keeps its server.
                            let waits = matches!(step, Step::Waiting(_));
                            (step, waits.then_some(server))
                        }
                        Err(e) => (
                            Step::Done(Outcome::Status(t!(
                                "git-refactor-failed",
                                name = crate::intentions_model::refactoring_name(refactoring),
                                why = e.to_string()
                            ))),
                            None,
                        ),
                    }
                })
                .await;
            let (outcome, repeated) = match (step, server) {
                (Step::Done(outcome), _) => (outcome, false),
                // The server is still loading the project: the status bar says so, and the
                // question is repeated once when it is ready in time (v10 behaviour 12).
                (Step::Waiting(line), server) => {
                    let current = this
                        .update_in(cx, |this, _, cx| {
                            let current = this.intentions_request == request;
                            if current {
                                this.hold_status(line.clone(), cx);
                            }
                            current
                        })
                        .unwrap_or(false);
                    if !current {
                        return;
                    }
                    let left = crate::intentions_model::REFACTORING_LIMIT
                        .saturating_sub(started.elapsed());
                    let question = asked.clone();
                    let outcome = cx
                        .background_spawn(async move {
                            match server {
                                Some(mut server) => {
                                    crate::intentions_model::ask_again(&mut server, &question, left)
                                }
                                None => Outcome::Status(line),
                            }
                        })
                        .await;
                    (outcome, true)
                }
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if this.intentions_request != request {
                    return;
                }
                // An answer that comes after the wait is used only where it was asked for.
                let moved = repeated
                    && !matches!(outcome, Outcome::Status(_))
                    && this.editors.get(&at.path).is_none_or(|e| {
                        let e = e.read(cx);
                        e.state.carets.primary().head != at.offset || e.state.buffer.text() != text
                    });
                let outcome = if moved {
                    Outcome::Status(crate::intentions_model::not_repeated_message(refactoring))
                } else {
                    outcome
                };
                this.show_refactoring_outcome(refactoring, outcome, at, window, cx);
            });
        })
        .detach();
    }

    /// Shows what a refactoring's request ended in (SPEC-0095 v10 behaviour 13): one place with
    /// one action is applied, places or actions are listed, anything else is one line in the
    /// status bar, held in front of the problem at the caret.
    pub(super) fn show_refactoring_outcome(
        &mut self,
        refactoring: ferris_idea_languages::actions::Refactoring,
        outcome: crate::intentions_model::Outcome,
        at: IntentionsAt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::intentions_model::Outcome;
        let row = |title: String| ferris_idea_languages::actions::CodeAction {
            title,
            kind: Some("refactor".into()),
            preferred: false,
            disabled: None,
            fixes: Vec::new(),
        };
        match outcome {
            Outcome::Status(line) => {
                if crate::intentions_model::reports_failure(&line) {
                    self.hold_failure(line, cx);
                } else {
                    self.hold_status(line, cx);
                }
            }
            // Refactor This: the server's refactorings and Ferris IDEA's own (v5 behaviour 4a).
            Outcome::Menu { actions, own, note } => {
                // In the reference's order (v14 behaviour 4c).
                let rows = ferris_idea_languages::actions::refactor_this_rows(actions, &own);
                match note {
                    Some(note) => self.hold_status(note, cx),
                    None => self.status = None,
                }
                self.open_intentions(rows, at, window, cx);
                self.refactor_own = own;
                cx.notify();
            }
            Outcome::Places(targets) => {
                self.status = None;
                let one_place = targets.len() == 1;
                let mut targets = crate::intentions_model::target_choices(targets);
                if one_place {
                    let target = targets.remove(0);
                    if target.actions.len() == 1
                        && refactoring != ferris_idea_languages::actions::Refactoring::Any
                    {
                        self.apply_refactoring_target(at, target, window, cx);
                    } else {
                        let at = IntentionsAt {
                            range: target.range.clone(),
                            ..at
                        };
                        self.open_intentions(target.actions, at, window, cx);
                    }
                    return;
                }
                let rows = targets.iter().map(|t| row(t.label.clone())).collect();
                self.refactor_targets = targets;
                self.open_intentions(rows, at, window, cx);
            }
        }
    }

    /// Applies the first action of a refactoring's `target`, selecting the target's range in the
    /// editor first so that the change is visible where it happens (SPEC-0095 v2 behaviour 6).
    pub(super) fn apply_refactoring_target(
        &mut self,
        at: IntentionsAt,
        target: crate::intentions_model::TargetChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(action) = target.actions.first() else {
            self.hold_status(t!("git-nothing-to-apply", target = &target.label), cx);
            return;
        };
        if let Some(editor) = self.editors.get(&at.path) {
            editor.update(cx, |e, cx| {
                let b = &e.state.buffer;
                let r = &target.range;
                let start = b.position_to_offset(ferris_idea_editor::Position::new(
                    r.start_line as usize,
                    r.start_character as usize,
                ));
                let end = b.position_to_offset(ferris_idea_editor::Position::new(
                    r.end_line as usize,
                    r.end_character as usize,
                ));
                if let (Ok(start), Ok(end)) = (start, end)
                    && start != end
                {
                    e.select_range(start..end, cx);
                }
            });
        }
        let title = action.title.clone();
        let at = IntentionsAt {
            range: target.range,
            ..at
        };
        self.apply_intention(at, title, window, cx);
    }

    /// After an extraction titled `title` changed the editor of `path` from `before`: puts the caret
    /// on the name the server chose and opens the rename popup with it selected (`SPEC-0095` v3
    /// behaviour 8). Returns whether it did.
    pub(super) fn rename_introduced(
        &mut self,
        title: &str,
        path: &Path,
        before: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use ferris_idea_languages::actions::{self, CodeAction, Refactoring};
        if !actions::introduces_name(title) || self.active_path().as_deref() != Some(path) {
            return false;
        }
        let Some(editor) = self.editors.get(path).cloned() else {
            return false;
        };
        let after = editor.read(cx).state.buffer.text();
        let Some(name) = actions::introduced_name(before, &after) else {
            return false;
        };
        editor.update(cx, |e, cx| {
            e.go_to(name.line as usize, name.character as usize, cx)
        });
        self.open_rename(window, cx);
        let Some(popup) = self.goto.clone() else {
            return false;
        };
        // The popup sits at the new name, where the user looks, not at the top of the window
        // (SPEC-0095 v5 behaviour 8b; hand test 210 looked for the field at the name).
        let offset = editor.read(cx).state.carets.primary().head;
        self.goto_at = Some((popup.entity_id(), path.to_owned(), offset));
        self.extract_name_prompt = Some(name.name.clone());
        self.introduced_name =
            (!actions::has_word(before, &name.name)).then(|| (path.to_owned(), name.name.clone()));
        let action = CodeAction {
            title: title.to_owned(),
            kind: None,
            preferred: false,
            disabled: None,
            fixes: Vec::new(),
        };
        let what = [
            Refactoring::Variable,
            Refactoring::Constant,
            Refactoring::Field,
            Refactoring::Method,
        ]
        .into_iter()
        .find(|r| r.matches(&action))
        .map_or(title.to_owned(), crate::intentions_model::refactoring_name);
        self.status = Some(t!("git-type-name", what = what));
        true
    }
}
