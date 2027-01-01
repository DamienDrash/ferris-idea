//! Navigation and background requests of the editors in the workbench: places, declarations,
//! diagnostics, semantic tokens, usage counts and parameter hints. Moved out of `workbench_view.rs`
//! without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::t;

impl WorkbenchView {
    /// Opens `place` and puts the caret there.
    pub(super) fn show_place(
        &mut self,
        place: &Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_goto_on_navigation(cx);
        // A remote project's place is a document of the session, never a file here
        // (SPEC-0318 behaviour 11): open it there and go to the place once it is open.
        if self.remote_project.is_some() && self.remote_rel(&place.path).is_some() {
            if let Some(editor) = self.editors.get(&place.path).cloned() {
                self.open(&place.path, window, cx);
                let (line, column) = (place.line, place.column);
                editor.update(cx, |e, cx| e.go_to(line, column, cx));
            } else {
                self.remote_open_at(&place.path, place.line, place.column, window, cx);
            }
            return;
        }
        if !place.path.is_file() {
            self.nav.forget(&place.path);
            // Never a silent no-op (SPEC-0071 v6 behaviour 8).
            self.status = Some(t!(
                "e4-goto-no-file",
                place = format!(
                    "{}",
                    place
                        .path
                        .strip_prefix(&self.root)
                        .unwrap_or(&place.path)
                        .display()
                )
            ));
            cx.notify();
            return;
        }
        self.open(&place.path, window, cx);
        if let Some(editor) = self.editors.get(&place.path) {
            let (line, column) = (place.line, place.column);
            editor.update(cx, |e, cx| e.go_to(line, column, cx));
        }
    }

    /// Records the caret's place before a jump (behaviour 4).
    pub(super) fn remember_place(&mut self, cx: &gpui::App) {
        self.close_goto_on_navigation(cx);
        if let Some(here) = self.here(cx) {
            self.places
                .visit(here.clone(), std::time::SystemTime::now(), false);
            self.nav.jumped(here);
        }
    }

    /// A navigation moves the caret to another place: an open Go to Line, Recent Files or Recent
    /// Locations popup no longer belongs to it and closes (`SPEC-0069` v5 behaviour 10, OBS-0119
    /// K1). The name popups of the family (rename, signature, move) stay.
    pub(super) fn close_goto_on_navigation(&mut self, cx: &gpui::App) {
        if self
            .goto
            .as_ref()
            .is_some_and(|g| g.read(cx).is_navigation())
        {
            self.close_popup(Popup::Goto);
        }
    }

    /// Back (`Back`) or Forward (`Forward`) through the places left by jumps (behaviour 4).
    pub(super) fn navigate(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.here(cx) else {
            return;
        };
        let to = if forward {
            self.nav.forward(here)
        } else {
            self.nav.back(here)
        };
        if let Some(place) = to {
            self.show_place(&place, window, cx);
        }
    }

    /// Asks the language server for the declaration of the symbol at the caret and jumps there
    /// (`GotoDeclaration`, ⌘B or ⌘-click; SPEC-0071 behaviours 1–3).
    pub(super) fn goto_declaration(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A configuration key leads to the line that defines it, or back to the code that reads
        // it (SPEC-0115 v5 behaviour 12); no language server knows these.
        if self.goto_config_key(window, cx) {
            return;
        }
        self.goto_locations(
            ferris_idea_languages::insight::LocationKind::Definition,
            window,
            cx,
        );
    }

    /// Jumps to what the language server finds for the symbol at the caret on the editor's text:
    /// its declaration (SPEC-0071), the declaration of its type or its implementations (SPEC-0081).
    /// One target is opened directly; several are offered in a chooser popup.
    pub(super) fn goto_locations(
        &mut self,
        kind: ferris_idea_languages::insight::LocationKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_languages::insight::LocationKind;
        let Some(here) = self.here(cx) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            return;
        }
        let what = match kind {
            LocationKind::Definition | LocationKind::References => "decl",
            LocationKind::TypeDefinition => "type",
            LocationKind::Implementation => "impl",
        };
        // The server gets the editor's text, so unsaved edits count.
        let text = self.active_editor().map(|e| e.read(cx).state.buffer.text());
        // A caret right after a name asks about that name (SPEC-0071 v5 behaviour 7).
        let column = self
            .active_editor()
            .and_then(|e| e.read(cx).state.buffer.line(here.line))
            .map_or(here.column, |line| {
                crate::nav_model::symbol_column(&line, here.column)
            });
        self.status = Some(t!("e4-goto-looking", kind = what));
        cx.notify();
        let root = self.root.clone();
        let from = here.clone();
        let language = ferris_idea_languages::LanguageId::detect(&here.path);
        let remote = self.remote_ask(&here.path);
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    // A remote document asks the host; its targets are remote documents of this
                    // window (SPEC-0318 behaviour 11).
                    if let Some(remote) = remote {
                        return remote
                            .found(from.line, column, kind)
                            .map(|f| (f, Vec::new()));
                    }
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    let found = rt
                        .block_on(ferris_idea_languages::insight::found_in(
                            &root,
                            &from.path,
                            text.as_deref(),
                            from.line as u64,
                            column as u64,
                            kind,
                            std::time::Duration::from_secs(30),
                        ))
                        .map_err(|e| match (e, language) {
                            // Which server is missing and how to get it (SPEC-0042 v7 behaviour 15).
                            (ferris_idea_languages::lsp::LspError::NoServer(why), Some(l)) => {
                                ferris_idea_languages::servers::no_server_message(l, &why)
                            }
                            (e, _) => {
                                t!(
                                    "e4-goto-no-answer",
                                    why = crate::crate_words::said(&e.to_string())
                                )
                            }
                        })?;
                    // Several targets: the class, package and module of each for the chooser,
                    // within 5 s (SPEC-0081 v2 behaviour 4).
                    let contexts = if found.locations.len() > 1 {
                        rt.block_on(ferris_idea_languages::context::contexts_in(
                            &root,
                            &from.path,
                            text.as_deref(),
                            &found.locations,
                            std::time::Duration::from_secs(5),
                        ))
                        .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    Ok::<_, String>((found, contexts))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let (found, contexts) = match found {
                    Ok(found) => found,
                    Err(e) => {
                        this.status = Some(e);
                        cx.notify();
                        return;
                    }
                };
                let outside = found.outside;
                let outside_places = found.outside_places;
                let known: Vec<(Place, ferris_idea_languages::context::PlaceContext)> = found
                    .locations
                    .iter()
                    .zip(contexts)
                    .map(|(l, c)| {
                        (
                            Place {
                                path: l.path.canonicalize().unwrap_or(l.path.clone()),
                                line: l.range.start_line as usize,
                                column: l.range.start_character as usize,
                            },
                            c,
                        )
                    })
                    .collect();
                let found_places: Vec<Place> = found
                    .locations
                    .into_iter()
                    .map(|l| Place {
                        path: l.path.canonicalize().unwrap_or(l.path),
                        line: l.range.start_line as usize,
                        column: l.range.start_character as usize,
                    })
                    .collect();
                // ⌘B on the declaration itself lists its usages (SPEC-0071 v7 behaviour 9).
                if kind == LocationKind::Definition
                    && crate::nav_model::on_declaration(&found_places, &here)
                {
                    this.status = None;
                    this.show_usages_popup(window, cx);
                    return;
                }
                // A declaration on the caret's own line is not a jump; for types and
                // implementations only the caret's own place is skipped. A server that indexed a
                // file twice names one place twice (ruby-lsp, hand test 110): one place is a jump,
                // not a choice (SPEC-0071 v6 behaviour 8; hand test 209, D59).
                let targets = crate::nav_model::jump_targets(
                    found_places,
                    &here,
                    matches!(kind, LocationKind::Definition | LocationKind::References),
                );
                match targets.len() {
                    // Only in a library class (SPEC-0042 v7 behaviour 16): its source from the
                    // library's sources archive (SPEC-0149 v3 behaviour 11).
                    0 if !outside.is_empty() => {
                        let opened = outside_places.first().and_then(|(uri, line)| {
                            let cache = ferris_idea_core::user_cache_dir()?;
                            let file = ferris_idea_languages::javadoc::library_source(uri, &cache)?;
                            let line = if *line > 0 {
                                *line as usize
                            } else {
                                let class = ferris_idea_languages::javadoc::library_class(uri)?;
                                std::fs::read_to_string(&file)
                                    .map(|t| {
                                        ferris_idea_languages::javadoc::declaration_line(&t, &class)
                                    })
                                    .unwrap_or(0)
                            };
                            Some((file, line))
                        });
                        match opened {
                            Some((file, line)) => {
                                // v4: the jump scrolls the declaration into view like any other
                                // (it opens folds too), and the status line says what the copy
                                // is (SPEC-0149 v4 behaviour 11).
                                let archive = file
                                    .strip_prefix(
                                        ferris_idea_core::user_cache_dir()
                                            .unwrap_or_default()
                                            .join("library-sources"),
                                    )
                                    .ok()
                                    .and_then(|r| r.components().next())
                                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                this.nav.jumped(here.clone());
                                this.open(&file, window, cx);
                                if let Some(editor) = this.editors.get(&file).cloned() {
                                    editor.update(cx, |e, cx| {
                                        e.set_read_only(true);
                                        e.go_to(line, 0, cx);
                                    });
                                }
                                this.status =
                                    Some(t!("e4-goto-library", archive = archive.to_string()));
                            }
                            None => {
                                this.status = Some(t!(
                                    "e4-goto-not-downloaded",
                                    kind = what,
                                    class = outside.join(", ")
                                ))
                            }
                        }
                    }
                    0 => this.status = Some(t!("e4-goto-none", kind = what)),
                    1 => {
                        this.status = None;
                        this.nav.jumped(here.clone());
                        let target = targets[0].clone();
                        this.show_place(&target, window, cx);
                    }
                    n => {
                        this.status = None;
                        let open: HashMap<PathBuf, ferris_idea_editor::TextBuffer> = this
                            .editors
                            .iter()
                            .map(|(p, e)| (p.clone(), e.read(cx).state.buffer.clone()))
                            .collect();
                        // Rows name the class, package and module (SPEC-0081 v2 behaviour 4).
                        let contexts: Vec<Option<ferris_idea_languages::context::PlaceContext>> =
                            targets
                                .iter()
                                .map(|t| known.iter().find(|(p, _)| p == t).map(|(_, c)| c.clone()))
                                .collect();
                        let symbol = contexts.iter().flatten().find_map(|c| c.symbol.clone());
                        let list =
                            usages_model::chooser(&this.root, targets, &contexts, |path, line| {
                                match open.get(path) {
                                    Some(b) => b
                                        .line(line)
                                        .map(|t| t.trim_end_matches(['\n', '\r']).to_owned()),
                                    None => usages_model::disk_line(path, line),
                                }
                            });
                        let title = usages_model::chooser_title(
                            &t!("f2-goto-what", kind = what),
                            symbol.as_deref(),
                            n,
                        );
                        let view = cx.new(|cx| UsagesView::titled(title, list, cx));
                        this.show_usages(view, window, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks the file's language server for diagnostics in the background and shows them in its editor
    /// (SPEC-0070 behaviour 1). A missing server leaves the editor without problems.
    pub(super) fn request_diagnostics(&mut self, path: &Path, cx: &mut Context<Self>) {
        // A remote document's diagnostics arrive from the host (SPEC-0318 behaviour 8).
        if !self.editors.contains_key(path) || self.remote_project.is_some() {
            return;
        }
        // A library's source copied from its sources archive is read, not checked: outside its
        // project the language server reports errors that are none (SPEC-0149 v4 behaviour 11).
        if is_library_source(path) {
            return;
        }
        self.request_from_files(path, cx);
        let Some(editor) = self.editors.get(path) else {
            return;
        };
        self.diag_saves
            .insert(path.to_path_buf(), editor.read(cx).saves());
        // The pool brings every list as it comes ([`Self::pool_tick`]); the answer to a question,
        // one list of several, would replace newer ones (SPEC-0042 v32 behaviour 51e).
        if ferris_idea_languages::pool::enabled()
            || ferris_idea_languages::LanguageId::detect(path).is_none()
            || !self.diag_running.insert(path.to_path_buf())
        {
            return;
        }
        let (root, file) = (self.root.clone(), path.to_path_buf());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn({
                    let file = file.clone();
                    async move {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()?;
                        rt.block_on(ferris_idea_languages::lsp::file_diagnostics(
                            &root,
                            &file,
                            std::time::Duration::from_secs(30),
                        ))
                        .ok()
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.diag_running.remove(&file);
                if let (Some(found), Some(editor)) = (found, this.editors.get(&file)) {
                    editor.update(cx, |e, cx| e.set_diagnostics(&found, cx));
                    // The second view of the file counts the same problems (SPEC-0070 v8).
                    for twin in this.twins(&file) {
                        twin.update(cx, |e, cx| e.set_diagnostics(&found, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What the editor of `path` shows from the project's files and its repository beside the
    /// diagnostics, asked when a file of this machine opens and after each save: usage counts,
    /// declaration marks, code authors and the models of Spring and Python. In a `local://` window
    /// too (`SPEC-0317` v15.5 detail 8, v27 detail 34).
    pub(super) fn request_from_files(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            return;
        }
        // Usage counts follow the saved text too (SPEC-0292 behaviour 3), so do the authors
        // (SPEC-0292 v4 behaviour 7d).
        self.request_usage_counts(path, cx);
        self.request_declaration_marks(path, cx);
        self.request_code_authors(path, cx);
        // A Java file or the application configuration may change the bean model (SPEC-0115).
        let spring_file = path.extension().is_some_and(|e| e == "java")
            || path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("application"));
        if spring_file {
            self.refresh_spring(cx);
        }
        // Python sources and declarations change what the environment must satisfy (SPEC-0117).
        let python_file = path.extension().is_some_and(|e| e == "py")
            || path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n == "pyproject.toml" || n.starts_with("requirements") || n == "setup.cfg"
            });
        if python_file && (self.python_env.is_none() || !self.python_project || self.show_python) {
            self.refresh_python(cx);
        }
    }

    /// Asks the file's language server for semantic tokens of the editor's text in the background and
    /// hands them to the editor (`SPEC-0290` behaviour 1). One question per file at a time; a text
    /// that changed meanwhile is asked about when the answer arrives.
    pub(super) fn request_semantic_tokens(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.remote_project.is_some() {
            self.remote_semantic(path, cx);
            return;
        }
        let Some(editor) = self.editors.get(path) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(path).is_none() {
            return;
        }
        if !self.semantic_running.insert(path.to_path_buf()) {
            self.semantic_again.insert(path.to_path_buf());
            return;
        }
        let (text, revision) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.revision())
        };
        let (root, file) = (self.root.clone(), path.to_path_buf());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn({
                    let file = file.clone();
                    async move {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()?;
                        Some(
                            rt.block_on(ferris_idea_languages::semantic::semantic_tokens_in(
                                &root,
                                &file,
                                Some(&text),
                                std::time::Duration::from_secs(30),
                            )),
                        )
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.semantic_running.remove(&file);
                let on = crate::appearance::ide_settings(cx)
                    .editor
                    .semantic_highlighting;
                // A server that is still starting is asked again later (SPEC-0290 v3
                // behaviour 1a).
                let retry = found.as_ref().and_then(|answer| {
                    crate::semantic_model::retry_after(
                        &mut this.semantic_retries,
                        &file,
                        answer.as_ref().err(),
                    )
                });
                if let (Some(Ok(tokens)), Some(editor), true) =
                    (found, this.editors.get(&file).cloned(), on)
                    && editor.update(cx, |e, cx| e.set_semantic_tokens(revision, &tokens, cx))
                {
                    this.sync_twin(&file, cx);
                }
                if this.semantic_again.remove(&file) && on {
                    this.request_semantic_tokens(&file, cx);
                } else if let (Some(pause), true) = (retry, on) {
                    this.ask_again_later(file.clone(), revision, pause, false, cx);
                }
            });
        })
        .detach();
    }

    /// Asks for the semantic tokens (or, with `hints`, the parameter hints) of `file` again after
    /// `pause`, unless its text changed meanwhile — the new text is asked about anyway — or its
    /// tab was closed (`SPEC-0290` v3 behaviour 1a).
    pub(super) fn ask_again_later(
        &mut self,
        file: PathBuf,
        revision: u64,
        pause: std::time::Duration,
        hints: bool,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let _ = this.update(cx, |this, cx| {
                let same = this
                    .editors
                    .get(&file)
                    .is_some_and(|e| e.read(cx).revision() == revision);
                let settings = crate::appearance::ide_settings(cx).editor;
                if !same {
                    return;
                }
                if hints && settings.parameter_hints {
                    this.request_parameter_hints(&file, cx);
                } else if !hints && settings.semantic_highlighting {
                    this.request_semantic_tokens(&file, cx);
                }
            });
        })
        .detach();
    }

    /// Counts the usages of the declarations of the file through its language server in the
    /// background (`SPEC-0292` behaviours 1–3); only with the server pool, one question per file at
    /// a time. Kept counts of the same text are shown at once; then the visible declarations are
    /// counted, then the rest (v8 behaviours 12–13); a failed question or an answer for an older
    /// text is asked again (v8 behaviour 14).
    pub(super) fn request_usage_counts(&mut self, path: &Path, cx: &mut Context<Self>) {
        use ferris_idea_languages::usages::{Plan, usage_counts_planned};
        if self.files_elsewhere() {
            return;
        }
        if !ferris_idea_languages::pool::enabled()
            || !crate::appearance::ide_settings(cx).editor.usage_counts
        {
            return;
        }
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(path).is_none() {
            return;
        }
        if !self.usages_running.insert(path.to_path_buf()) {
            self.usages_again.insert(path.to_path_buf());
            return;
        }
        let (text, revision, (first_line, last_line)) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.revision(), e.visible_lines())
        };
        let kept = self.usage_cache.get(path, &text).unwrap_or_default();
        if !kept.is_empty() {
            let settings = crate::appearance::ide_settings(cx).editor;
            editor.update(cx, |e, cx| {
                e.set_usage_counts_at_line_end(!settings.usage_counts_above, cx);
                e.set_usage_counts(revision, &kept, cx)
            });
        }
        let (root, file) = (self.root.clone(), path.to_path_buf());
        let (first_line, last_line) = (first_line as u64, last_line as u64);
        // One question in the background; `None` when no runtime could be built.
        let ask = move |root: PathBuf,
                        file: PathBuf,
                        text: String,
                        wait: std::time::Duration,
                        plan: Plan| async move {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .ok()?;
            Some(rt.block_on(usage_counts_planned(&root, &file, Some(&text), wait, &plan)))
        };
        cx.spawn(async move |this, cx| {
            // The visible declarations first (v8 behaviour 12).
            let first = cx
                .background_spawn(ask(
                    root.clone(),
                    file.clone(),
                    text.clone(),
                    std::time::Duration::from_secs(15),
                    Plan::visible(first_line, last_line),
                ))
                .await;
            let first = match first {
                Some(Ok(counted)) => counted.counts,
                failed => {
                    let _ = this.update(cx, |this, cx| {
                        this.usages_running.remove(&file);
                        let error = match &failed {
                            Some(Err(e)) => Some(e.clone()),
                            _ => None,
                        };
                        this.usage_counts_failed(&file, error, cx);
                    });
                    return;
                }
            };
            let shown = this
                .update(cx, |this, cx| {
                    // Kept counts of this text stand for the rest until it is counted.
                    let now = crate::usage_counts_model::merged(&kept, &first);
                    let shown = this.show_usage_counts(&file, revision, &now, cx);
                    if shown {
                        this.usage_cache.put(&file, &text, first.clone());
                    }
                    shown
                })
                .unwrap_or(false);
            // Then the rest, nearest to the visible lines first, without what is counted.
            let rest = if shown {
                cx.background_spawn(ask(
                    root,
                    file.clone(),
                    text.clone(),
                    std::time::Duration::from_secs(60),
                    Plan::rest(
                        first_line,
                        last_line,
                        crate::usage_counts_model::counted_places(&first),
                    ),
                ))
                .await
            } else {
                None
            };
            let _ = this.update(cx, |this, cx| {
                this.usages_running.remove(&file);
                this.usage_retries.remove(&file);
                let all = match rest {
                    Some(Ok(counted)) => crate::usage_counts_model::merged(&first, &counted.counts),
                    _ => first,
                };
                if this.show_usage_counts(&file, revision, &all, cx) {
                    this.usage_cache.put(&file, &text, all);
                }
                let on = crate::appearance::ide_settings(cx).editor.usage_counts;
                if this.usages_again.remove(&file) && on {
                    this.request_usage_counts(&file, cx);
                }
            });
        })
        .detach();
    }

    /// Shows `counts` of the text of `revision` in the file's editor; an answer for an older text
    /// is not shown, and the file is asked again once its text has rested (`SPEC-0292` v8
    /// behaviour 14). Returns whether it was shown.
    pub(super) fn show_usage_counts(
        &mut self,
        file: &Path,
        revision: u64,
        counts: &[ferris_idea_languages::usages::UsageCount],
        cx: &mut Context<Self>,
    ) -> bool {
        let settings = crate::appearance::ide_settings(cx).editor;
        let Some(editor) = self.editors.get(file).cloned() else {
            return false;
        };
        if !settings.usage_counts {
            return false;
        }
        let shown = editor.update(cx, |e, cx| {
            e.set_usage_counts_at_line_end(!settings.usage_counts_above, cx);
            e.set_usage_counts(revision, counts, cx)
        });
        if shown {
            self.sync_twin(file, cx);
        } else {
            let now = editor.read(cx).revision();
            self.ask_usages_later(
                file.to_path_buf(),
                now,
                std::time::Duration::from_secs(2),
                cx,
            );
        }
        shown
    }

    /// A usage-count question failed: asked again after the pauses of semantic tokens while the
    /// server is starting, never when it is missing (`SPEC-0292` v8 behaviour 14).
    pub(super) fn usage_counts_failed(
        &mut self,
        file: &Path,
        error: Option<ferris_idea_languages::lsp::LspError>,
        cx: &mut Context<Self>,
    ) {
        let on = crate::appearance::ide_settings(cx).editor.usage_counts;
        if self.usages_again.remove(file) && on {
            self.request_usage_counts(file, cx);
            return;
        }
        let Some(error) = error else {
            return;
        };
        let pause = crate::semantic_model::retry_after(&mut self.usage_retries, file, Some(&error));
        let revision = self.editors.get(file).map(|e| e.read(cx).revision());
        if let (Some(pause), Some(revision), true) = (pause, revision, on) {
            self.ask_usages_later(file.to_path_buf(), revision, pause, cx);
        }
    }

    /// Asks for the usage counts of `file` again after `pause` if its text is still that of
    /// `revision` and its tab is open (`SPEC-0292` v8 behaviour 14).
    pub(super) fn ask_usages_later(
        &mut self,
        file: PathBuf,
        revision: u64,
        pause: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(pause).await;
            let _ = this.update(cx, |this, cx| {
                let rested = this
                    .editors
                    .get(&file)
                    .is_some_and(|e| e.read(cx).revision() == revision);
                if rested && crate::appearance::ide_settings(cx).editor.usage_counts {
                    this.request_usage_counts(&file, cx);
                }
            });
        })
        .detach();
    }

    /// A click on the count of the declaration on `line` (`SPEC-0292` v8 behaviour 15): the caret
    /// goes to the declaration's name and Find Usages opens for it.
    pub(crate) fn find_usages_of_count(
        &mut self,
        path: &Path,
        editor: &Entity<EditorView>,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(counts) = self.usage_cache.latest(path) else {
            return;
        };
        let line_text = editor.read(cx).state.buffer.line(line).unwrap_or_default();
        let Some(column) = crate::usage_counts_model::declaration_at(counts, line, &line_text)
        else {
            return;
        };
        let at = editor
            .read(cx)
            .state
            .buffer
            .position_to_offset(ferris_idea_editor::Position::new(line, column))
            .ok();
        let Some(at) = at else {
            return;
        };
        editor.update(cx, |e, cx| e.select_range(at..at, cx));
        self.find_usages_window(window, cx);
    }

    /// Asks the file's language server for parameter name hints of the editor's text in the
    /// background (`SPEC-0291` behaviour 1), one question per file at a time like semantic tokens.
    pub(super) fn request_parameter_hints(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            return;
        }
        let Some(editor) = self.editors.get(path) else {
            return;
        };
        if ferris_idea_languages::LanguageId::detect(path).is_none() {
            return;
        }
        if !self.hints_running.insert(path.to_path_buf()) {
            self.hints_again.insert(path.to_path_buf());
            return;
        }
        let (text, revision) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.revision())
        };
        let (root, file) = (self.root.clone(), path.to_path_buf());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn({
                    let file = file.clone();
                    async move {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()?;
                        Some(
                            rt.block_on(ferris_idea_languages::inlay::parameter_hints_in(
                                &root,
                                &file,
                                Some(&text),
                                std::time::Duration::from_secs(30),
                            )),
                        )
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.hints_running.remove(&file);
                let on = crate::appearance::ide_settings(cx).editor.parameter_hints;
                // Like the semantic tokens (SPEC-0290 v3 behaviour 1a, SPEC-0291 v6).
                let retry = found.as_ref().and_then(|answer| {
                    crate::semantic_model::retry_after(
                        &mut this.hints_retries,
                        &file,
                        answer.as_ref().err(),
                    )
                });
                if let (Some(Ok(hints)), Some(editor), true) = (found, this.editors.get(&file), on)
                {
                    editor.update(cx, |e, cx| e.set_parameter_hints(revision, &hints, cx));
                }
                if this.hints_again.remove(&file) && on {
                    this.request_parameter_hints(&file, cx);
                } else if let (Some(pause), true) = (retry, on) {
                    this.ask_again_later(file.clone(), revision, pause, true, cx);
                }
            });
        })
        .detach();
    }

    /// Sends changed editor text to the language server pool, closes documents of closed tabs and
    /// shows diagnostics published for the text the server has (SPEC-0090 behaviour 4).
    pub(super) fn pool_tick(&mut self, cx: &mut Context<Self>) {
        self.refresh_import_hint(cx);
        // First show what the server published for the text it has; a publication for an older
        // text waits until the editor and the server agree again (or a newer one replaces it).
        let (seen, mut changed) = ferris_idea_languages::pool::diagnostics_since(self.pool_seen);
        self.pool_seen = seen;
        // Library sources are read, not checked (SPEC-0149 v4 behaviour 11).
        changed.retain(|(p, _)| !is_library_source(p));
        // Files that are not open show their errors as problem marks (SPEC-0059 v4).
        if !changed.is_empty() {
            cx.notify();
        }
        self.pool_pending.extend(changed);
        let ready: Vec<PathBuf> = self
            .pool_pending
            .keys()
            .filter(|p| {
                self.editors
                    .get(*p)
                    .is_some_and(|e| self.pool_synced.get(*p) == Some(&e.read(cx).revision()))
            })
            .cloned()
            .collect();
        for path in ready {
            if let (Some(found), Some(editor)) =
                (self.pool_pending.remove(&path), self.editors.get(&path))
            {
                editor.update(cx, |e, cx| e.set_diagnostics(&found, cx));
                // The second view of the file counts the same problems (SPEC-0070 v8).
                for twin in self.twins(&path) {
                    twin.update(cx, |e, cx| e.set_diagnostics(&found, cx));
                }
                cx.notify();
            }
        }
        // Then send changed texts.
        let root = self.root.clone();
        let mut opened = Vec::new();
        let mut changed_texts = Vec::new();
        let remote = self.remote_project.is_some();
        for (path, editor) in &self.editors {
            let Some(language) = ferris_idea_languages::LanguageId::detect(path) else {
                continue;
            };
            if !self.pool_synced.contains_key(path) && !remote {
                opened.push(language);
            }
            let revision = editor.read(cx).revision();
            if self.pool_synced.get(path) == Some(&revision) {
                continue;
            }
            self.pool_synced.insert(path.clone(), revision);
            changed_texts.push(path.clone());
            // A remote document's text never goes to this machine's servers (SPEC-0318 v2
            // detail 1): its language services are the host's.
            if remote {
                continue;
            }
            let (root, file) = (root.clone(), path.clone());
            let text = editor.read(cx).state.buffer.text();
            cx.background_spawn(async move {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    let _ =
                        rt.block_on(ferris_idea_languages::pool::sync_text(&root, &file, &text));
                }
            })
            .detach();
        }
        // Semantic tokens for the changed texts, or for every editor when the setting was switched
        // on; switched off, they disappear (SPEC-0290 behaviours 1 and 6).
        let semantic_on = crate::appearance::ide_settings(cx)
            .editor
            .semantic_highlighting;
        if semantic_on != self.semantic_on {
            self.semantic_on = semantic_on;
            changed_texts = self.editors.keys().cloned().collect();
            if !semantic_on {
                for editor in self.editors.values() {
                    editor.update(cx, |e, cx| e.clear_semantic_tokens(cx));
                }
            }
        }
        // The resolved configuration values follow their setting (SPEC-0115 v5 behaviour 13).
        if crate::appearance::ide_settings(cx).editor.config_values != self.config_values_on
            && self.spring_model.is_some()
        {
            self.refresh_spring(cx);
        }
        let hints_on = crate::appearance::ide_settings(cx).editor.parameter_hints;
        let mut hint_texts = changed_texts.clone();
        if hints_on != self.hints_on {
            self.hints_on = hints_on;
            hint_texts = self.editors.keys().cloned().collect();
            if !hints_on {
                for editor in self.editors.values() {
                    editor.update(cx, |e, cx| e.clear_parameter_hints(cx));
                }
            }
        }
        if semantic_on {
            for path in changed_texts {
                self.request_semantic_tokens(&path, cx);
            }
        }
        if hints_on {
            for path in hint_texts {
                self.request_parameter_hints(&path, cx);
            }
        }
        let usages_on = crate::appearance::ide_settings(cx).editor.usage_counts;
        if usages_on != self.usages_on {
            self.usages_on = usages_on;
            let open: Vec<PathBuf> = self.editors.keys().cloned().collect();
            for path in open {
                if usages_on {
                    self.request_usage_counts(&path, cx);
                } else if let Some(editor) = self.editors.get(&path) {
                    editor.update(cx, |e, cx| e.clear_usage_counts(cx));
                }
            }
            if !usages_on {
                self.usage_cache.clear();
            }
        }
        // Authors follow their setting (SPEC-0292 v4 behaviour 7f).
        self.code_authors_setting(cx);
        // Where the counts stand follows the setting at once (SPEC-0292 v2 behaviour 5).
        let usages_above = crate::appearance::ide_settings(cx)
            .editor
            .usage_counts_above;
        if usages_above != self.usages_above {
            self.usages_above = usages_above;
            for editor in self.editors.values() {
                editor.update(cx, |e, cx| {
                    e.set_usage_counts_at_line_end(!usages_above, cx)
                });
            }
        }
        // A language without a usable server is named once, with its install hint (SPEC-0042 v7
        // behaviour 15).
        for language in opened {
            if self.server_hints.insert(language)
                && let Some(message) =
                    ferris_idea_languages::servers::missing_server_message(language, &self.root)
            {
                self.status = Some(message);
                cx.notify();
            }
        }
        let closed: Vec<PathBuf> = self
            .pool_synced
            .keys()
            .filter(|p| !self.editors.contains_key(*p))
            .cloned()
            .collect();
        for path in closed {
            self.pool_synced.remove(&path);
            self.pool_pending.remove(&path);
            cx.background_spawn(async move {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(ferris_idea_languages::pool::close_text(&path));
                }
            })
            .detach();
        }
    }
}
