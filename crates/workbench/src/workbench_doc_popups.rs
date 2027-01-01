//! Documentation, problem and parameter popups, hovers and the structure popup in the workbench. Moved
//! out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use crate::status_note_model::StatusAnswer;
use ferris_idea_i18n::t;

impl WorkbenchView {
    /// Asks the language server for the documentation of the symbol at the caret on the editor's
    /// text and shows it below the caret (`QuickJavaDoc`, F1 / Ctrl+Q; SPEC-0077 behaviour 1).
    pub(super) fn show_doc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A configuration key: its value, defining lines and usages (SPEC-0115 v5 behaviour 12).
        if self.show_config_key_doc(cx) {
            return;
        }
        let Some(here) = self.here(cx) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            return;
        }
        let Some(editor) = self.active_editor() else {
            return;
        };
        let (text, offset) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.state.carets.primary().head)
        };
        let root = self.root.clone();
        let remote = self.remote_ask(&here.path);
        cx.spawn_in(window, async move |this, cx| {
            let from = here.clone();
            let found = cx
                .background_spawn(async move {
                    // A remote document's documentation comes from the host (SPEC-0318).
                    if let Some(remote) = remote {
                        return remote.hover(from.line, from.column);
                    }
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::insight::hover_in(
                        &root,
                        &from.path,
                        Some(&text),
                        from.line as u64,
                        from.column as u64,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                let blocks = match found {
                    Ok(Some(h)) => crate::doc_model::blocks(&h.text),
                    Ok(None) => Vec::new(),
                    Err(e) => {
                        this.set_answer(
                            StatusAnswer::failure(t!(
                                "e3-doc-failed",
                                why = crate::crate_words::said(&e.to_string())
                            )),
                            cx,
                        );
                        cx.notify();
                        return;
                    }
                };
                // The caret moved or another file is active: the answer is stale.
                if this.here(cx).as_ref() != Some(&here) {
                    return;
                }
                if blocks.is_empty() {
                    this.status = Some(t!("e3-doc-none"));
                } else {
                    this.doc = Some(DocPopup {
                        path: here.path.clone(),
                        offset,
                        blocks,
                        problem: None,
                        pointer: None,
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Jumps to the next (previous) problem of the active editor and shows its message below the caret
    /// (`GotoNextError` F2, `GotoPreviousError` ⇧F2; SPEC-0078 behaviours 1–2).
    pub(super) fn goto_problem(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let target = {
            let e = editor.read(cx);
            crate::diagnostics_model::next(e.problems(), e.state.carets.primary().head, forward)
                .map(|p| p.range.start)
        };
        let Some(start) = target else {
            self.status = Some(t!("e3-no-problems-file"));
            cx.notify();
            return;
        };
        editor.update(cx, |e, cx| e.select_range(start..start, cx));
        self.show_problem_description(cx);
    }

    /// A hint below the caret of the active editor, closed like the documentation popup
    /// (SPEC-0073 v5 behaviour 7).
    pub(super) fn show_hint(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(path) = self.here(cx).map(|h| h.path) else {
            return;
        };
        let Some(editor) = self.active_editor() else {
            return;
        };
        let offset = editor.read(cx).state.carets.primary().head;
        self.doc = Some(DocPopup {
            path,
            offset,
            blocks: vec![crate::doc_model::DocBlock::Text(text, Vec::new())],
            problem: None,
            pointer: None,
        });
        cx.notify();
    }

    /// Shows the message of the problem at the caret below it (`ShowErrorDescription` ⌘F1 / Ctrl+F1;
    /// SPEC-0078 behaviour 3).
    pub(super) fn show_problem_description(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let head = editor.read(cx).state.carets.primary().head;
        // A second ⌘F1 adds the inspection's description (SPEC-0078 v2 behaviour 6).
        if let Some(doc) = self.doc.as_mut()
            && doc.offset == head
            && let Some(problem) = doc.problem.as_mut()
            && !problem.described
            && !problem.hover
        {
            problem.described = true;
            if let Some(id) = problem.inspection
                && ferris_idea_languages::inspections::description(id).is_some()
            {
                doc.blocks.push(crate::doc_model::DocBlock::Rule);
                doc.blocks.push(crate::doc_model::DocBlock::Heading(
                    crate::inspection_words::name(id),
                ));
                doc.blocks.extend(crate::doc_model::description_blocks(
                    &crate::inspection_words::about(id),
                ));
            }
            cx.notify();
            return;
        }
        self.show_problem_popup(head, false, cx);
    }

    /// The problem popup for the problems at char `offset` of the active editor: their messages,
    /// most serious first, and the first own fix (`SPEC-0078` v2 behaviours 3, 5, 6).
    pub(super) fn show_problem_popup(
        &mut self,
        offset: usize,
        hover: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.here(cx).map(|h| h.path) else {
            return;
        };
        let Some(editor) = self.active_editor() else {
            return;
        };
        let (messages, inspection, text) = {
            let e = editor.read(cx);
            let under = crate::diagnostics_model::under(e.problems(), offset);
            let found: Vec<&crate::diagnostics_model::Problem> = if under.is_empty() {
                crate::diagnostics_model::at(e.problems(), offset)
                    .into_iter()
                    .collect()
            } else {
                under
            };
            (
                found
                    .iter()
                    .map(|p| crate::finding_words::problem(&p.message, p.inspection))
                    .collect::<Vec<_>>(),
                found.iter().find_map(|p| p.inspection),
                e.state.buffer.text(),
            )
        };
        if messages.is_empty() {
            if !hover {
                self.doc = None;
                cx.notify();
            }
            return;
        }
        let fix =
            ferris_idea_languages::inspections::fixes_at(&path, &text, byte_of(&text, offset))
                .into_iter()
                .find(|f| f.learn.is_none() && f.keep.is_none())
                .map(|f| f.title);
        self.doc = Some(DocPopup {
            path,
            offset,
            blocks: messages
                .into_iter()
                .map(|m| crate::doc_model::DocBlock::Text(m, Vec::new()))
                .collect(),
            problem: Some(ProblemPopup {
                fix,
                inspection,
                described: false,
                hover,
                pointer_in: false,
            }),
            pointer: None,
        });
        cx.notify();
    }

    /// The pointer rests on the problem at char `offset` of the active editor, or left the
    /// problems, as the editor reports it (checks).
    pub fn rest_on_problem(&mut self, offset: Option<usize>, cx: &mut Context<Self>) {
        self.problem_hover(offset, cx);
    }

    /// The pointer rested on a problem or left the problems (SPEC-0078 v2 behaviour 5).
    pub(super) fn problem_hover(&mut self, start: Option<usize>, cx: &mut Context<Self>) {
        match start {
            // Nothing opens over the list of context actions (SPEC-0076 v5 behaviour 9).
            Some(_) if self.intentions.is_some() => {}
            Some(offset) => {
                // A popup opened by a key stays; documentation shown on hover gives way.
                if self.doc.as_ref().is_some_and(|d| {
                    d.pointer.is_none() && d.problem.as_ref().is_none_or(|p| !p.hover)
                }) {
                    return;
                }
                self.show_problem_popup(offset, true, cx);
            }
            None => {
                let hovered = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.problem.as_ref())
                    .is_some_and(|p| p.hover && !p.pointer_in);
                if hovered {
                    self.doc = None;
                    cx.notify();
                }
            }
        }
    }

    /// The pointer rested on the word starting at char `start` of the active editor, or left it:
    /// ask for its documentation and show it, or hide documentation shown on hover
    /// (SPEC-0077 v6 behaviour 5).
    pub(super) fn doc_hover(
        &mut self,
        start: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(start) = start else {
            self.doc_hover_ask = None;
            // The pointer may be on its way into the popup; it closes unless it arrived there.
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let leave = this.doc_hover_ask.is_none()
                        && this.doc.as_ref().is_some_and(|d| d.pointer == Some(false));
                    if leave {
                        this.doc = None;
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        };
        // A popup opened by a key, or a problem popup, stays; nothing opens over the list of
        // context actions (SPEC-0076 v5 behaviour 9).
        if self.doc.as_ref().is_some_and(|d| d.pointer.is_none()) || self.intentions.is_some() {
            return;
        }
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&path).is_none() {
            return;
        }
        let (text, revision, position) = {
            let e = editor.read(cx);
            (
                e.state.buffer.text(),
                e.revision(),
                e.state.buffer.offset_to_position(start),
            )
        };
        let Ok(position) = position else {
            return;
        };
        let asked = crate::doc_model::HoverAsk {
            path: path.clone(),
            start,
            revision,
        };
        self.doc_hover_ask = Some(asked.clone());
        let (root, remote) = (self.root.clone(), self.remote_ask(&path));
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    // A remote document's documentation comes from the host (SPEC-0318).
                    if let Some(remote) = remote {
                        return remote.hover(position.line, position.column);
                    }
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::insight::hover_in(
                        &root,
                        &path,
                        Some(&text),
                        position.line as u64,
                        position.column as u64,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                // Nothing found or a failure shows nothing: the pointer only passed by.
                let Ok(Some(hover)) = found else {
                    return;
                };
                let revision = this
                    .editors
                    .get(&asked.path)
                    .map_or(u64::MAX, |e| e.read(cx).revision());
                if !asked.still_wanted(this.doc_hover_ask.as_ref(), revision)
                    || this.doc.as_ref().is_some_and(|d| d.pointer.is_none())
                {
                    return;
                }
                let blocks = crate::doc_model::blocks(&hover.text);
                if blocks.is_empty() {
                    return;
                }
                this.doc = Some(DocPopup {
                    path: asked.path.clone(),
                    offset: asked.start,
                    blocks,
                    problem: None,
                    pointer: Some(false),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether documentation shown by the resting pointer is open (checks).
    pub fn doc_hover_shown(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| d.pointer.is_some())
    }

    /// Applies Ferris IDEA's first quick fix for the problems at the caret, or at the problem popup's
    /// place, without a list (⌥⇧↩; SPEC-0078 v2 behaviours 5, 7).
    pub(super) fn apply_first_fix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(path) = self.here(cx).map(|h| h.path) else {
            return;
        };
        let offset = self
            .doc
            .as_ref()
            .filter(|d| d.problem.is_some())
            .map(|d| d.offset)
            .unwrap_or_else(|| editor.read(cx).state.carets.primary().head);
        let text = editor.read(cx).state.buffer.text();
        let at = byte_of(&text, offset);
        let fix = ferris_idea_languages::inspections::fixes_at(&path, &text, at)
            .into_iter()
            .chain(
                editor
                    .read(cx)
                    .project_findings_at(at)
                    .into_iter()
                    .filter_map(|f| f.fix),
            )
            .find(|f| f.learn.is_none() && f.keep.is_none());
        self.doc = None;
        match fix {
            Some(fix) if fix.action.is_some() => {
                // Safe Delete works on the declaration at the caret (SPEC-0098 v12 behaviour 26).
                editor.update(cx, |e, cx| e.select_range(offset..offset, cx));
                self.focus_active(window, cx);
                self.run_fix_action(fix.action.unwrap_or_default(), window, cx);
            }
            // The bundle's other files change (SPEC-0163 v3 behaviour 3, IMP-0536).
            Some(fix) if fix.bundle_key.is_some() => {
                self.add_missing_bundle_key(
                    &path,
                    fix.bundle_key.as_deref().unwrap_or_default(),
                    cx,
                );
            }
            Some(fix) => {
                apply_byte_edits(&editor, &text, &fix.edits, true, cx);
                self.status = Some(fix.title);
            }
            None => self.status = Some(t!("e3-no-quick-fix")),
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Runs an option of an own finding's submenu: fix all of its kind in the file, suppress it,
    /// turn the inspection off or open its settings (`SPEC-0125` v2 behaviour 8).
    pub(super) fn run_inspection_option(
        &mut self,
        title: &str,
        label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::intentions_model::FindingOption;
        let Some((_, id, at)) = self
            .own_targets
            .iter()
            .find(|(t, _, _)| t == title)
            .cloned()
        else {
            return;
        };
        let (Some(editor), Some(path)) = (self.active_editor(), self.here(cx).map(|h| h.path))
        else {
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        self.focus_active(window, cx);
        let edits = match FindingOption::of_label(label) {
            Some(FindingOption::FixAll) => Some(ferris_idea_languages::inspections::fix_all(
                &path, &text, id,
            )),
            Some(FindingOption::Suppress(scope)) => {
                ferris_idea_languages::inspections::suppress(&text, at, id, scope)
            }
            Some(FindingOption::Disable) => {
                self.set_inspection(id, Some(false), None, cx);
                self.status = Some(t!(
                    "e3-inspection-off",
                    name = crate::inspection_words::name(id)
                ));
                cx.notify();
                return;
            }
            Some(FindingOption::Settings) => {
                self.open_inspection_settings(Some(id), window, cx);
                return;
            }
            Some(FindingOption::SuppressAll) => {
                ferris_idea_languages::inspections::suppress_all(&text, at)
            }
            Some(FindingOption::FixOnly) => {
                self.set_inspection(
                    id,
                    None,
                    Some(ferris_idea_languages::inspections::Level::Info),
                    cx,
                );
                self.status = Some(t!(
                    "e3-inspection-quiet",
                    name = crate::inspection_words::name(id),
                    note =
                        (crate::keymaps::in_parens(&crate::keymaps::label("ShowIntentionActions")))
                            .to_string()
                ));
                cx.notify();
                return;
            }
            Some(FindingOption::RunOnScope) => {
                // The scope dialog for this inspection only (SPEC-0098 v4 behaviour 10).
                let choices =
                    crate::problems_model::InspectScope::choices(self.active_path().as_deref());
                self.inspect_only = Some(id);
                self.copyright_dialog = false;
                self.inspect_dialog = Some((choices, 0));
                window.focus(&self.inspect_dialog_focus, cx);
                cx.notify();
                return;
            }
            None => return,
        };
        match edits.filter(|e| !e.is_empty()) {
            Some(edits) => {
                apply_byte_edits(&editor, &text, &edits, true, cx);
                self.status = Some(label.to_owned());
            }
            None => self.status = Some(t!("e3-nothing-to-change")),
        }
        cx.notify();
    }

    /// Changes an inspection in the project's profile and re-inspects the open editors
    /// (`SPEC-0315` behaviours 2–3).
    pub fn set_inspection(
        &mut self,
        id: &str,
        enabled: Option<bool>,
        level: Option<ferris_idea_languages::inspections::Level>,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_languages::inspection_profile as profile;
        let mut current = profile::load(&self.root).unwrap_or_default();
        current.set(id, enabled, level);
        if let Err(e) = profile::save(&self.root, &current) {
            self.set_answer(
                StatusAnswer::failure(t!("e3-profile-not-written", why = e.to_string())),
                cx,
            );
        }
        self.reinspect_editors(cx);
    }

    /// Returns an inspection to its default in the project's profile (`SPEC-0315` behaviour 4).
    pub fn reset_inspection(&mut self, id: &str, cx: &mut Context<Self>) {
        use ferris_idea_languages::inspection_profile as profile;
        let mut current = profile::load(&self.root).unwrap_or_default();
        current.reset(id);
        if let Err(e) = profile::save(&self.root, &current) {
            self.set_answer(
                StatusAnswer::failure(t!("e3-profile-not-written", why = e.to_string())),
                cx,
            );
        }
        self.reinspect_editors(cx);
    }

    /// Runs the own inspections of every open editor again (after a profile change).
    pub(super) fn reinspect_editors(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        for (path, e) in &self.editors {
            let level = ferris_idea_languages::highlighting::level(&root, path);
            e.update(cx, |e, cx| {
                e.set_highlight_level(level);
                e.reinspect(cx)
            });
        }
        cx.notify();
    }

    /// "More actions…" of the problem popup: the caret to the problem and the ⌥↩ list there.
    pub(super) fn problem_more_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offset = self.doc.take().map(|d| d.offset);
        if let (Some(offset), Some(editor)) = (offset, self.active_editor()) {
            editor.update(cx, |e, cx| e.select_range(offset..offset, cx));
        }
        self.focus_active(window, cx);
        self.show_intentions(window, cx);
    }

    /// Asks the language server for the symbols of the active file on the editor's text and lists them
    /// as a tree, opened on the symbol around the caret (`FileStructurePopup` ⌘F12 / Ctrl+F12;
    /// SPEC-0079 behaviour 1).
    pub(super) fn show_structure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // ⌘F12 again shows the inherited members (SPEC-0079 v4 behaviour 9).
        if let Some(view) = self.structure.clone() {
            view.update(cx, |v, cx| {
                v.toggle(crate::structure_view::StructureFilter::Inherited, cx)
            });
            return;
        }
        let Some(here) = self.here(cx) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            return;
        }
        let Some(editor) = self.active_editor() else {
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let file = here.path.clone();
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::insight::symbols_in(
                        &root,
                        &file,
                        Some(&text),
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // No package row (SPEC-0079 v3 behaviour 6).
                let found = found.map(crate::structure_model::without_packages);
                let symbols = match found {
                    Ok(s) if !s.is_empty() => s,
                    Ok(_) => {
                        this.status = Some(t!("e3-no-symbols"));
                        cx.notify();
                        return;
                    }
                    Err(e) => {
                        this.set_answer(
                            StatusAnswer::failure(t!(
                                "e3-structure-failed",
                                why = crate::crate_words::said(&e.to_string())
                            )),
                            cx,
                        );
                        cx.notify();
                        return;
                    }
                };
                let name = here
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let caret = (here.line as u64, here.column as u64);
                let view = cx.new(|cx| StructureView::new(&name, symbols, caret, cx));
                this._structure_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    move |this, view, event: &StructureEvent, window, cx| {
                        match event {
                            StructureEvent::Open(line, character) => {
                                this.structure = None;
                                this.remember_place(cx);
                                if let Some(editor) = this.active_editor() {
                                    let (line, column) = (*line as usize, *character as usize);
                                    editor.update(cx, |e, cx| e.go_to(line, column, cx));
                                }
                                this.focus_active(window, cx);
                            }
                            // An inherited member in another file (SPEC-0079 v4 behaviour 9).
                            StructureEvent::OpenAt(path, line, character) => {
                                this.structure = None;
                                this.remember_place(cx);
                                let place = Place {
                                    path: path.clone(),
                                    line: *line as usize,
                                    column: *character as usize,
                                };
                                this.show_place(&place, window, cx);
                            }
                            StructureEvent::Inherited => {
                                this.request_inherited(view.clone(), window, cx);
                            }
                            StructureEvent::Close => {
                                this.structure = None;
                                this.focus_active(window, cx);
                            }
                        }
                        cx.notify();
                    },
                ));
                window.focus(&view.read(cx).focus(), cx);
                this.structure_at = this.caret_anchor(cx);
                this.structure = Some(view);
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks the server for the inherited members of the types of the file the structure popup
    /// shows and hands them to it (SPEC-0079 v4 behaviour 9).
    pub(super) fn request_inherited(
        &mut self,
        view: Entity<StructureView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.structure_at.as_ref().map(|(p, _)| p.clone()) else {
            return;
        };
        let Some(text) = self
            .editors
            .get(&path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            return;
        };
        self.status = Some(t!("e3-looking-inherited"));
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(async {
                        let wait = std::time::Duration::from_secs(5);
                        let symbols = ferris_idea_languages::insight::symbols_in(
                            &root,
                            &path,
                            Some(&text),
                            wait,
                        )
                        .await?;
                        ferris_idea_languages::structure::with_inherited_in(
                            &root,
                            &path,
                            Some(&text),
                            symbols,
                            wait,
                        )
                        .await
                    })
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match found {
                    Ok(symbols) => {
                        let none = symbols.iter().all(|s| s.inherited_from.is_none());
                        this.status = none.then(|| t!("e3-no-supertypes"));
                        view.update(cx, |v, cx| v.set_inherited(symbols, cx));
                    }
                    Err(e) => {
                        this.set_answer(
                            StatusAnswer::failure(t!(
                                "e3-supertypes-failed",
                                why = crate::crate_words::said(&e.to_string())
                            )),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The File Structure popup, if it is open.
    pub fn structure_popup(&self) -> Option<Entity<StructureView>> {
        self.structure.clone()
    }

    /// Shows the signatures of the call around the caret above it (`ParameterInfo` ⌘P / Ctrl+P;
    /// SPEC-0080 behaviour 1). While open it follows typing and caret moves (behaviour 3).
    pub(super) fn show_params(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(path) = self.here(cx).map(|h| h.path) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&path).is_none() {
            return;
        }
        self.request_params(path, editor, ParamsAsk::Open, window, cx);
    }

    /// Asks for the signatures at the caret of `editor`: opens a new popup, or refreshes the open one
    /// (closing it when the caret left the call).
    pub(super) fn request_params(
        &mut self,
        path: PathBuf,
        editor: Entity<EditorView>,
        ask: ParamsAsk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, caret, revision, line, column) = {
            let e = editor.read(cx);
            let caret = e.caret();
            let at = e.state.buffer.offset_to_position(caret).unwrap_or_default();
            (
                e.state.buffer.text(),
                caret,
                e.revision(),
                at.line,
                at.column,
            )
        };
        if let Some(p) = self.params.as_mut() {
            p.pending = true;
        }
        let root = self.root.clone();
        // A remote document's signatures come from the host (SPEC-0318 v2 detail 8).
        let remote = self.remote_ask(&path);
        cx.spawn_in(window, async move |this, cx| {
            let file = path.clone();
            let found = cx
                .background_spawn(async move {
                    if let Some(remote) = remote {
                        return remote.signature(line, column);
                    }
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::insight::signature_help_in(
                        &root,
                        &file,
                        Some(&text),
                        line as u64,
                        column as u64,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let open = ask != ParamsAsk::Refresh;
                if !open && this.params.is_none() {
                    return; // closed meanwhile
                }
                match found {
                    Ok(Some(help)) => {
                        if let Some(p) = this.params.as_mut().filter(|_| !open) {
                            p.renew(help);
                            p.asked = (caret, revision);
                            p.pending = false;
                        } else {
                            let watch =
                                cx.observe_in(&editor, window, |this, editor, window, cx| {
                                    this.follow_params(editor, window, cx)
                                });
                            this.params = Some(ParamInfo {
                                path,
                                offset: caret,
                                help,
                                asked: (caret, revision),
                                pending: false,
                                overload: None,
                                _watch: watch,
                            });
                        }
                    }
                    Ok(None) => {
                        this.params = None;
                        if ask == ParamsAsk::Open {
                            this.status = Some(t!("e3-no-parameters"));
                        }
                    }
                    Err(e) => {
                        this.params = None;
                        if ask == ParamsAsk::Open {
                            this.set_answer(
                                StatusAnswer::failure(t!(
                                    "e3-parameters-failed",
                                    why = e.to_string()
                                )),
                                cx,
                            );
                        }
                    }
                }
                // The caret may have moved while the server answered.
                if let Some(editor) = this
                    .params
                    .as_ref()
                    .and_then(|p| this.editors.get(&p.path))
                    .cloned()
                {
                    this.follow_params(editor, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens parameter info by itself a moment after `(` was typed, if the caret is still right after
    /// it and nothing else is open (SPEC-0080 v2 behaviour 6).
    pub(super) fn auto_params(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(path) = self.here(cx).map(|h| h.path) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&path).is_none() {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PARAMS_AUTO_DELAY).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let still = {
                    let e = editor.read(cx);
                    let caret = e.caret();
                    caret > 0 && e.state.buffer.slice(caret - 1..caret).ok().as_deref() == Some("(")
                };
                let active = this.active_editor().is_some_and(|a| a == editor);
                if still && active && this.params.is_none() && this.completion.is_none() {
                    this.request_params(path, editor, ParamsAsk::Auto, window, cx);
                }
            });
        })
        .detach();
    }

    /// Opens the completion list by itself shortly after typing stops, when the caret follows an
    /// identifier (not starting with a digit) or a member access (`.`, `->`, `::`) outside comments and
    /// strings, in the focused editor (SPEC-0072 v3 behaviour 8); in a `.sql` file with a connection
    /// also after `FROM`, `JOIN`, `INTO` or `UPDATE` and a space (SPEC-0014 v3 behaviour 17).
    pub(super) fn auto_complete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        if !editor.read(cx).focus().is_focused(window) {
            return;
        }
        let Some(path) = self.here(cx).map(|h| h.path) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&path).is_none()
            && !ferris_idea_languages::config_completion::is_config_path(&path)
            && ferris_idea_nosql::System::of_console(&path).is_none()
        {
            return;
        }
        let sql_file = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("sql"));
        let html_file = ferris_idea_languages::html_css::is_html(&path);
        self.auto_complete_seq += 1;
        let seq = self.auto_complete_seq;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(COMPLETION_AUTO_DELAY).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let wanted = {
                    let e = editor.read(cx);
                    let caret = e.caret();
                    let before = e
                        .state
                        .buffer
                        .slice(caret.saturating_sub(64)..caret)
                        .unwrap_or_default();
                    // A `class` or `id` value of an HTML file is a string that still opens the
                    // list (SPEC-0072 v15 behaviour 52).
                    let in_text = caret > 0
                        && e.in_comment_or_string(caret - 1)
                        && !(html_file && {
                            let s = e.status();
                            ferris_idea_languages::html_css::value_word(
                                &e.state.buffer.text(),
                                (s.line - 1) as u64,
                                (s.column - 1) as u64,
                            )
                            .is_some()
                        });
                    !in_text
                        && (completion_model::auto_trigger(&before)
                            || sql_file
                                && completion_model::sql_auto_trigger(&before)
                                && this.console_connection(cx).is_some())
                };
                let active = this.active_editor().is_some_and(|a| a == editor);
                if wanted
                    && active
                    && seq == this.auto_complete_seq
                    && this.completion.is_none()
                    && editor.read(cx).focus().is_focused(window)
                {
                    this.start_completion(true, window, cx);
                }
            });
        })
        .detach();
    }

    /// Refreshes open parameter info after an edit or caret move in its editor.
    pub(super) fn follow_params(
        &mut self,
        editor: Entity<EditorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.params.as_ref() else {
            return;
        };
        let now = {
            let e = editor.read(cx);
            (e.caret(), e.revision())
        };
        if p.pending || now == p.asked {
            return;
        }
        let path = p.path.clone();
        self.request_params(path, editor, ParamsAsk::Refresh, window, cx);
    }

    /// The signatures shown with the active parameter's name, if parameter info is open.
    pub fn param_info(&self) -> Option<(Vec<String>, Option<String>)> {
        let p = self.params.as_ref()?;
        let labels = p.help.signatures.iter().map(|s| s.label.clone()).collect();
        let active = p
            .help
            .signatures
            .get(p.help.active_signature)
            .and_then(|s| {
                let r = s.parameters.get(s.active_parameter?)?;
                Some(s.label.chars().skip(r.start).take(r.len()).collect())
            });
        Some((labels, active))
    }

    /// Where parameter info goes (`SPEC-0080` v5 behaviour 9): over the line of the offset it
    /// was opened at, starting at that offset and moved left only as far as needed to stay inside
    /// the editor area; `None` while closed or before the editor was drawn.
    pub fn params_placement(&self, cx: &gpui::App) -> Option<crate::popup_place::Place> {
        let p = self.params.as_ref()?;
        let (spot, area) = self.editors.get(&p.path)?.read(cx).caret_spot(p.offset)?;
        let (width, height) = params_size(&p.help);
        Some(crate::popup_place::place_over_caret(
            spot, area, width, height,
        ))
    }

    pub(super) fn params_overlay(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let p = self.params.as_ref()?;
        let place = self.params_placement(cx)?;
        let pal = Palette::current();
        let active_sig = p.help.active_signature;
        let rows = p.help.signatures.iter().enumerate().map(|(i, s)| {
            let chars: Vec<char> = s.label.chars().collect();
            let active = s
                .active_parameter
                .and_then(|a| s.parameters.get(a))
                .cloned();
            let piece = |r: std::ops::Range<usize>| {
                chars[r.start.min(chars.len())..r.end.min(chars.len())]
                    .iter()
                    .collect::<String>()
            };
            let row = div()
                .flex()
                .px_2()
                .h(px(PARAMS_ROW))
                .items_center()
                .font_family(crate::fonts::editor_family())
                .text_color(c(if i == active_sig {
                    pal.ui_text
                } else {
                    pal.ui_dim
                }));
            match active.filter(|_| i == active_sig) {
                Some(r) => row
                    .child(piece(0..r.start))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(c(pal.ui_text))
                            .child(piece(r.clone())),
                    )
                    .child(piece(r.end..chars.len())),
                None => row.child(s.label.clone()),
            }
        });
        // Placed by the rule above; the toolkit only keeps it inside the window and never turns
        // it around (its default puts a popup too wide for the right side left of the anchor,
        // over the project tree: window check 2026-11-18 gap P1).
        Some(
            gpui::anchored()
                .anchor(if place.above {
                    gpui::Anchor::BottomLeft
                } else {
                    gpui::Anchor::TopLeft
                })
                .position(gpui::point(px(place.x), px(place.y)))
                .snap_to_window_with_margin(px(4.))
                .child(
                    div()
                        .occlude()
                        .flex()
                        .flex_col()
                        .py_1()
                        .bg(c(pal.island))
                        .border_1()
                        .border_color(c(pal.separator))
                        .rounded(px(6.))
                        .shadow_lg()
                        .children(rows),
                ),
        )
    }

    /// The first fix the problem popup offers, if a problem popup is open (tests).
    pub fn problem_popup_fix(&self) -> Option<String> {
        self.doc.as_ref()?.problem.as_ref()?.fix.clone()
    }

    /// The blocks of the documentation popup, if it is open.
    pub fn doc_blocks(&self) -> Option<Vec<crate::doc_model::DocBlock>> {
        self.doc.as_ref().map(|d| d.blocks.clone())
    }

    pub(super) fn doc_overlay(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let doc = self.doc.as_ref()?;
        let at = self
            .editors
            .get(&doc.path)?
            .read(cx)
            .point_below(doc.offset)?;
        let p = Palette::current();
        let blocks = doc_block_elements(&doc.blocks, p);
        // The first fix and "More actions…" of a problem popup (SPEC-0078 v2 behaviours 5–6).
        let links = doc.problem.as_ref().map(|problem| {
            let link = |id: &'static str, label: String, keys: String| {
                div()
                    .id(id)
                    .flex()
                    .gap_1()
                    .cursor_pointer()
                    .child(div().text_color(c(p.link)).child(label))
                    .child(div().text_color(c(p.ui_dim)).child(keys))
            };
            div()
                .mt_1()
                .px_3()
                .py_1()
                .border_t_1()
                .border_color(c(p.separator))
                .flex()
                .gap_4()
                .when_some(problem.fix.clone(), |d, title| {
                    d.child(
                        link(
                            "problem-fix-link",
                            crate::finding_words::title(&title),
                            crate::keymaps::label("MoveToolWindowTabToEditorAction"),
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.apply_first_fix(window, cx)),
                        ),
                    )
                })
                .child(
                    link(
                        "problem-more-actions",
                        t!("e3-more-actions"),
                        crate::keymaps::label("ShowIntentionActions"),
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.problem_more_actions(window, cx)),
                    ),
                )
        });
        // Below the word, and kept inside the window like the parameter popup above.
        Some(
            gpui::anchored()
                .position(gpui::point(at.x, at.y + px(2.)))
                .snap_to_window_with_margin(px(4.))
                .child(
                    div()
                        .id("doc-popup")
                        .debug_selector(|| "doc-popup".into())
                        .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                            let Some(doc) = this.doc.as_mut() else {
                                return;
                            };
                            // Documentation shown on hover closes when the pointer leaves it (SPEC-0077
                            // v6 behaviour 5), unless the pointer went back onto its word.
                            if let Some(pointer) = doc.pointer.as_mut() {
                                *pointer = *inside;
                            }
                            let leave = match doc.problem.as_mut() {
                                Some(problem) => {
                                    problem.pointer_in = *inside;
                                    problem.hover && !*inside
                                }
                                None => doc.pointer == Some(false) && this.doc_hover_ask.is_none(),
                            };
                            if leave {
                                this.doc = None;
                                cx.notify();
                            }
                        }))
                        .w(px(520.))
                        .max_h(px(360.))
                        .overflow_y_scroll()
                        .occlude()
                        .flex()
                        .flex_col()
                        .py_1()
                        .bg(c(p.island))
                        .border_1()
                        .border_color(c(p.separator))
                        .rounded(px(6.))
                        .shadow_lg()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            if this.close_popup(Popup::Doc) {
                                cx.notify();
                            }
                        }))
                        .children(blocks)
                        .children(links),
                ),
        )
    }

    /// The context-actions popup, if it is open.
    pub fn intentions_popup(&self) -> Option<Entity<IntentionsView>> {
        self.intentions.as_ref().map(|(v, _)| v.clone())
    }
}
